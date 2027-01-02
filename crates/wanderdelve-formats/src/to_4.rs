//! 3 to 4: an instanced Land lists its sizes, and its switches and what goes by a fight name groups,
//! never units, so they mean the same in every size.
//!
//! In format 3 an instanced Land's `players: n` was the most characters in one copy. In 4 that's
//! `sizes: [n]`, the one size it comes in.
//!
//! In 3 a switch could turn on by a unit dying (`died`) or a unit's phase (`phase.unit`), and last
//! for a unit's fight (`fight`); an object could be present during a unit's fight
//! (`present.during`). In 4 each names a group. A unit named so gets a group of its own: the one
//! it's in where it's alone there, or else a new one with the unit's id as the group's, which the
//! unit moves into from its old pack. So each means what it did.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};

use crate::{Cell, Raw, Table};

/// The records table of each Land's records, and its columns.
const LAND_RECORDS: &str = "land_records";
const LANDS: &str = "lands";

/// The kinds of a Land's records that can be present only during a fight, as placements can.
const DURING: [&str; 2] = ["placed-structures", "spawns"];

pub(crate) fn sizes_and_groups(raw: &mut Raw) -> Result<(), String> {
    if let Some(lands) = raw.tables.get_mut(LANDS) {
        for row in &mut lands.rows.iter_mut() {
            let [_, Cell::Text(settings)] = &mut row[..] else {
                continue;
            };
            let mut parsed: Map<String, Value> =
                serde_json::from_str(settings).map_err(|e| format!("a Land's settings: {e}"))?;
            if players_to_sizes(&mut parsed) {
                *settings = Value::Object(parsed).to_string();
            }
        }
    }
    let Some(records) = raw.tables.get_mut(LAND_RECORDS) else {
        return Ok(());
    };
    let lands: BTreeSet<String> = records.rows.iter().filter_map(|r| text(&r[0])).collect();
    // The units objects are present during the fights of, by Land.
    let mut during: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (path, bytes) in &raw.files {
        let Some(land) = land_of_placements(path) else {
            continue;
        };
        for line in String::from_utf8_lossy(bytes).lines() {
            let parsed: Option<Map<String, Value>> = serde_json::from_str(line).ok();
            if let Some(u) = parsed.as_ref().and_then(during_of) {
                during.entry(land.to_string()).or_default().insert(u);
            }
        }
    }
    let mut moved: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for land in lands {
        let named = during.remove(&land).unwrap_or_default();
        moved.insert(land.clone(), groups_for_named_units(records, &land, named));
    }
    for (path, bytes) in raw.files.iter_mut() {
        let Some(land) = land_of_placements(path) else {
            continue;
        };
        if let Some(to) = moved.get(land).filter(|m| !m.is_empty()) {
            *bytes = placements_in_groups(bytes, to);
        }
    }
    Ok(())
}

/// The Land a placements file at `path` is of, a Land's own or a cave network's.
fn land_of_placements(path: &str) -> Option<&str> {
    let rest = path.strip_prefix("lands/")?;
    path.ends_with(".jsonl").then(|| rest.split('/').next())?
}

/// What a placement or record is present during the fight of.
fn during_of(r: &Map<String, Value>) -> Option<String> {
    let during = r.get("settings")?.get("present")?.get("during")?;
    during.as_str().map(str::to_string)
}

/// Instanced settings' `players` as `sizes`, saying whether it changed them.
fn players_to_sizes(settings: &mut Map<String, Value>) -> bool {
    let Some(Value::Object(instanced)) = settings.get_mut("instanced") else {
        return false;
    };
    if instanced.contains_key("sizes") {
        return false;
    }
    match instanced.remove("players") {
        Some(players) => {
            instanced.insert("sizes".into(), json!([players]));
            true
        }
        None => false,
    }
}

fn text(cell: &Cell) -> Option<String> {
    match cell {
        Cell::Text(t) => Some(t.clone()),
        _ => None,
    }
}

/// Land `land`'s records of `kind` in `records`, each its row's index, id and record.
fn rows_of(records: &Table, land: &str, kind: &str) -> Vec<(usize, String, Map<String, Value>)> {
    records
        .rows
        .iter()
        .enumerate()
        .filter(|(_, r)| text(&r[0]).as_deref() == Some(land) && text(&r[1]).as_deref() == Some(kind))
        .filter_map(|(i, r)| {
            let id = text(&r[2])?;
            let record = serde_json::from_str(&text(&r[3])?).ok()?;
            Some((i, id, record))
        })
        .collect()
}

fn set_record(records: &mut Table, i: usize, record: &Map<String, Value>) {
    records.rows[i][3] = Cell::Text(Value::Object(record.clone()).to_string());
}

/// Gives each unit of Land `land` that its switches name, or `named` already, a group to itself,
/// and names that group instead. Gives the group each such unit is in now, by the unit's id.
fn groups_for_named_units(
    records: &mut Table,
    land: &str,
    mut named: BTreeSet<String>,
) -> BTreeMap<String, String> {
    let switches = rows_of(records, land, "switches");
    for (_, _, s) in &switches {
        if let Some(when) = s.get("when") {
            units_in(when, &mut named);
        }
        if let Some(Value::String(fight)) = s.get("fight") {
            named.insert(fight.clone());
        }
    }
    for kind in DURING {
        named.extend(
            rows_of(records, land, kind)
                .iter()
                .filter_map(|(_, _, r)| during_of(r)),
        );
    }
    let spawns = rows_of(records, land, "spawns");
    let unit_ids: BTreeSet<&str> = spawns.iter().map(|(_, id, _)| id.as_str()).collect();
    // A `fight` or `during` naming no unit may name a group already, as format 4 has it.
    let groups_named: BTreeSet<String> = named
        .iter()
        .filter(|n| !unit_ids.contains(n.as_str()))
        .cloned()
        .collect();
    let group_of = |r: &Map<String, Value>| {
        r.get("group")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for (_, _, r) in &spawns {
        *counts.entry(group_of(r)).or_default() += 1;
    }
    let groups = rows_of(records, land, "groups");
    let mut taken: BTreeSet<String> = groups.iter().map(|(_, id, _)| id.clone()).collect();
    taken.extend(counts.keys().cloned());
    let mut to: BTreeMap<String, String> = BTreeMap::new();
    let mut new_groups = Vec::new();
    for (i, id, spawn) in &spawns {
        if !named.contains(id) || groups_named.contains(id) {
            continue;
        }
        let old = group_of(spawn);
        if !old.is_empty() && counts[&old] == 1 {
            to.insert(id.clone(), old);
            continue;
        }
        let mut new = id.clone();
        let mut n = 2;
        while taken.contains(&new) {
            new = format!("{id}-{n}");
            n += 1;
        }
        taken.insert(new.clone());
        let mut spawn = spawn.clone();
        spawn.insert("group".into(), Value::String(new.clone()));
        set_record(records, *i, &spawn);
        let mut group = groups
            .iter()
            .find(|(_, g, _)| *g == old)
            .map(|(_, _, g)| g.clone())
            .unwrap_or_else(|| {
                let at = spawn.get("at").cloned().unwrap_or(json!([0, 0, 0]));
                let mut g = Map::new();
                g.insert("at".into(), at);
                g.insert("radius".into(), json!(30.0));
                g
            });
        group.insert("id".into(), Value::String(new.clone()));
        group.insert("name".into(), Value::String(id.clone()));
        group.insert("named".into(), Value::Bool(true));
        new_groups.push((new.clone(), group));
        to.insert(id.clone(), new);
    }
    for (id, group) in new_groups {
        records.rows.push(vec![
            Cell::Text(land.to_string()),
            Cell::Text("groups".to_string()),
            Cell::Text(id),
            Cell::Text(Value::Object(group).to_string()),
            Cell::Null,
        ]);
    }
    records.rows.sort_by_key(|r| key(r));
    // Every mention, now of groups.
    for (i, _, mut s) in rows_of(records, land, "switches") {
        let mut changed = false;
        if let Some(when) = s.get_mut("when") {
            changed |= name_groups(when, &to);
        }
        if let Some(Value::String(fight)) = s.get_mut("fight")
            && let Some(g) = to.get(fight.as_str())
        {
            *fight = g.clone();
            changed = true;
        }
        if changed {
            set_record(records, i, &s);
        }
    }
    for kind in DURING {
        for (i, _, mut r) in rows_of(records, land, kind) {
            if during_in_group(&mut r, &to) {
                set_record(records, i, &r);
            }
        }
    }
    to
}

fn key(row: &[Cell]) -> (Option<String>, Option<String>, Option<String>) {
    (text(&row[0]), text(&row[1]), text(&row[2]))
}

/// The units condition `c` names, into `out`.
fn units_in(c: &Value, out: &mut BTreeSet<String>) {
    let Some(c) = c.as_object() else { return };
    if let Some(Value::String(u)) = c.get("died") {
        out.insert(u.clone());
    }
    if let Some(Value::String(u)) = c.get("phase").and_then(|p| p.get("unit")) {
        out.insert(u.clone());
    }
    for sum in ["and", "or", "xor"] {
        if let Some(Value::Array(all)) = c.get(sum) {
            all.iter().for_each(|c| units_in(c, out));
        }
    }
    if let Some(inner) = c.get("not") {
        units_in(inner, out);
    }
}

/// Condition `c` naming the group in `to` of each unit it names. Says whether it changed.
fn name_groups(c: &mut Value, to: &BTreeMap<String, String>) -> bool {
    let Some(fields) = c.as_object_mut() else {
        return false;
    };
    let group = |u: &str| to.get(u).cloned().unwrap_or_else(|| u.to_string());
    if let Some(Value::String(u)) = fields.get("died") {
        let g = group(u);
        fields.clear();
        fields.insert("groupDead".into(), Value::String(g));
        return true;
    }
    if let Some(Value::Object(phase)) = fields.get_mut("phase")
        && let Some(Value::String(u)) = phase.remove("unit")
    {
        phase.insert("group".into(), Value::String(group(&u)));
        return true;
    }
    let mut changed = false;
    for sum in ["and", "or", "xor"] {
        if let Some(Value::Array(all)) = fields.get_mut(sum) {
            for c in all {
                changed |= name_groups(c, to);
            }
        }
    }
    if let Some(inner) = fields.get_mut("not") {
        changed |= name_groups(inner, to);
    }
    changed
}

/// A placement's or record's `settings.present.during` naming the group in `to` of the unit it
/// names. Says whether it changed.
fn during_in_group(r: &mut Map<String, Value>, to: &BTreeMap<String, String>) -> bool {
    let during = r
        .get_mut("settings")
        .and_then(|s| s.get_mut("present"))
        .and_then(|p| p.get_mut("during"));
    match during {
        Some(Value::String(u)) => match to.get(u.as_str()) {
            Some(g) => {
                *u = g.clone();
                true
            }
            None => false,
        },
        _ => false,
    }
}

/// A placements file, each line present during a unit's fight now during its group's, the lines
/// that don't change left as they were.
fn placements_in_groups(bytes: &[u8], to: &BTreeMap<String, String>) -> Vec<u8> {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return bytes.to_vec();
    };
    let mut out = Vec::with_capacity(bytes.len());
    for line in text.split_inclusive('\n') {
        let (body, end) = match line.strip_suffix('\n') {
            Some(body) => (body, "\n"),
            None => (line, ""),
        };
        let mut parsed: Option<Map<String, Value>> = serde_json::from_str(body).ok();
        let changed = parsed.as_mut().is_some_and(|p| during_in_group(p, to));
        match parsed {
            Some(p) if changed => out.extend_from_slice(Value::Object(p).to_string().as_bytes()),
            _ => out.extend_from_slice(body.as_bytes()),
        }
        out.extend_from_slice(end.as_bytes());
    }
    out
}

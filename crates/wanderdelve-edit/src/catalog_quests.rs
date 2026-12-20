//! The quests editor, as the old browser editor had it (`quests/questFile.js` and the quest panel):
//! a package's quests, kept on its Lands, each with its giver, texts, objectives, chain and
//! rewards, what handing it in pays, what's wrong with it, and the chain the quests make. The
//! panel's many fields are the window's: here a quest's fields and objectives are put as JSON.
//! Whether something in the World gives each item a quest has you bring isn't checked: vendors,
//! drops and professions are too many places to look from here.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{Map, Value, json};
use wanderdelve_source::files::Folder;

use crate::catalog::Catalog;
use crate::json::{list, set_field, text as s};

pub const QUESTS: &str = "quests";

/// The kinds of objective, each the field that names its target.
pub const OBJECTIVE_KINDS: [&str; 7] = ["kill", "bring", "talk", "reach", "use", "act", "standing"];

/// How far a kill objective's creature can be from the quest's level, at the nearest, before it's a
/// problem.
pub const KILL_LEVEL_GAP: i64 = 3;

/// What the quest checks need of the World, each left out to skip its checks.
#[derive(Clone, Debug, Default)]
pub struct Known {
    /// NPCs and objects placed, regions, zones and hubs on the quest's Land, by id.
    pub npcs: Option<BTreeSet<String>>,
    pub objects: Option<BTreeSet<String>>,
    pub areas: Option<BTreeSet<String>>,
    pub zones: Option<BTreeSet<String>>,
    pub hubs: Option<BTreeSet<String>>,
    /// Quests on any of the package's Lands.
    pub quests: Option<BTreeSet<String>>,
    /// Items, creatures and factions the World has, as the quest names them.
    pub items: Option<BTreeSet<String>>,
    pub creatures: Option<BTreeSet<String>>,
    pub factions: Option<BTreeSet<String>>,
    /// The flags a quest can give, as it names them.
    pub flags: Option<BTreeSet<String>>,
    /// The levels each creature is spawned at on the package's Lands.
    pub spawned: Option<BTreeMap<String, Vec<(i64, i64)>>>,
    /// The World's professions by name, with their names and the top of their ranks.
    pub professions: Option<BTreeMap<String, (String, i64)>>,
}

/// A quest as the list shows it.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct QuestRow {
    pub land: String,
    pub id: String,
    pub name: String,
    pub level: i64,
    pub zone: String,
    pub giver: String,
    pub problems: usize,
}

/// What handing in a quest pays in full, before the share a character over its level gets: the
/// numbers set, or else what its level works out to, scaled; and what its level works out to.
#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QuestPay {
    pub xp: i64,
    pub money: i64,
    pub worked_xp: i64,
    pub worked_money: i64,
}

/// A link between two quests in the chain: `after`, `next` or `breadcrumb`.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Link {
    pub from: String,
    pub to: String,
    pub kind: String,
}

/// The quests as cards in columns, each after those that come before it, and the links between
/// them. Quests that link to nothing go last, in a column of their own.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Chain {
    /// Each quest's column and row.
    pub cards: BTreeMap<String, (usize, usize)>,
    pub links: Vec<Link>,
}

fn blank(v: &Value, key: &str) -> bool {
    s(v, key).trim().is_empty()
}

/// What an objective's own areas and pools would show on the map: where it's killed or reached,
/// where its drops and acts are, and the pools it uses.
fn implied_map_areas(o: &Value) -> Vec<String> {
    let mut out: Vec<String> = [s(o, "area"), s(o, "reach")].map(str::to_owned).into();
    if s(o, "use").starts_with("pool:") {
        out.push(s(o, "use").to_owned());
    }
    for d in list(o, "drops").iter().chain(list(o, "act")) {
        out.push(s(d, "area").to_owned());
        if !blank(d, "pool") {
            out.push(format!("pool:{}", s(d, "pool")));
        }
    }
    out.retain(|e| !e.trim().is_empty());
    out
}

/// Keeps the map areas of quest `q`'s objectives in step with their own areas and pools as it
/// changes from `before`: one an objective lost goes, and one it gained is added. Those drawn, and
/// those put on or taken off by hand, stay as they are.
pub fn follow_map_areas(before: Option<&Map<String, Value>>, q: &mut Map<String, Value>) {
    let was = before.and_then(|b| b.get("objectives")).and_then(Value::as_array);
    let Some(objectives) = q.get_mut("objectives").and_then(Value::as_array_mut) else {
        return;
    };
    for o in objectives {
        let mut old = was.into_iter().flatten();
        let old = old.find(|b| s(b, "id") == s(o, "id"));
        let old = old.map(implied_map_areas).unwrap_or_default();
        let now = implied_map_areas(o);
        let mut kept = list(o, "mapAreas").to_vec();
        kept.retain(|e| {
            e.as_str()
                .is_none_or(|e| now.iter().any(|n| n == e) || !old.iter().any(|b| b == e))
        });
        for e in now.iter().filter(|e| !old.contains(e)) {
            if !kept.contains(&json!(e)) {
                kept.push(json!(e));
            }
        }
        if kept != list(o, "mapAreas")
            && let Some(o) = o.as_object_mut()
        {
            if kept.is_empty() {
                o.remove("mapAreas");
            } else {
                o.insert("mapAreas".into(), json!(kept));
            }
        }
    }
}

/// The kind of an objective, from the field it has.
pub fn kind_of(o: &Value) -> &'static str {
    OBJECTIVE_KINDS
        .iter()
        .find(|k| o.get(**k).is_some())
        .copied()
        .unwrap_or("kill")
}

/// An objective of kind `kind`, keeping `o`'s id, text and map areas.
pub fn with_kind(o: &Value, kind: &str) -> Result<Value, String> {
    if !OBJECTIVE_KINDS.contains(&kind) {
        return Err(format!(
            "there's no kind of objective {kind}: one of {}",
            OBJECTIVE_KINDS.join(", ")
        ));
    }
    let mut out = Map::new();
    out.insert("id".into(), json!(s(o, "id")));
    let text = s(o, "text");
    if !text.is_empty() {
        out.insert("text".into(), json!(text));
    }
    if let Some(m) = o.get("mapAreas") {
        out.insert("mapAreas".into(), m.clone());
    }
    out.insert(kind.into(), if kind == "act" { json!([]) } else { json!("") });
    match kind {
        "use" | "act" if text.is_empty() => {
            out.insert("text".into(), json!("Do it"));
        }
        "reach" if text.is_empty() => {
            out.insert("text".into(), json!("Get there"));
        }
        "standing" => {
            out.insert("atLeast".into(), json!("friendly"));
        }
        _ => {}
    }
    Ok(Value::Object(out))
}

/// An objective id the quest hasn't used: a, b, c and on.
pub fn free_objective_id(quest: &Value) -> String {
    let taken: BTreeSet<&str> = list(quest, "objectives").iter().map(|o| s(o, "id")).collect();
    (0..)
        .map(|n: u32| {
            if n < 26 {
                char::from(b'a' + n as u8).to_string()
            } else {
                format!("o{n}")
            }
        })
        .find(|id| !taken.contains(id.as_str()))
        .expect("a free id")
}

/// Empty strings, empty lists and empty objects taken out, as the format leaves them out.
pub fn tidy(v: Value) -> Option<Value> {
    match v {
        Value::String(t) if t.is_empty() => None,
        Value::Array(a) => {
            let a: Vec<Value> = a.into_iter().filter_map(tidy).collect();
            (!a.is_empty()).then_some(Value::Array(a))
        }
        Value::Object(m) => {
            let m: Map<String, Value> = m
                .into_iter()
                .filter_map(|(k, v)| tidy(v).map(|v| (k, v)))
                .collect();
            (!m.is_empty()).then_some(Value::Object(m))
        }
        other => Some(other),
    }
}

/// What handing in `quest` pays.
pub fn quest_pay(quest: &Value) -> QuestPay {
    use wanderdelve_rules::combat::{quest_experience, quest_money};
    let level = quest.get("level").and_then(Value::as_i64).unwrap_or(1);
    let r = quest.get("rewards").cloned().unwrap_or(json!({}));
    let num = |k: &str| r.get(k).and_then(Value::as_f64);
    let scaled = |set: Option<f64>, worked: i64, scale: Option<f64>| -> i64 {
        match (set, scale) {
            (Some(v), _) => v.round() as i64,
            (None, Some(sc)) if sc > 0.0 => (worked as f64 * sc).round() as i64,
            _ => worked,
        }
    };
    let worked_xp = quest_experience(level);
    let costs = quest.get("cost").and_then(Value::as_f64).is_some_and(|c| c > 0.0);
    let worked_money = if costs { 0 } else { quest_money(level) };
    QuestPay {
        xp: scaled(num("xp"), worked_xp, num("xpScale")),
        money: scaled(num("money"), worked_money, num("moneyScale")),
        worked_xp,
        worked_money,
    }
}

/// The flags a quest gives, as it's accepted and as it's handed in.
pub fn flags_given(q: &Value) -> impl Iterator<Item = &str> {
    ["accept", "finish"]
        .into_iter()
        .flat_map(|when| q.get("flags").map_or(&[][..], |f| list(f, when)))
        .filter_map(Value::as_str)
}

/// The items a quest's rewards give.
fn reward_items(q: &Value) -> Vec<&Value> {
    let Some(r) = q.get("rewards") else {
        return Vec::new();
    };
    let mut out: Vec<&Value> = list(r, "items").iter().chain(list(r, "choice")).collect();
    if let Some(m) = r.get("mail") {
        out.extend(list(m, "items"));
    }
    out
}

/// What's wrong with `quest`, as lines to show. A reference to another package's or Land's thing,
/// with a `:` or `/`, isn't checked against the Land's own.
pub fn quest_problems(q: &Value, known: &Known) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let here = |r: &str| !r.is_empty() && !r.contains('/') && !r.contains(':');
    let missing = |out: &mut Vec<String>, set: &Option<BTreeSet<String>>, r: &str, what: &str| {
        if here(r) && set.as_ref().is_some_and(|s| !s.contains(r)) {
            out.push(format!("{what} {r} isn't here"));
        }
    };
    let unknown = |out: &mut Vec<String>, set: &Option<BTreeSet<String>>, r: &str, what: &str| {
        if !r.is_empty() && set.as_ref().is_some_and(|s| !s.contains(r)) {
            out.push(format!("{what} {r} isn't in the world"));
        }
    };
    let level = q.get("level").and_then(Value::as_i64).unwrap_or(1);
    let spawned_check = |out: &mut Vec<String>, creature: &str, what: &str, near: bool| {
        let Some(spawned) = &known.spawned else { return };
        if creature.is_empty() || known.creatures.as_ref().is_some_and(|c| !c.contains(creature)) {
            return;
        }
        let Some(ranges) = spawned.get(creature).filter(|r| !r.is_empty()) else {
            out.push(format!("{what} {creature} isn't placed or spawned anywhere"));
            return;
        };
        if !near {
            return;
        }
        let gap = ranges
            .iter()
            .map(|&(lo, hi)| {
                if level < lo {
                    lo - level
                } else if level > hi {
                    level - hi
                } else {
                    0
                }
            })
            .min()
            .unwrap_or(0);
        if gap > KILL_LEVEL_GAP {
            let lo = ranges.iter().map(|r| r.0).min().unwrap_or(0);
            let hi = ranges.iter().map(|r| r.1).max().unwrap_or(0);
            let levels = if lo == hi {
                lo.to_string()
            } else {
                format!("{lo} to {hi}")
            };
            out.push(format!(
                "{what} {creature} is only at levels {levels}, more than {KILL_LEVEL_GAP} from the quest's level {level}"
            ));
        }
    };
    let drops_check = |out: &mut Vec<String>, drops: &[Value], what: &str| {
        for d in drops {
            let c = s(d, "creature");
            spawned_check(out, c, &format!("{what}'s drop creature"), false);
            unknown(out, &known.creatures, c, &format!("{what}'s drop creature"));
            missing(
                out,
                &known.objects,
                s(d, "object"),
                &format!("{what}'s drop object"),
            );
        }
    };
    if blank(q, "name") {
        out.push("it has no name".into());
    }
    let text = q.get("text").cloned().unwrap_or(json!({}));
    if blank(&text, "offer") {
        out.push("it has no offer text".into());
    }
    if blank(&text, "summary") {
        out.push("it has no summary".into());
    }
    let givers = ["giver", "giverObject", "startItem"]
        .iter()
        .filter(|k| !s(q, k).is_empty())
        .count();
    if givers != 1 {
        out.push(
            if givers > 0 {
                "it has more than one giver"
            } else {
                "nothing gives it"
            }
            .into(),
        );
    }
    if !s(q, "startItem").is_empty() && s(q, "turnIn").is_empty() && s(q, "turnInObject").is_empty() {
        out.push("an item starts it, so it needs someone to hand it in to".into());
    }
    if !s(q, "turnIn").is_empty() && !s(q, "turnInObject").is_empty() {
        out.push("it's handed in to both an NPC and an object".into());
    }
    missing(&mut out, &known.npcs, s(q, "giver"), "the giver");
    if let (Some(need), Some(profs)) = (q.get("requiresProfession"), &known.professions) {
        let p = s(need, "profession");
        let skill = need.get("skill").and_then(Value::as_i64).unwrap_or(0);
        match profs.get(p) {
            None => out.push(format!("it needs the profession {p}, which the world hasn't got")),
            Some((name, most)) if skill > *most => {
                out.push(format!(
                    "it needs {skill} {name}, but its ranks go only to {most}"
                ));
            }
            _ => {}
        }
    }
    missing(&mut out, &known.npcs, s(q, "turnIn"), "the NPC it's handed in to");
    missing(
        &mut out,
        &known.objects,
        s(q, "giverObject"),
        "the object that gives it,",
    );
    missing(
        &mut out,
        &known.objects,
        s(q, "turnInObject"),
        "the object it's handed in at,",
    );
    unknown(
        &mut out,
        &known.items,
        s(q, "startItem"),
        "the item that starts it,",
    );
    let chained = list(q, "after")
        .iter()
        .filter_map(Value::as_str)
        .chain([s(q, "next"), s(q, "breadcrumbFor")]);
    for id in chained.filter(|id| !id.is_empty()) {
        if known.quests.as_ref().is_some_and(|k| !k.contains(id)) && here(id) {
            out.push(format!("quest {id} isn't in this world"));
        }
    }
    let zone = s(q, "zone");
    if here(zone) && known.zones.as_ref().is_some_and(|z| !z.contains(zone)) {
        out.push(format!("zone {zone} isn't in the layout"));
    }
    missing(&mut out, &known.hubs, s(q, "hub"), "the hub");
    if let Some(st) = q.get("requiresStanding") {
        unknown(
            &mut out,
            &known.factions,
            s(st, "faction"),
            "the faction it needs standing with,",
        );
    }
    if let Some(r) = q.get("rewards") {
        for c in list(r, "reputation") {
            unknown(
                &mut out,
                &known.factions,
                s(c, "faction"),
                "a faction its rewards change standing with,",
            );
        }
    }
    for flag in flags_given(q) {
        unknown(&mut out, &known.flags, flag, "a flag it gives,");
    }
    let pools: BTreeSet<&str> = list(q, "objectPools").iter().map(|p| s(p, "id")).collect();
    for p in list(q, "objectPools") {
        if list(p, "spots").is_empty() {
            out.push(format!("pool {} has no spots", s(p, "id")));
        }
    }
    let mut ids = BTreeSet::new();
    for o in list(q, "objectives") {
        let id = s(o, "id");
        let name = format!("objective {id}");
        if !ids.insert(id) {
            out.push(format!("two objectives are {id}"));
        }
        let kind = kind_of(o);
        if kind != "act" && s(o, kind).is_empty() {
            out.push(format!("{name} has no {kind} target"));
        }
        match kind {
            "kill" => {
                unknown(
                    &mut out,
                    &known.creatures,
                    s(o, "kill"),
                    &format!("{name}'s creature"),
                );
                spawned_check(&mut out, s(o, "kill"), &format!("{name}'s creature"), true);
            }
            "bring" => {
                unknown(&mut out, &known.items, s(o, "bring"), &format!("{name}'s item"));
                drops_check(&mut out, list(o, "drops"), &name);
            }
            "talk" => missing(&mut out, &known.npcs, s(o, "talk"), &format!("{name}'s NPC")),
            "reach" => missing(&mut out, &known.areas, s(o, "reach"), &format!("{name}'s area")),
            "use" => {
                let u = s(o, "use");
                if let Some(pool) = u.strip_prefix("pool:") {
                    if !pools.contains(pool) {
                        out.push(format!("{name} uses a pool the quest hasn't got"));
                    }
                } else if u.starts_with("kind:") {
                    if u == "kind:" {
                        out.push(format!("{name} needs a type of object"));
                    }
                    if blank(o, "area") {
                        out.push(format!("{name} needs an area to find its objects in"));
                    }
                } else {
                    missing(&mut out, &known.objects, u, &format!("{name}'s object"));
                }
            }
            "act" if list(o, "act").is_empty() => out.push(format!("{name} has no ways to count")),
            "standing" => unknown(
                &mut out,
                &known.factions,
                s(o, "standing"),
                &format!("{name}'s faction"),
            ),
            _ => {}
        }
        if matches!(kind, "reach" | "use" | "act") && blank(o, "text") {
            out.push(format!("{name} needs text for the log"));
        }
        missing(&mut out, &known.areas, s(o, "area"), &format!("{name}'s area"));
        for d in list(o, "drops") {
            let pool = s(d, "pool");
            if !pool.is_empty() && !pools.contains(pool) {
                out.push(format!("{name} drops from a pool the quest hasn't got"));
            }
            missing(
                &mut out,
                &known.areas,
                s(d, "area"),
                &format!("{name}'s drop area"),
            );
        }
        for entry in list(o, "mapAreas") {
            match entry {
                Value::Array(corners) if corners.len() < 3 => {
                    out.push(format!("{name} has a map area of fewer than 3 corners"));
                }
                Value::String(e) => match e.strip_prefix("pool:") {
                    Some(pool) if !pools.contains(pool) => {
                        out.push(format!("{name} shows a pool on the map the quest hasn't got"));
                    }
                    Some(_) => {}
                    None => missing(&mut out, &known.areas, e, &format!("{name}'s map area")),
                },
                _ => {}
            }
        }
    }
    for item in list(q, "given")
        .iter()
        .chain(reward_items(q))
        .chain(list(q, "sourceItems"))
    {
        unknown(&mut out, &known.items, s(item, "item"), "item");
    }
    for (k, item) in list(q, "sourceItems").iter().enumerate() {
        drops_check(&mut out, list(item, "drops"), &format!("source item {}", k + 1));
    }
    if let Some(r) = q.get("rewards") {
        if list(r, "choice").len() == 1 {
            out.push("a choice of one reward: make it a plain reward".into());
        }
        if let Some(m) = r.get("mail")
            && (blank(m, "from") || blank(m, "subject"))
        {
            out.push("its mailed reward needs who it's from and a subject".into());
        }
    }
    out
}

/// The chain `quests` make.
pub fn chain_layout(quests: &[Value]) -> Chain {
    let by_id: BTreeMap<&str, &Value> = quests.iter().map(|q| (s(q, "id"), q)).collect();
    let mut links = Vec::new();
    let link = |from: &str, to: &str, kind: &str| Link {
        from: from.into(),
        to: to.into(),
        kind: kind.into(),
    };
    for q in quests {
        let id = s(q, "id");
        for a in list(q, "after").iter().filter_map(Value::as_str) {
            if by_id.contains_key(a) {
                links.push(link(a, id, "after"));
            }
        }
        let next = s(q, "next");
        if let Some(n) = by_id.get(next)
            && !list(n, "after").iter().any(|a| a.as_str() == Some(id))
        {
            links.push(link(id, next, "next"));
        }
        let bc = s(q, "breadcrumbFor");
        if by_id.contains_key(bc) {
            links.push(link(id, bc, "breadcrumb"));
        }
    }
    let mut before: BTreeMap<&str, Vec<&str>> = by_id.keys().map(|k| (*k, Vec::new())).collect();
    for l in &links {
        if let Some(b) = before.get_mut(l.to.as_str()) {
            b.push(l.from.as_str());
        }
    }
    fn depth<'a>(
        id: &'a str,
        before: &BTreeMap<&'a str, Vec<&'a str>>,
        col: &mut BTreeMap<&'a str, usize>,
        seen: &mut BTreeSet<&'a str>,
    ) -> usize {
        if let Some(c) = col.get(id) {
            return *c;
        }
        if !seen.insert(id) {
            return 0; // a loop: break it here
        }
        let d = before
            .get(id)
            .map(|b| {
                b.iter()
                    .map(|x| depth(x, before, col, seen) + 1)
                    .max()
                    .unwrap_or(0)
            })
            .unwrap_or(0);
        col.insert(id, d);
        d
    }
    let mut col = BTreeMap::new();
    let linked: BTreeSet<&str> = links
        .iter()
        .flat_map(|l| [l.from.as_str(), l.to.as_str()])
        .collect();
    let mut sorted: Vec<&Value> = quests.iter().collect();
    let lvl = |q: &Value| q.get("level").and_then(Value::as_i64).unwrap_or(1);
    sorted.sort_by(|a, b| lvl(a).cmp(&lvl(b)).then_with(|| s(a, "name").cmp(s(b, "name"))));
    let lone = sorted
        .iter()
        .filter(|q| linked.contains(s(*q, "id")))
        .map(|q| depth(s(*q, "id"), &before, &mut col, &mut BTreeSet::new()) + 1)
        .max()
        .unwrap_or(0);
    // Groups sit together in their column.
    sorted.sort_by(|a, b| s(a, "exclusiveGroup").cmp(s(b, "exclusiveGroup")));
    let mut rows: BTreeMap<usize, usize> = BTreeMap::new();
    let mut cards = BTreeMap::new();
    for q in sorted {
        let id = s(q, "id");
        let c = if linked.contains(id) {
            depth(id, &before, &mut col, &mut BTreeSet::new())
        } else {
            lone
        };
        let r = rows.entry(c).or_insert(0);
        cards.insert(id.to_string(), (c, *r));
        *r += 1;
    }
    Chain { cards, links }
}

/// The ids of the objects placed on Land `land` of the package in `folder`, out in the open and in
/// its caves.
fn placed_objects(folder: &std::path::Path, land: &str) -> Result<BTreeSet<String>, String> {
    let f = Folder::open(folder).map_err(|e| e.to_string())?;
    let mut out = BTreeSet::new();
    for dir in [format!("lands/{land}/placements"), format!("lands/{land}/caves")] {
        let Ok(files) = f.walk(&dir) else { continue };
        for file in files.into_iter().filter(|n| n.ends_with(".jsonl")) {
            let bytes = f.read(&format!("{dir}/{file}")).map_err(|e| e.to_string())?;
            for line in String::from_utf8_lossy(&bytes.unwrap_or_default()).lines() {
                if let Ok(v) = serde_json::from_str::<Value>(line)
                    && let Some(id) = v.get("id").and_then(Value::as_str)
                {
                    out.insert(id.to_string());
                }
            }
        }
    }
    Ok(out)
}

impl Catalog {
    /// Quest `id` on one of the package's Lands: its Land's key and the quest.
    pub fn quest(&mut self, id: &str) -> Result<(String, Map<String, Value>), String> {
        let mut found = self
            .land_records(QUESTS)?
            .into_iter()
            .filter(|(_, qid, _)| qid == id);
        let (land, _, q) = found.next().ok_or_else(|| format!("there's no quest {id}"))?;
        Ok((land, q))
    }

    /// What the quest checks need of the World, for quests on Land `land`.
    pub fn quest_known(&mut self, land: &str) -> Result<Known, String> {
        self.known_with_objects(land, placed_objects(self.folder(), land)?)
    }

    fn known_with_objects(&mut self, land: &str, objects: BTreeSet<String>) -> Result<Known, String> {
        let ids = |rows: Vec<crate::catalog::LandRecord>, only: Option<&str>| -> BTreeSet<String> {
            rows.into_iter()
                .filter(|(l, _, _)| only.is_none_or(|o| o == l))
                .map(|(_, id, _)| id)
                .collect()
        };
        let spawns = self.land_records("spawns")?;
        let npcs = ids(
            spawns
                .iter()
                .filter(|(_, _, r)| r.contains_key("npc"))
                .cloned()
                .collect(),
            Some(land),
        );
        let mut spawned: BTreeMap<String, Vec<(i64, i64)>> = BTreeMap::new();
        let levels = |v: Option<&Value>| -> Option<(i64, i64)> {
            match v? {
                Value::Number(n) => n.as_i64().map(|l| (l, l)),
                Value::Array(a) => Some((a.first()?.as_i64()?, a.last()?.as_i64()?)),
                _ => None,
            }
        };
        for (_, _, r) in &spawns {
            if let (Some(c), Some(l)) = (r.get("creature").and_then(Value::as_str), levels(r.get("levels"))) {
                spawned.entry(c.to_string()).or_default().push(l);
            }
        }
        for (_, _, r) in self.land_records("spawn-areas")? {
            for sp in r.get("spawns").and_then(Value::as_array).into_iter().flatten() {
                if let (Some(c), Some(l)) = (
                    sp.get("creature").and_then(Value::as_str),
                    levels(sp.get("levels")),
                ) {
                    spawned.entry(c.to_string()).or_default().push(l);
                }
            }
        }
        let read = self.set().is_some();
        let mut professions = BTreeMap::new();
        for name in self.listed_professions().into_keys() {
            if let Ok(p) = self.profession(&name) {
                let title = p.get("name").and_then(Value::as_str).unwrap_or(&name).to_string();
                let most = p
                    .get("ranks")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|r| r.get("max").and_then(Value::as_i64))
                    .max()
                    .unwrap_or(0);
                professions.insert(name, (title, most));
            }
        }
        let named = |c: &mut Catalog, kind: &str| -> Option<BTreeSet<String>> {
            read.then(|| c.nameable(kind).into_iter().map(|n| n.id).collect())
        };
        // An item in one of the package's own collections is known by its bare id too, as the
        // World reads it, and a profession's own as <profession>/<item>.
        let mut items = named(self, "items");
        if let Some(items) = items.as_mut() {
            let own: Vec<String> = self.of("items").map(|(id, _)| id.to_string()).collect();
            items.extend(
                own.iter()
                    .filter_map(|id| id.split_once('/'))
                    .map(|(_, bare)| bare.to_string()),
            );
            for name in self.listed_professions().into_keys() {
                if let Ok(p) = self.profession(&name) {
                    for it in p.get("items").and_then(Value::as_array).into_iter().flatten() {
                        items.insert(format!("{name}/{}", s(it, "id")));
                    }
                }
            }
        }
        Ok(Known {
            npcs: Some(npcs),
            objects: Some(objects),
            areas: Some(ids(self.land_records("regions")?, Some(land))),
            zones: Some(ids(self.land_records("zones")?, Some(land))),
            hubs: Some(ids(self.land_records("hubs")?, Some(land))),
            quests: Some(ids(self.land_records(QUESTS)?, None)),
            items,
            creatures: named(self, "creatures"),
            factions: named(self, "factions"),
            flags: named(self, "flags"),
            spawned: read.then_some(spawned),
            professions: read.then_some(professions),
        })
    }

    /// The package's quests on every Land, by level and name.
    pub fn quests(&mut self) -> Result<Vec<QuestRow>, String> {
        let mut known: BTreeMap<String, Known> = BTreeMap::new();
        let mut out = Vec::new();
        for (land, id, q) in self.land_records(QUESTS)? {
            if !known.contains_key(&land) {
                let k = self.quest_known(&land)?;
                known.insert(land.clone(), k);
            }
            let v = Value::Object(q);
            out.push(QuestRow {
                problems: quest_problems(&v, &known[&land]).len(),
                land,
                id,
                name: s(&v, "name").to_string(),
                level: v.get("level").and_then(Value::as_i64).unwrap_or(1),
                zone: s(&v, "zone").to_string(),
                giver: s(&v, "giver").to_string(),
            });
        }
        out.sort_by(|a, b| a.level.cmp(&b.level).then_with(|| a.name.cmp(&b.name)));
        Ok(out)
    }

    /// What's wrong with quest `id`.
    pub fn check_quest(&mut self, id: &str) -> Result<Vec<String>, String> {
        let (land, q) = self.quest(id)?;
        let known = self.quest_known(&land)?;
        Ok(quest_problems(&Value::Object(q), &known))
    }

    /// What handing in quest `id` pays.
    pub fn pay_of_quest(&mut self, id: &str) -> Result<QuestPay, String> {
        Ok(quest_pay(&Value::Object(self.quest(id)?.1)))
    }

    /// The chain the quests on Land `land` make, or on every Land.
    pub fn quest_chain(&mut self, land: Option<&str>) -> Result<Chain, String> {
        let quests: Vec<Value> = self
            .land_records(QUESTS)?
            .into_iter()
            .filter(|(l, _, _)| land.is_none_or(|x| x == l))
            .map(|(_, _, q)| Value::Object(q))
            .collect();
        Ok(chain_layout(&quests))
    }

    /// Adds a quest named `name` on Land `land`, given by `giver` and in `zone` when there are.
    /// Gives its id.
    pub fn add_quest(&mut self, land: &str, name: &str, giver: &str, zone: &str) -> Result<String, String> {
        if name.trim().is_empty() {
            return Err("a quest needs a name".into());
        }
        let mut taken: BTreeSet<String> = self
            .land_records(QUESTS)?
            .into_iter()
            .map(|(_, id, _)| id)
            .collect();
        let n = taken.len() as f64;
        let id = crate::building::new_id(name, [n, 3.0, 0.0], &mut taken);
        let q = json!({
            "id": id, "name": name.trim(), "level": 1, "zone": zone, "giver": giver,
            "text": {"offer": "", "summary": ""}, "objectives": [],
        });
        let Some(Value::Object(mut q)) = tidy(q) else {
            unreachable!()
        };
        q.insert("objectives".into(), json!([]));
        self.set_land_record(land, QUESTS, &id, Some(q))?;
        Ok(id)
    }

    fn put_quest(&mut self, land: &str, id: &str, q: Map<String, Value>) -> Result<(), String> {
        let objectives = q.get("objectives").cloned().unwrap_or(json!([]));
        let mut q = match tidy(Value::Object(q)) {
            Some(Value::Object(m)) => m,
            _ => Map::new(),
        };
        // A quest always lists its objectives, even none.
        q.insert("objectives".into(), tidy(objectives).unwrap_or(json!([])));
        let before = self.quest(id).ok().map(|(_, before)| before);
        follow_map_areas(before.as_ref(), &mut q);
        self.set_land_record(land, QUESTS, id, Some(q))
    }

    /// Changes quest `id`'s fields, null taking one away; its objectives have their own. Gives it
    /// as changed.
    pub fn change_quest(
        &mut self,
        id: &str,
        fields: &Map<String, Value>,
    ) -> Result<Map<String, Value>, String> {
        let (land, mut q) = self.quest(id)?;
        for (k, v) in fields {
            if k == "id" || k == "objectives" {
                return Err(format!("{k} isn't set here"));
            }
            set_field(&mut q, k, v);
        }
        if q.get("name")
            .and_then(Value::as_str)
            .is_none_or(|n| n.trim().is_empty())
        {
            return Err("a quest needs a name".into());
        }
        self.put_quest(&land, id, q)?;
        Ok(self.quest(id)?.1)
    }

    /// Adds an objective of kind `kind` to quest `id`. Gives its id.
    pub fn add_objective(&mut self, id: &str, kind: &str) -> Result<String, String> {
        let (land, mut q) = self.quest(id)?;
        let oid = free_objective_id(&Value::Object(q.clone()));
        let o = with_kind(&json!({"id": oid}), kind)?;
        let mut objectives = q
            .get("objectives")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        objectives.push(o);
        q.insert("objectives".into(), json!(objectives));
        self.set_land_record(&land, QUESTS, id, Some(q))?;
        Ok(oid)
    }

    /// Puts objective `objective`, as JSON with its id, in quest `id`, in place of the one with its
    /// id or after the rest.
    pub fn put_objective(&mut self, id: &str, objective: &Value) -> Result<(), String> {
        let oid = s(objective, "id");
        if oid.is_empty() {
            return Err("an objective is an object with an id".into());
        }
        let (land, mut q) = self.quest(id)?;
        let mut objectives = q
            .get("objectives")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        match objectives.iter().position(|o| s(o, "id") == oid) {
            Some(i) => objectives[i] = objective.clone(),
            None => objectives.push(objective.clone()),
        }
        q.insert("objectives".into(), json!(objectives));
        self.put_quest(&land, id, q)
    }

    /// Changes objective `oid` of quest `id` to kind `kind`, keeping its id, text and map areas.
    pub fn set_objective_kind(&mut self, id: &str, oid: &str, kind: &str) -> Result<(), String> {
        let (_, q) = self.quest(id)?;
        let o = list(&Value::Object(q), "objectives")
            .iter()
            .find(|o| s(o, "id") == oid)
            .cloned()
            .ok_or_else(|| format!("quest {id} has no objective {oid}"))?;
        // Kept as made, empty target and all, for the window to fill in.
        let made = with_kind(&o, kind)?;
        let (land, mut q) = self.quest(id)?;
        let before = q.clone();
        let mut objectives = q
            .get("objectives")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for x in objectives.iter_mut().filter(|x| s(&**x, "id") == oid) {
            *x = made.clone();
        }
        q.insert("objectives".into(), json!(objectives));
        follow_map_areas(Some(&before), &mut q);
        self.set_land_record(&land, QUESTS, id, Some(q))
    }

    /// Moves objective `oid` of quest `id` to place `to`.
    pub fn move_objective(&mut self, id: &str, oid: &str, to: usize) -> Result<(), String> {
        let (land, mut q) = self.quest(id)?;
        let mut objectives = q
            .get("objectives")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let at = objectives
            .iter()
            .position(|o| s(o, "id") == oid)
            .ok_or_else(|| format!("quest {id} has no objective {oid}"))?;
        let o = objectives.remove(at);
        objectives.insert(to.min(objectives.len()), o);
        q.insert("objectives".into(), json!(objectives));
        self.set_land_record(&land, QUESTS, id, Some(q))
    }

    /// Takes objective `oid` away from quest `id`.
    pub fn remove_objective(&mut self, id: &str, oid: &str) -> Result<(), String> {
        let (land, mut q) = self.quest(id)?;
        let mut objectives = q
            .get("objectives")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let had = objectives.len();
        objectives.retain(|o| s(o, "id") != oid);
        if objectives.len() == had {
            return Err(format!("quest {id} has no objective {oid}"));
        }
        q.insert("objectives".into(), json!(objectives));
        self.set_land_record(&land, QUESTS, id, Some(q))
    }

    /// What names quest `id`: other quests chained to it and dialogues that ask about it.
    pub fn quest_uses(&mut self, id: &str) -> Result<Vec<String>, String> {
        let mut out = Vec::new();
        for (_, qid, q) in self.land_records(QUESTS)? {
            let q = Value::Object(q);
            let chained = list(&q, "after").iter().any(|a| a.as_str() == Some(id))
                || s(&q, "next") == id
                || s(&q, "breadcrumbFor") == id;
            if qid != id && chained {
                out.push(format!("quest {qid}"));
            }
        }
        let needle = Value::String(id.into()).to_string();
        for (did, d) in self.of("dialogues") {
            if Value::Object(d.clone()).to_string().contains(&needle) {
                out.push(format!("dialogue {did}"));
            }
        }
        Ok(out)
    }

    /// Takes quest `id` away, and out of the quests that name it. One something names stays, unless
    /// `anyway`.
    pub fn remove_quest(&mut self, id: &str, anyway: bool) -> Result<(), String> {
        let (land, _) = self.quest(id)?;
        let uses = self.quest_uses(id)?;
        if !uses.is_empty() && !anyway {
            return Err(format!("{} name it", uses.join(", ")));
        }
        for (other, qid, q) in self.land_records(QUESTS)? {
            if qid != id
                && let Some(q) = without_quest(&q, id)
            {
                self.set_land_record(&other, QUESTS, &qid, Some(q))?;
            }
        }
        self.set_land_record(&land, QUESTS, id, None)
    }
}

/// Quest `q` no longer coming after, leading to or standing in for quest `id`, or None where it
/// never did.
fn without_quest(q: &Map<String, Value>, id: &str) -> Option<Map<String, Value>> {
    let mut out = q.clone();
    if let Some(after) = out.get_mut("after").and_then(Value::as_array_mut) {
        after.retain(|a| a.as_str() != Some(id));
        if after.is_empty() {
            out.remove("after");
        }
    }
    for k in ["next", "breadcrumbFor"] {
        if out.get(k).and_then(Value::as_str) == Some(id) {
            out.remove(k);
        }
    }
    (out != *q).then_some(out)
}

impl crate::Editing {
    /// Check against unsaved spawns, areas and objects, including the Land's caves.
    pub fn quest_references(&self, catalog: &mut Catalog) -> Result<Known, String> {
        let mut objects: BTreeSet<String> = self
            .terrain
            .read_placed(|ps| ps.all().filter_map(|p| p.id.clone()).collect());
        let caves = &self.package.lands[&self.land].caves;
        for cave in caves.nets().filter_map(|key| caves.get(key)) {
            objects.extend(cave.objects.iter().filter_map(|p| p.id.clone()));
        }
        catalog.with_land_records(self, |c| c.known_with_objects(&self.land, objects))
    }

    /// Creates an id across all Lands, just as the command line does.
    pub fn new_quest(&mut self, name: &str) -> Result<String, String> {
        let mut taken: BTreeSet<String> = self
            .package
            .lands
            .values()
            .flat_map(|l| l.records.of(QUESTS).map(|(id, _)| id.to_owned()))
            .collect();
        let id = crate::building::new_id(name, [taken.len() as f64, 3.0, 0.0], &mut taken);
        let q = json!({"id":id,"name":name.trim(),"level":1,"objectives":[]});
        self.edit_quest(&id, Some(q.as_object().unwrap().clone()))?;
        Ok(id)
    }

    /// A quest change belongs to the same stroke history as the Land's other records.
    pub fn edit_quest(&mut self, id: &str, row: Option<Map<String, Value>>) -> Result<(), String> {
        let old = self.package.lands[&self.land].records.get(QUESTS, id).cloned();
        if row == old {
            return Ok(());
        }
        if let Some(mut row) = row {
            if row
                .get("name")
                .and_then(Value::as_str)
                .is_none_or(|s| s.trim().is_empty())
            {
                return Err("a quest needs a name".into());
            }
            row.insert("id".into(), json!(id));
            row.entry("objectives").or_insert_with(|| json!([]));
            follow_map_areas(old.as_ref(), &mut row);
            self.put_rows(QUESTS, &[row], &[])
        } else if let Some(old) = old {
            let others: Vec<_> = self
                .land_rows(QUESTS)
                .filter(|(other, _)| *other != id)
                .filter_map(|(_, q)| without_quest(q, id))
                .collect();
            self.put_rows(QUESTS, &others, &[old])
        } else {
            Ok(())
        }
    }
}

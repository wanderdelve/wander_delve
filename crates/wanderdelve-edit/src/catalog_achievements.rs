//! World achievements. Keep the author's list in order and derive stock goals from play's facts.
use crate::catalog::Catalog;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use wanderdelve_world::{
    World,
    achievements::{Achievement, DEFAULT_MAIL_FROM, StockFacts, stock_achievements, stock_facts, stock_off},
};

pub const CRITERIA: [&str; 13] = [
    "kill",
    "killEach",
    "quests",
    "gather",
    "craft",
    "gatherEach",
    "coin",
    "level",
    "explore",
    "questsDone",
    "skill",
    "recipes",
    "achievements",
];
type Record = Map<String, Value>;

/// What achievements are made from and checked against in a World, kept once it's closed.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub stock: StockFacts,
    /// The creatures its Lands place, and its quests, each by id with its name.
    pub placed: BTreeMap<String, String>,
    pub quests: BTreeMap<String, String>,
}

impl Facts {
    pub fn of(world: &World) -> Facts {
        let names: BTreeMap<_, _> = world.creatures.iter().map(|c| (&c.id, &c.name)).collect();
        let placed = world.placed.iter().map(|p| &p.creature).filter(|c| !c.is_empty());
        let quests = world.quests.by_id.iter();
        Facts {
            stock: stock_facts(world),
            placed: placed
                .map(|id| (id.clone(), names.get(id).copied().unwrap_or(id).clone()))
                .collect(),
            quests: quests.map(|(id, q)| (id.clone(), q.name.clone())).collect(),
        }
    }
}

fn valid_stock(id: &str) -> bool {
    id.strip_prefix("stock/").is_some_and(|s| {
        s == "*"
            || (!s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_/".contains(&b)))
    })
}

fn validate(r: &Record) -> Result<Achievement, String> {
    let a: Achievement = serde_json::from_value(json!(r)).map_err(|e| e.to_string())?;
    if a.id.len() != 8 || !a.id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) {
        return Err("an achievement id is eight lowercase letters or digits".into());
    }
    if a.name.trim().is_empty() || a.category.trim().is_empty() || !r.contains_key("text") {
        return Err("an achievement needs name, category and text".into());
    }
    if CRITERIA.iter().filter(|k| r.contains_key(**k)).count() != 1 || a.kind().is_empty() {
        return Err("give exactly one achievement criterion".into());
    }
    if let Some(k) = r.keys().find(|k| {
        !CRITERIA.contains(&k.as_str())
            && ![
                "name", "id", "category", "text", "title", "icon", "hidden", "items", "scope", "notes",
            ]
            .contains(&k.as_str())
    }) {
        return Err(format!("unknown achievement field {k}"));
    }
    if r.contains_key("scope") && (a.scope != "account" || a.achievements.is_none()) {
        return Err("only an aggregate can have account scope".into());
    }
    if a.items.len() > 12 || a.items.iter().any(|i| i.item.is_empty()) {
        return Err("give up to twelve reward items".into());
    }
    if let Some(items) = r.get("items").and_then(Value::as_array)
        && items
            .iter()
            .any(|v| v.get("count").is_some_and(|n| n.as_i64().unwrap_or(0) < 1))
    {
        return Err("reward counts must be positive".into());
    }
    if r.get("notes").is_some_and(|v| !v.is_string()) || r.contains_key("title") && a.title.is_empty() {
        return Err("notes must be text and a title cannot be empty".into());
    }
    let kind = a.kind();
    let v = &r[kind];
    let allowed: &[&str] = match kind {
        "level" => &["level", "class", "origin"],
        "skill" => &["skill", "profession"],
        "recipes" => &["profession"],
        "gatherEach" => &["profession", "nodes"],
        "explore" => &["zone", "continent"],
        "questsDone" => &["quests", "zone", "continent"],
        "kill" => &["creature", "classification", "rare", "zone", "count"],
        "quests" => &["zone", "count"],
        "gather" | "craft" => &["profession", "count"],
        "coin" => &["count"],
        _ => &[],
    };
    if let Some(m) = v.as_object()
        && let Some(k) = m.keys().find(|k| !allowed.contains(&k.as_str()))
    {
        return Err(format!("unknown {kind} field {k}"));
    }
    if let Some(c) = v.get("classification")
        && !["trivial", "normal", "elite", "boss"].contains(&c.as_str().unwrap_or_default())
    {
        return Err("unknown kill classification".into());
    }
    let list = |v: &Value| {
        v.as_array().is_some_and(|a| {
            !a.is_empty()
                && a.iter()
                    .filter_map(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .collect::<BTreeSet<_>>()
                    .len()
                    == a.len()
        })
    };
    let profession = v["profession"].as_str().is_some_and(|s| !s.is_empty());
    let ok = match kind {
        "level" => a.goal() >= 2,
        "skill" => profession && (2..=300).contains(&a.goal()),
        "recipes" => profession,
        "killEach" | "achievements" => list(v),
        "gatherEach" => profession && list(&v["nodes"]),
        "explore" | "questsDone" => {
            v.as_object().is_some_and(|m| m.len() == 1)
                && (["zone", "continent"]
                    .iter()
                    .any(|k| v[k].as_str().is_some_and(|s| !s.is_empty()))
                    || kind == "questsDone" && list(&v["quests"]))
        }
        _ => a.goal() > 0,
    };
    if !ok {
        return Err(format!("invalid {kind} criterion"));
    }
    Ok(a)
}

impl Catalog {
    pub fn achievement_file(&self) -> Result<Record, String> {
        if self.of("world").next().is_none() {
            return Err("achievements belong to a World package".into());
        }
        let mut r = self.get("world", "achievements").cloned().unwrap_or_default();
        r.entry("version").or_insert(json!(1));
        r.entry("achievements").or_insert(json!([]));
        r.entry("off").or_insert(json!([]));
        if r["version"] != 1 || !r["achievements"].is_array() || !r["off"].is_array() {
            return Err("invalid World achievements file".into());
        }
        Ok(r)
    }

    fn keep_achievements(&mut self, mut r: Record) -> Result<(), String> {
        for k in ["achievements", "off"] {
            if r[k] == json!([]) {
                r.remove(k);
            }
        }
        let keep = r.keys().any(|k| k != "version" && k != "id");
        self.set_record("world", "achievements", keep.then_some(r))
    }

    /// With an id, patch that goal. Otherwise append one, assigning an id if needed.
    pub fn put_achievement(&mut self, id: Option<&str>, fields: &Record) -> Result<Record, String> {
        let mut file = self.achievement_file()?;
        let list = file
            .get_mut("achievements")
            .and_then(Value::as_array_mut)
            .ok_or("missing achievements")?;
        let mut r = if let Some(id) = id {
            let mut r = list
                .iter()
                .find(|v| v["id"] == id)
                .and_then(Value::as_object)
                .cloned()
                .ok_or_else(|| format!("no achievement {id}"))?;
            if CRITERIA
                .iter()
                .any(|&k| fields.get(k).is_some_and(|v| !v.is_null()))
            {
                for k in CRITERIA {
                    r.remove(k);
                }
            }
            r.extend(fields.clone());
            r.insert("id".into(), json!(id));
            r
        } else {
            let mut taken = list
                .iter()
                .filter_map(|v| v["id"].as_str().map(str::to_owned))
                .collect::<BTreeSet<_>>();
            let mut r = fields.clone();
            if let Some(v) = r.get("id") {
                if v.as_str().is_some_and(|s| taken.contains(s)) {
                    return Err(format!("achievement {v} already exists"));
                }
            } else {
                let name = fields.get("name").and_then(Value::as_str).unwrap_or_default();
                r.insert(
                    "id".into(),
                    json!(crate::building::new_id(name, [0.; 3], &mut taken)),
                );
            }
            r
        };
        r.retain(|_, v| !v.is_null());
        validate(&r)?;
        if let Some(existing) = list.iter_mut().find(|v| v["id"] == r["id"]) {
            *existing = json!(r);
        } else {
            list.push(json!(r));
        }
        self.keep_achievements(file)?;
        Ok(r)
    }

    pub fn remove_achievement(&mut self, id: &str) -> Result<(), String> {
        let mut file = self.achievement_file()?;
        let list = file
            .get_mut("achievements")
            .and_then(Value::as_array_mut)
            .ok_or("missing achievements")?;
        let pos = list
            .iter()
            .position(|v| v["id"] == id)
            .ok_or_else(|| format!("no achievement {id}"))?;
        list.remove(pos);
        self.keep_achievements(file)
    }

    pub fn achievement_stock(&mut self, id: &str, on: bool) -> Result<(), String> {
        if !valid_stock(id) {
            return Err("expected a stock id, template or stock/*".into());
        }
        let mut file = self.achievement_file()?;
        let off = file
            .get_mut("off")
            .and_then(Value::as_array_mut)
            .ok_or("missing off list")?;
        off.retain(|v| v != id);
        if !on {
            off.push(json!(id));
        }
        self.keep_achievements(file)
    }

    pub fn achievement_mail_from(&mut self, name: Option<&str>) -> Result<(), String> {
        let mut file = self.achievement_file()?;
        if let Some(name) = name {
            if name.trim().is_empty() {
                return Err("give a sender name".into());
            }
            file.insert("mailFrom".into(), json!(name.trim()));
        } else {
            file.remove("mailFrom");
        }
        self.keep_achievements(file)
    }

    /// Turns stock achievement `id` on again, or all that a template or stock/* covers. Where what turns it off covers others too, such as
    /// stock/coin, those stay off, each by its own id.
    pub fn achievement_stock_on(&mut self, id: &str, facts: &Facts) -> Result<(), String> {
        let mut file = self.achievement_file()?;
        let off: Vec<String> = serde_json::from_value(file["off"].clone()).map_err(|e| e.to_string())?;
        let (over, mut kept): (Vec<_>, Vec<_>) = off
            .into_iter()
            .partition(|o| stock_off(std::slice::from_ref(o), id));
        let others = stock_achievements(&facts.stock).into_iter().map(|a| a.id);
        let on = [id.to_string()];
        for other in others.filter(|o| !stock_off(&on, o) && stock_off(&over, o)) {
            if !stock_off(&kept, &other) {
                kept.push(other);
            }
        }
        file.insert("off".into(), json!(kept));
        self.keep_achievements(file)
    }

    pub fn achievements(&self, facts: &Facts) -> Result<Value, String> {
        let file = self.achievement_file()?;
        let (placed, quests, facts) = (&facts.placed, &facts.quests, &facts.stock);
        let off: Vec<String> = serde_json::from_value(file["off"].clone()).map_err(|e| e.to_string())?;
        let (stock, disabled): (Vec<_>, Vec<_>) = stock_achievements(facts)
            .into_iter()
            .partition(|a| !stock_off(&off, &a.id));
        let mut kept = Vec::new();
        for a in stock {
            let mut v = json!(a);
            v["stock"] = json!(true);
            kept.push(v);
        }
        let own = file["achievements"].as_array().ok_or("missing achievements")?;
        kept.extend(own.iter().cloned());
        let by_id: BTreeMap<_, _> = kept.iter().filter_map(|a| Some((a["id"].as_str()?, a))).collect();
        let mut problems = Vec::new();
        for v in own {
            let mut say = |text: String| problems.push(json!({"id":v["id"],"text":text}));
            let Some(record) = v.as_object() else {
                say("expected an achievement".into());
                continue;
            };
            let a = match validate(record) {
                Ok(a) => a,
                Err(e) => {
                    say(e);
                    continue;
                }
            };
            if kept.iter().filter(|b| b["id"] == a.id).count() > 1 {
                say("duplicate achievement id".into());
            }
            for creature in a
                .kill
                .iter()
                .map(|k| &k.creature)
                .chain(a.kill_each.iter().flatten())
            {
                if !creature.is_empty() && !placed.contains_key(creature) {
                    say(format!("no Land places {creature}"));
                }
            }
            for k in ["kill", "quests", "explore", "questsDone"] {
                let enough = |z: &wanderdelve_world::achievements::StockZone| match k {
                    "explore" => z.locations > 0,
                    "kill" => true,
                    _ => z.quests > 0,
                };
                if let Some(id) = v[k]["zone"].as_str()
                    && !facts
                        .continents
                        .iter()
                        .flat_map(|c| &c.zones)
                        .any(|z| z.id == id && enough(z))
                {
                    say(format!("missing or empty zone {id} for {k}"));
                }
                if let Some(id) = v[k]["continent"].as_str()
                    && !facts
                        .continents
                        .iter()
                        .any(|c| c.key == id && c.zones.iter().any(enough))
                {
                    say(format!("missing or empty Land {id} for {k}"));
                }
            }
            for id in a.quests_done.iter().flat_map(|q| &q.quests) {
                if !quests.contains_key(id) {
                    say(format!("no quest {id}"));
                }
            }
            if let Some(l) = &a.level {
                if l.level > facts.level_cap {
                    say(format!("level cap is {}", facts.level_cap));
                }
                if !l.class.is_empty() && !facts.classes.iter().any(|c| c.id == l.class) {
                    say(format!("no class {}", l.class));
                }
                if !l.origin.is_empty() && !facts.origins.iter().any(|o| o.id == l.origin) {
                    say(format!("no origin {}", l.origin));
                }
            }
            for k in ["gather", "craft", "gatherEach", "skill", "recipes"] {
                let Some(id) = v[k]["profession"].as_str() else {
                    continue;
                };
                let Some(p) = facts.professions.iter().find(|p| p.id == id) else {
                    say(format!("no profession {id}"));
                    continue;
                };
                if k == "recipes" && p.recipes == 0 {
                    say(format!("{id} has no recipes"));
                }
                if k == "skill" && a.goal() > p.ranks.iter().copied().max().unwrap_or(0) {
                    say(format!("skill exceeds {id}'s highest rank"));
                }
                for node in a.gather_each.iter().flat_map(|g| &g.nodes) {
                    if !p.nodes.contains(node) {
                        say(format!("{id} has no node {node}"));
                    }
                }
            }
            if let Some(parts) = &a.achievements {
                for id in parts {
                    if !by_id.contains_key(id.as_str()) {
                        say(format!("no achievement {id}"));
                    }
                }
                if needs_itself(&a.id, &by_id) {
                    say("achievement needs itself".into());
                }
            }
        }
        Ok(
            json!({"achievements":kept,"off":disabled,"mailFrom":file.get("mailFrom").and_then(Value::as_str).unwrap_or(DEFAULT_MAIL_FROM),"problems":problems}),
        )
    }
}

fn needs_itself(id: &str, all: &BTreeMap<&str, &Value>) -> bool {
    let mut pending = vec![id];
    let mut seen = BTreeSet::new();
    while let Some(next) = pending.pop() {
        if !seen.insert(next) {
            continue;
        }
        if let Some(parts) = all.get(next).and_then(|v| v["achievements"].as_array()) {
            for other in parts.iter().filter_map(Value::as_str) {
                if other == id {
                    return true;
                }
                pending.push(other);
            }
        }
    }
    false
}

#[cfg(test)]
#[path = "catalog_achievements_tests.rs"]
mod tests;

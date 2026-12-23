//! The classes editor, as the old browser editor had it (`classes/classFile.js`,
//! `classChoices.js` and the forms built on them): a package's classes, each with its abilities,
//! statuses, units, specializations and resources, its talent tiers, and what's wrong with it.
//! The forms' many choices for an ability's or status's fields are the window's: here an entry is
//! put whole, as JSON, and the class is checked as the game checks it.

use std::collections::BTreeSet;

use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::catalog::Catalog;
use crate::json::{list, set_field, text as s};

pub const CLASSES: &str = "classes";

/// Changes a modify can make that every ability or status has, so they need no parameter of the
/// same name.
pub const BUILT_IN_CHANGES: [&str; 32] = [
    "cost",
    "cooldown",
    "amount",
    "absorb",
    "lockout",
    "cone",
    "distance",
    "limit",
    "uses",
    "delay",
    "cooldownRate",
    "tickRate",
    "channelDuration",
    "channelTicks",
    "castTime",
    "charges",
    "range",
    "radius",
    "maxTargets",
    "duration",
    "damage",
    "healing",
    "critChance",
    "critDamage",
    "critHealing",
    "resourceGain",
    "byExtraSpent",
    "maxStacks",
    "mastery",
    "every",
    "others",
    "stacks",
];

/// The levels the game offers a talent tier at: every TALENT_TIER_STEP from FIRST_TALENT_TIER to
/// LAST_TALENT_TIER. A class fills them, or leaves them empty.
pub const TALENT_TIER_STEP: i64 = 5;
pub const FIRST_TALENT_TIER: i64 = 15;
pub const LAST_TALENT_TIER: i64 = 60;
const MIN_TALENTS_IN_TIER: usize = 3;
const MAX_TALENTS_IN_TIER: usize = 6;
const MIN_TALENTS_ON_OFFER: usize = 2;

/// The lists of parts a class has, and the key each part's kept by.
pub const PART_LISTS: [(&str, &str); 5] = [
    ("abilities", "id"),
    ("statuses", "id"),
    ("units", "id"),
    ("specializations", "id"),
    ("resources", "key"),
];

/// The kinds of resource, and what a new one of each is called and looks like.
pub const RESOURCE_KINDS: [(&str, &str, &str); 4] = [
    ("mana", "Mana", "#4080e0"),
    ("energy", "Energy", "#f0d040"),
    ("rage", "Rage", "#d04040"),
    ("points", "Points", "#e8c860"),
];
pub const MOST_RESOURCES: usize = 3;

/// A class's own fields, those that aren't its parts or talents.
const FIELDS: [&str; 15] = [
    "name",
    "description",
    "levelCurve",
    "healCurve",
    "colors",
    "primaryStats",
    "armor",
    "weapons",
    "offhands",
    "startingGear",
    "passives",
    "mastery",
    "notes",
    "look",
    "icon",
];

/// A class as the list shows it.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ClassRow {
    pub id: String,
    pub name: String,
    pub abilities: usize,
    pub specializations: usize,
    pub problems: usize,
}

pub fn is_talent_tier(level: i64) -> bool {
    level >= FIRST_TALENT_TIER && (level - FIRST_TALENT_TIER) % TALENT_TIER_STEP == 0
}

fn name_or<'a>(v: &'a Value, or: &'a str) -> &'a str {
    Some(s(v, "name")).filter(|n| !n.is_empty()).unwrap_or(or)
}

fn offered_to(talent: &Value, spec: Option<&str>) -> bool {
    list(talent, "grants").iter().any(|g| {
        let gs = s(g, "spec");
        gs.is_empty() || Some(gs) == spec
    })
}

/// What's wrong with class `made`, as sentences: what it names that it doesn't have, and the
/// rules its talents, costs, units, modifies and resources break.
pub fn class_problems(made: &Value) -> Vec<String> {
    let mut out = wanderdelve_rules::combat::reference_problems(&made.to_string())
        .unwrap_or_else(|e| vec![format!("The class doesn't read: {e}")]);
    for a in list(made, "abilities") {
        let w = name_or(a, "An ability");
        let all = list(a, "cost")
            .iter()
            .filter(|c| c.get("all").and_then(Value::as_bool) == Some(true))
            .count();
        if all > 1 {
            out.push(format!(
                "{w} spends all of more than one resource, so it can't tell what to scale with."
            ));
        }
        let scales = list(a, "effects").iter().any(|e| {
            e.get("durationPerSpent").is_some() || e.get("amount").and_then(|m| m.get("perSpent")).is_some()
        });
        if all == 0 && scales {
            out.push(format!("{w} scales with points spent, but no cost spends all."));
        }
    }
    let specs: Vec<&str> = list(made, "specializations").iter().map(|x| s(x, "id")).collect();
    let empty = Map::new();
    let tiers = made.get("talents").and_then(Value::as_object).unwrap_or(&empty);
    let mut keys: Vec<(&String, &Value)> = tiers.iter().collect();
    keys.sort_by_key(|(k, _)| k.parse::<i64>().unwrap_or(i64::MAX));
    for (key, talents) in keys {
        let level = key.parse::<i64>().unwrap_or(-1);
        if !is_talent_tier(level) {
            out.push(format!(
                "Talents at level {key} aren't in a tier: tiers come every {TALENT_TIER_STEP} levels from {FIRST_TALENT_TIER}."
            ));
        }
        let talents = talents.as_array().map_or(&[][..], Vec::as_slice);
        if talents.is_empty() {
            continue;
        }
        if !(MIN_TALENTS_IN_TIER..=MAX_TALENTS_IN_TIER).contains(&talents.len()) {
            out.push(format!(
                "The level {key} tier has {} talents, and needs {MIN_TALENTS_IN_TIER} to {MAX_TALENTS_IN_TIER}.",
                talents.len()
            ));
        }
        let above = tiers
            .get(&(level - TALENT_TIER_STEP).to_string())
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice);
        for t in talents {
            let r = s(t, "requires");
            if !r.is_empty() && !above.iter().any(|a| s(a, "id") == r) {
                out.push(format!(
                    "{} requires a talent that isn't in the tier directly above ({r}).",
                    name_or(t, "A talent")
                ));
            }
        }
        let spec_list: Vec<Option<&str>> = if specs.is_empty() {
            vec![None]
        } else {
            specs.iter().map(|x| Some(*x)).collect()
        };
        for spec in spec_list {
            let offered: Vec<&Value> = talents.iter().filter(|t| offered_to(t, spec)).collect();
            let picks: Vec<&Value> = above.iter().filter(|a| offered_to(a, spec)).collect();
            let pick_list: Vec<Option<&Value>> = if picks.is_empty() {
                vec![None]
            } else {
                picks.into_iter().map(Some).collect()
            };
            for pick in pick_list {
                let open = offered
                    .iter()
                    .filter(|t| {
                        let r = s(t, "requires");
                        r.is_empty() || pick.is_some_and(|p| s(p, "id") == r)
                    })
                    .count();
                if open < MIN_TALENTS_ON_OFFER {
                    let mut who = Vec::new();
                    if let Some(sp) = spec {
                        who.push(format!("the {sp} specialization"));
                    }
                    if let Some(p) = pick {
                        who.push(format!("{} picked above", name_or(p, s(p, "id"))));
                    }
                    let who = if who.is_empty() {
                        String::new()
                    } else {
                        format!(" to {}", who.join(" with "))
                    };
                    out.push(format!(
                        "The level {key} tier offers only {open}{who}, and has to offer at least {MIN_TALENTS_ON_OFFER}."
                    ));
                }
            }
        }
    }
    for u in list(made, "units") {
        let has: BTreeSet<&str> = list(u, "abilities").iter().filter_map(Value::as_str).collect();
        for id in list(u, "autocast").iter().filter_map(Value::as_str) {
            if !has.contains(id) {
                out.push(format!(
                    "{} autocasts an ability it doesn't have ({id}).",
                    name_or(u, "A unit")
                ));
            }
        }
    }
    for st in list(made, "statuses") {
        let w = name_or(st, "A status");
        for e in list(st, "effects").iter().filter(|e| s(e, "type") == "modify") {
            let tag = s(e, "tag");
            if list(e, "abilities").is_empty() && tag.is_empty() && list(e, "statuses").is_empty() {
                out.push(format!("{w} needs an ability, a tag or a status to modify."));
            }
            let change = s(e, "change");
            if !change.is_empty() && !BUILT_IN_CHANGES.contains(&change) && tag.is_empty() {
                let named = |kind: &str, ids: &str| -> Vec<&Value> {
                    let ids: BTreeSet<&str> = list(e, ids).iter().filter_map(Value::as_str).collect();
                    list(made, kind)
                        .iter()
                        .filter(|x| ids.contains(s(x, "id")))
                        .collect()
                };
                for t in named("abilities", "abilities")
                    .into_iter()
                    .chain(named("statuses", "statuses"))
                {
                    let names = list(t, "effects").iter().any(|f| {
                        s(f, "param") == change || f.get("effect").is_some_and(|g| s(g, "param") == change)
                    });
                    if !names {
                        out.push(format!(
                            "{w} changes \"{change}\", which {} doesn't name.",
                            name_or(t, s(t, "id"))
                        ));
                    }
                }
            }
        }
    }
    let keys: Vec<&str> = list(made, "resources").iter().map(|r| s(r, "key")).collect();
    let good = |k: &str| {
        k.chars().next().is_some_and(|c| c.is_ascii_lowercase())
            && k.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    };
    if keys.iter().any(|k| !good(k)) {
        out.push(
            "A resource's key has to be lowercase letters, digits and _, starting with a letter.".into(),
        );
    }
    if keys.iter().collect::<BTreeSet<_>>().len() != keys.len() {
        out.push("Two resources have the same key.".into());
    }
    out
}

/// What it starts holding is always something it can hold: what's picked, or else the first it
/// has.
fn settle_starting_gear(made: &mut Map<String, Value>) {
    let first = |k: &str, made: &Map<String, Value>| {
        made.get(k)
            .and_then(Value::as_array)
            .and_then(|l| l.first())
            .and_then(Value::as_str)
            .map(str::to_string)
    };
    let holds = |k: &str, v: &str, made: &Map<String, Value>| {
        made.get(k)
            .and_then(Value::as_array)
            .is_some_and(|l| l.iter().any(|x| x.as_str() == Some(v)))
    };
    let mut gear = made
        .get("startingGear")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    for (slot, from) in [("weapon", "weapons"), ("offhand", "offhands")] {
        let now = gear.get(slot).and_then(Value::as_str).unwrap_or("").to_string();
        if now.is_empty() || !holds(from, &now, made) {
            match first(from, made) {
                Some(f) => gear.insert(slot.into(), json!(f)),
                None => gear.remove(slot),
            };
        }
    }
    if gear.is_empty() {
        made.remove("startingGear");
    } else {
        made.insert("startingGear".into(), Value::Object(gear));
    }
}

fn part_key(kind: &str) -> Result<&'static str, String> {
    PART_LISTS
        .iter()
        .find(|(k, _)| *k == kind)
        .map(|(_, key)| *key)
        .ok_or_else(|| {
            format!(
                "a class has no list {kind}: one of abilities, statuses, units, specializations or resources"
            )
        })
}

impl Catalog {
    /// The package's classes, by name.
    pub fn classes(&self) -> Vec<ClassRow> {
        let mut out: Vec<ClassRow> = self
            .of(CLASSES)
            .map(|(id, c)| {
                let v = Value::Object(c.clone());
                ClassRow {
                    id: id.to_string(),
                    name: s(&v, "name").to_string(),
                    abilities: list(&v, "abilities").len(),
                    specializations: list(&v, "specializations").len(),
                    problems: class_problems(&v).len() + self.missing_icons(&v).len(),
                }
            })
            .collect();
        out.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        out
    }

    /// Class `id`, the package's own.
    pub fn class(&self, id: &str) -> Result<Map<String, Value>, String> {
        self.get(CLASSES, id)
            .cloned()
            .ok_or_else(|| format!("there's no class {id}"))
    }

    /// What's wrong with class `id`, with the icons it names that no package has, once it's read
    /// among its packages.
    pub fn check_class(&self, id: &str) -> Result<Vec<String>, String> {
        let v = Value::Object(self.class(id)?);
        let mut out = class_problems(&v);
        out.extend(self.missing_icons(&v));
        Ok(out)
    }

    /// The icons class `made`'s abilities and statuses name that no package it's read among has,
    /// as sentences. None till it's read among its packages.
    fn missing_icons(&self, made: &Value) -> Vec<String> {
        use wanderdelve_source::icons::Icons;
        let Some(icons) = self.set().and_then(|set| Icons::of(set, self.slug()).ok()) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for p in icons.missing(CLASSES, made) {
            let mut c = p.chars();
            out.push(
                c.next()
                    .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
                    + ".",
            );
        }
        out
    }

    /// Adds a class named `name`, with nothing in it yet. Gives its id.
    pub fn add_class(&mut self, name: &str) -> Result<String, String> {
        if name.trim().is_empty() {
            return Err("a class needs a name".into());
        }
        let mut taken: BTreeSet<String> = self.of(CLASSES).map(|(id, _)| id.to_string()).collect();
        let n = taken.len() as f64;
        let id = crate::building::new_id(name, [n, 1.0, 0.0], &mut taken);
        let Value::Object(c) = json!({"id": id, "name": name.trim()}) else {
            unreachable!()
        };
        self.set_record(CLASSES, &id, Some(c))?;
        Ok(id)
    }

    /// Changes class `id`'s own fields, null taking one away, keeping what it starts holding
    /// something it can hold.
    pub fn change_class(
        &mut self,
        id: &str,
        fields: &Map<String, Value>,
    ) -> Result<Map<String, Value>, String> {
        let mut c = self.class(id)?;
        for (k, v) in fields {
            if !FIELDS.contains(&k.as_str()) {
                return Err(format!(
                    "{k} isn't set here: one of {}; parts and talents have their own",
                    FIELDS.join(", ")
                ));
            }
            set_field(&mut c, k, v);
        }
        if c.get("name")
            .and_then(Value::as_str)
            .is_none_or(|n| n.trim().is_empty())
        {
            return Err("a class needs a name".into());
        }
        settle_starting_gear(&mut c);
        self.set_record(CLASSES, id, Some(c.clone()))?;
        Ok(c)
    }

    /// Takes class `id` away. One an origin the World offers opens stays, unless `anyway`, which
    /// takes it out of those offers too.
    pub fn remove_class(&mut self, id: &str, anyway: bool) -> Result<(), String> {
        self.class(id)?;
        let offers = self.offers();
        let opening: Vec<String> = offers
            .iter()
            .filter(|o| o.classes.as_ref().is_some_and(|c| c.iter().any(|x| x == id)))
            .map(|o| o.origin.clone())
            .collect();
        if !opening.is_empty() {
            if !anyway {
                return Err(format!("origins {} open it", opening.join(", ")));
            }
            let mut changed: Vec<_> = offers
                .into_iter()
                .filter(|o| opening.contains(&o.origin))
                .collect();
            for o in &mut changed {
                let classes = o.classes.as_mut().expect("opens classes");
                classes.retain(|x| x != id);
                if classes.is_empty() {
                    return Err(format!(
                        "{} opens only {id}: give it another class first",
                        o.origin
                    ));
                }
            }
            for o in &changed {
                self.set_offer(o)?;
            }
        }
        self.set_record(CLASSES, id, None)
    }

    /// A new part for list `kind` of class `class`: an ability at level 1 aiming at an enemy in
    /// melee, a buff status, a unit, a specialization, or a resource of `resource_kind`. Gives its
    /// id or key.
    pub fn add_part(
        &mut self,
        class: &str,
        kind: &str,
        resource_kind: Option<&str>,
    ) -> Result<String, String> {
        let c = self.class(class)?;
        let key = part_key(kind)?;
        let v = Value::Object(c.clone());
        let mut taken: BTreeSet<String> = list(&v, kind).iter().map(|p| s(p, key).to_string()).collect();
        let part = if kind == "resources" {
            if taken.len() >= MOST_RESOURCES {
                return Err(format!("a class has at most {MOST_RESOURCES} resources"));
            }
            let rk = resource_kind.unwrap_or("mana");
            let (_, name, color) = RESOURCE_KINDS
                .iter()
                .find(|(k, _, _)| *k == rk)
                .ok_or_else(|| format!("there's no kind of resource {rk}: mana, energy, rage or points"))?;
            let mut k = rk.to_string();
            let mut n = 2;
            while taken.contains(&k) {
                k = format!("{rk}{n}");
                n += 1;
            }
            let mut r = json!({"key": k, "kind": rk, "name": name, "color": color});
            if rk == "points" {
                r["max"] = json!(5);
            }
            r
        } else {
            let n = taken.len() as f64;
            let id = crate::building::new_id(&format!("{class} {kind}"), [n, 2.0, 0.0], &mut taken);
            match kind {
                "abilities" => {
                    json!({"id": id, "name": "new ability", "level": 1, "target": "enemy", "range": "melee", "effects": []})
                }
                "statuses" => json!({"id": id, "name": "new status", "kind": "buff", "effects": []}),
                "units" => json!({"id": id, "name": "new unit"}),
                _ => json!({"id": id, "name": "new specialization"}),
            }
        };
        let id = s(&part, key).to_string();
        self.put_part(class, kind, &part)?;
        Ok(id)
    }

    /// Puts part `part` in list `kind` of class `class`, in place of the one with its id or key,
    /// or after the rest.
    pub fn put_part(&mut self, class: &str, kind: &str, part: &Value) -> Result<(), String> {
        let key = part_key(kind)?;
        let id = s(part, key);
        if id.is_empty() {
            return Err(format!("a part of {kind} is an object with its {key}"));
        }
        let mut c = self.class(class)?;
        let mut parts = c.get(kind).and_then(Value::as_array).cloned().unwrap_or_default();
        match parts.iter().position(|p| s(p, key) == id) {
            Some(i) => parts[i] = part.clone(),
            None => parts.push(part.clone()),
        }
        c.insert(kind.into(), json!(parts));
        self.set_record(CLASSES, class, Some(c))
    }

    /// Takes part `id` of list `kind` away from class `class`. One the class names elsewhere
    /// stays, unless `anyway`. A specialization's talents go back to every specialization.
    pub fn remove_part(&mut self, class: &str, kind: &str, id: &str, anyway: bool) -> Result<(), String> {
        let key = part_key(kind)?;
        let mut c = self.class(class)?;
        let before: BTreeSet<String> = class_problems(&Value::Object(c.clone())).into_iter().collect();
        let mut parts = c.get(kind).and_then(Value::as_array).cloned().unwrap_or_default();
        let had = parts.len();
        parts.retain(|p| s(p, key) != id);
        if parts.len() == had {
            return Err(format!("{class} has no {kind} part {id}"));
        }
        if parts.is_empty() {
            c.remove(kind);
        } else {
            c.insert(kind.into(), json!(parts));
        }
        if kind == "specializations"
            && let Some(tiers) = c.get_mut("talents").and_then(Value::as_object_mut)
        {
            for t in tiers.values_mut().filter_map(Value::as_array_mut).flatten() {
                for g in t
                    .get_mut("grants")
                    .and_then(Value::as_array_mut)
                    .into_iter()
                    .flatten()
                {
                    if g.get("spec").and_then(Value::as_str) == Some(id)
                        && let Some(g) = g.as_object_mut()
                    {
                        g.remove("spec");
                    }
                }
            }
        }
        let new: Vec<String> = class_problems(&Value::Object(c.clone()))
            .into_iter()
            .filter(|p| !before.contains(p) && p.contains(id))
            .collect();
        if !new.is_empty() && !anyway {
            return Err(format!("the class still names it: {}", new.join(" ")));
        }
        self.set_record(CLASSES, class, Some(c))
    }

    /// Puts talent `talent` in the tier at `level` of class `class`, in place of the one with its
    /// id or after the rest.
    pub fn put_talent(&mut self, class: &str, level: i64, talent: &Value) -> Result<(), String> {
        if !is_talent_tier(level) || level > LAST_TALENT_TIER {
            return Err(format!(
                "talent tiers come every {TALENT_TIER_STEP} levels from {FIRST_TALENT_TIER} to {LAST_TALENT_TIER}"
            ));
        }
        let id = s(talent, "id");
        if id.is_empty() {
            return Err("a talent is an object with an id".into());
        }
        let mut c = self.class(class)?;
        let tiers = c.entry("talents").or_insert_with(|| json!({}));
        let tier = tiers
            .as_object_mut()
            .ok_or("its talents aren't an object")?
            .entry(level.to_string())
            .or_insert_with(|| json!([]));
        let tier = tier.as_array_mut().ok_or("a tier isn't a list")?;
        match tier.iter().position(|t| s(t, "id") == id) {
            Some(i) => tier[i] = talent.clone(),
            None if tier.len() >= MAX_TALENTS_IN_TIER => {
                return Err(format!("a tier holds at most {MAX_TALENTS_IN_TIER} talents"));
            }
            None => tier.push(talent.clone()),
        }
        self.set_record(CLASSES, class, Some(c))
    }

    /// Adds a new talent to the tier at `level`, granting nothing yet. Gives its id.
    pub fn add_talent(&mut self, class: &str, level: i64) -> Result<String, String> {
        let c = Value::Object(self.class(class)?);
        let mut taken: BTreeSet<String> = c
            .get("talents")
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(|t| t.values())
            .flat_map(|t| t.as_array().cloned().unwrap_or_default())
            .map(|t| s(&t, "id").to_string())
            .collect();
        let n = taken.len() as f64;
        let id = crate::building::new_id(&format!("{class} talent"), [n, level as f64, 0.0], &mut taken);
        self.put_talent(
            class,
            level,
            &json!({"id": id, "name": "new talent", "grants": []}),
        )?;
        Ok(id)
    }

    /// Takes talent `id` away from class `class`, and makes those after it in the tier below that
    /// required it always on offer.
    pub fn remove_talent(&mut self, class: &str, id: &str) -> Result<(), String> {
        let mut c = self.class(class)?;
        let tiers = c
            .get_mut("talents")
            .and_then(Value::as_object_mut)
            .ok_or_else(|| format!("{class} has no talents"))?;
        let mut found = false;
        for tier in tiers.values_mut().filter_map(Value::as_array_mut) {
            let had = tier.len();
            tier.retain(|t| s(t, "id") != id);
            found |= tier.len() < had;
            for t in tier.iter_mut() {
                if s(t, "requires") == id
                    && let Some(t) = t.as_object_mut()
                {
                    t.remove("requires");
                }
            }
        }
        if !found {
            return Err(format!("{class} has no talent {id}"));
        }
        tiers.retain(|_, t| t.as_array().is_none_or(|t| !t.is_empty()));
        self.set_record(CLASSES, class, Some(c))
    }
}

//! Creature and NPC definitions, as in bestiary/creatureFile.js and npcFile.js.
//! A placement's name, stock and dialogue stay on the Land.
use crate::json::set_field;
use crate::{
    catalog::Catalog,
    catalog_definitions::{Definition, Fields},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use wanderdelve_world::{
    ROOM_FEATURES,
    creatures::{Creature, Phase},
    kits::{AbilityPick, Kit},
};

pub const CATEGORIES: [&str; 10] = [
    "beast",
    "humanoid",
    "undead",
    "elemental",
    "demon",
    "dragonkin",
    "giant",
    "mechanical",
    "aberration",
    "critter",
];

fn pick_id(v: &Value) -> &str {
    v.as_str().or_else(|| v["id"].as_str()).unwrap_or("")
}

impl Catalog {
    /// Choices for the units editor. The kit records include the ranges and defaults
    /// of their ability parameters. Other packages' names stay qualified.
    pub fn unit_choices(&mut self) -> Value {
        let kits = self
            .nameable("kits")
            .into_iter()
            .filter_map(|row| {
                let mut kit = self.named("kits", &row.id)?;
                kit.insert("id".into(), json!(row.id));
                Some(kit)
            })
            .collect::<Vec<_>>();
        json!({"categories":CATEGORIES,"bodies":self.bodies(),"kits":kits,
            "abilities":self.nameable("abilities"),"statuses":self.nameable("statuses"),
            "factions":self.nameable("factions"),"items":self.nameable("items"),
            "bossTracks":self.boss_tracks()})
    }

    /// Whether a creature's phases and intermissions can be played: each starts by something, an
    /// intermission ends by something, healths are shares, tactics are of a kind there is, and
    /// the abilities they use are there.
    fn check_phases(&mut self, c: &Creature, from: &str) -> Result<(), String> {
        self.check_phase_lists(&c.phases, &c.intermissions, from)
    }

    /// Whether a creature's layers can be played: each is named, once, with its levels in order,
    /// its abilities there, and its phases playable, each phase it puts before another naming one
    /// of the creature's.
    fn check_layers(&mut self, c: &Creature, from: &str) -> Result<(), String> {
        let mut names = BTreeSet::new();
        for l in &c.layers {
            if l.name.trim().is_empty() {
                return Err("give each layer a name".into());
            }
            if !names.insert(l.name.as_str()) {
                return Err(format!("two layers are named {}", l.name));
            }
            let named = format!("layer {}", l.name);
            let (lo, hi) = (l.min_level.unwrap_or(1), l.max_level.unwrap_or(i64::MAX));
            if lo < 1 || hi < lo {
                return Err(format!(
                    "{named}: its levels need a positive lowest and highest in order"
                ));
            }
            let mut ids: Vec<String> = l.tactics.clone();
            for p in &l.abilities {
                self.check_pick(&mut p.clone(), from)
                    .map_err(|e| format!("{named}: {e}"))?;
            }
            ids.retain(|id| !l.abilities.iter().any(|p| &p.id == id));
            for id in ids {
                let pick = AbilityPick {
                    id,
                    ..Default::default()
                };
                self.check_pick(&mut pick.clone(), from)
                    .map_err(|e| format!("{named}: {e}"))?;
            }
            self.check_phase_lists(&l.phases, &l.intermissions, from)
                .map_err(|e| format!("{named}: {e}"))?;
            let known = |b: &str| {
                let layered = c.layers.iter().flat_map(|o| o.phases.iter());
                c.phases.iter().chain(layered).any(|p| p.name == b)
            };
            if let Some(p) = l
                .phases
                .iter()
                .find(|p| !p.before.is_empty() && !known(&p.before))
            {
                return Err(format!(
                    "{named}: no phase {} for {} to come before",
                    p.before, p.name
                ));
            }
        }
        Ok(())
    }

    /// Whether phases and intermissions can be played (check_phases).
    fn check_phase_lists(
        &mut self,
        phases: &[Phase],
        intermissions: &[Phase],
        from: &str,
    ) -> Result<(), String> {
        let lists = [("phase", phases), ("intermission", intermissions)];
        for (kind, list) in lists {
            for (i, p) in list.iter().enumerate() {
                let named = match p.name.as_str() {
                    "" => format!("{kind} {}", i + 1),
                    n => format!("{kind} {n}"),
                };
                let intermission = kind == "intermission";
                if !p.starts.any() {
                    return Err(format!("{named} needs something to start it"));
                }
                if intermission && !p.ends.any() {
                    return Err(format!("{named} needs something to end it"));
                }
                for t in [&p.starts, &p.ends] {
                    if t.health_below.is_some_and(|h| !(h > 0.0 && h < 100.0)) {
                        return Err(format!("{named}: a health share is over 0 and under 100"));
                    }
                }
                if !intermission && (p.every != 0.0 || p.ends.any()) {
                    return Err(format!("{named}: only an intermission ends or comes again"));
                }
                if p.away && p.spot.is_empty() {
                    return Err(format!("{named} is away, so it needs a spot to be away at"));
                }
                let mut ids: Vec<String> = Vec::new();
                if let Some(t) = &p.tactics {
                    match t.r#type.as_str() {
                        "random" => {}
                        "rotation" | "priority" if !t.abilities.is_empty() => {}
                        "rotation" | "priority" => {
                            return Err(format!("{named}: give abilities in tactical order"));
                        }
                        _ => return Err(format!("{named}: choose random, priority or rotation tactics")),
                    }
                    ids.extend(t.abilities.iter().cloned());
                }
                ids.extend(p.used().cloned());
                for id in ids {
                    self.check_pick(
                        &mut AbilityPick {
                            id,
                            ..Default::default()
                        },
                        from,
                    )
                    .map_err(|e| format!("{named}: {e}"))?;
                }
            }
        }
        Ok(())
    }

    fn check_pick(&mut self, pick: &mut AbilityPick, from: &str) -> Result<(), String> {
        let id = &wanderdelve_source::names::qualify(from, &pick.id);
        if pick.id.is_empty() {
            return Err("an ability needs an id".into());
        }
        if pick.id.contains(':') && self.set().is_none() {
            return Ok(());
        }
        let Some((kit, name)) = id.split_once('/') else {
            if !pick.params.is_empty() {
                return Err(format!("{id} is not a kit ability"));
            }
            if self.named("abilities", id).is_none() {
                return Err(format!("no ability {id}"));
            }
            return Ok(());
        };
        let r = self.named("kits", kit).ok_or_else(|| format!("no kit {kit}"))?;
        let kit: Kit = serde_json::from_value(json!(r)).map_err(|e| e.to_string())?;
        let choice = kit
            .abilities
            .iter()
            .find(|a| a.id == name)
            .ok_or_else(|| format!("no kit ability {id}"))?;
        // What it casts with castAbility, itself or through a status it puts on from its kit,
        // has to be an ability there is: a bare name is its kit's own, or the World's.
        let mut casts = Vec::new();
        cast_names(&choice.ability, &mut casts);
        let mut named = Vec::new();
        status_names(&choice.ability, &mut named);
        for s in r.get("statuses").and_then(Value::as_array).into_iter().flatten() {
            if s["id"].as_str().is_some_and(|i| named.iter().any(|n| n == i)) {
                cast_names(s, &mut casts);
            }
        }
        for cast in casts {
            let there = match cast.split_once('/') {
                None => {
                    kit.abilities.iter().any(|a| a.id == cast) || self.named("abilities", &cast).is_some()
                }
                Some(_) if cast.contains(':') && self.set().is_none() => true,
                Some(_) => {
                    let q = wanderdelve_source::names::qualify(from, &cast);
                    let (k, n) = q.split_once('/').unwrap_or((q.as_str(), ""));
                    self.named("kits", k).is_some_and(|other| {
                        other["abilities"]
                            .as_array()
                            .is_some_and(|l| l.iter().any(|a| a["id"] == n))
                    })
                }
            };
            if !there {
                return Err(format!("{id} casts {cast}, an ability there isn't"));
            }
        }
        for (key, n) in &mut pick.params {
            let p = choice
                .params
                .get(key)
                .ok_or_else(|| format!("{id} has no parameter {key}"))?;
            *n = n.max(p.min).min(p.max);
        }
        pick.params.retain(|k, v| choice.params[k].default != *v);
        Ok(())
    }

    pub(crate) fn prepare_unit(
        &mut self,
        what: Definition,
        r: &mut Fields,
        before: Option<&Fields>,
    ) -> Result<(), String> {
        let Some(target) = r.get("$overrides").and_then(Value::as_str).map(str::to_string) else {
            let slug = self.slug().to_owned();
            return self.check_unit(what, r, before, &slug);
        };
        let (from, _) = target
            .split_once(':')
            .ok_or("an override needs a package-qualified id")?;
        if from == self.slug() {
            return Err("only another package's definition can be overridden".into());
        }
        let base = self.named(what.kind(), &target).ok_or_else(|| {
            format!("no {target} among the packages read. Give --packages to read dependencies")
        })?;
        let merge = |patch: &Fields| {
            let mut unit = base.clone();
            for (k, v) in patch {
                if k == "$overrides" || k == "id" {
                    continue;
                }
                set_field(&mut unit, k, v);
            }
            unit
        };
        let mut effective = merge(r);
        let previous = before.map(merge);
        self.check_unit(what, &mut effective, previous.as_ref(), from)?;
        // Keep only the patch, so future updates to the source package still apply.
        for k in ["abilities", "tactics", "onDeath", "layers"] {
            if r.contains_key(k) || previous.as_ref().is_some_and(|b| b.get(k) != effective.get(k)) {
                r.insert(k.into(), effective.get(k).cloned().unwrap_or(Value::Null));
            }
        }
        Ok(())
    }

    fn check_unit(
        &mut self,
        what: Definition,
        r: &mut Fields,
        before: Option<&Fields>,
        from: &str,
    ) -> Result<(), String> {
        if r.get("name")
            .and_then(Value::as_str)
            .is_none_or(|s| s.trim().is_empty())
        {
            return Err("give a name".into());
        }
        let npc = what == Definition::Npc;
        let schema = if npc {
            include_str!("../../../schema/npc.schema.json")
        } else {
            include_str!("../../../schema/creature.schema.json")
        };
        let allowed: Value = serde_json::from_str(schema).expect("unit schema");
        if let Some(key) = r.keys().find(|k| allowed["properties"][*k].is_null()) {
            return Err(format!("unknown {} field {key}", what.kind()));
        }
        let c: Creature = serde_json::from_value(json!(r)).map_err(|e| e.to_string())?;
        self.check_phases(&c, from)?;
        self.check_layers(&c, from)?;
        if let Some(f) = c.room.iter().find(|f| !ROOM_FEATURES.contains(&f.as_str())) {
            return Err(format!(
                "a boss can't ask its room for {f}: ask for cover, platform or openSky"
            ));
        }
        if r.contains_key("creatureType") && !CATEGORIES.contains(&c.creature_type.as_str()) {
            return Err("choose a creature category".into());
        }
        if !c.look.is_object() || c.look["body"].as_str().is_none_or(|s| s.trim().is_empty()) {
            return Err("look needs a body".into());
        }
        if r.contains_key("reaction")
            && c.reaction != "neutral"
            && c.reaction != if npc { "friendly" } else { "hostile" }
        {
            return Err(format!("invalid reaction for {}", what.kind()));
        }
        if r.contains_key("classification")
            && !["trivial", "normal", "elite", "boss"].contains(&c.classification.as_str())
        {
            return Err("invalid classification".into());
        }
        if let Some(levels) = r.get("levels")
            && (levels[0].as_u64().unwrap_or(0) == 0 || levels[1].as_u64() < levels[0].as_u64())
        {
            return Err("levels need a positive minimum and maximum in order".into());
        }
        for k in ["reach", "health", "damage", "speed"] {
            if r.get(k).is_some_and(|v| v.as_f64().is_none_or(|n| n <= 0.)) {
                return Err(format!("{k} must be positive"));
            }
        }
        if c.armor < 0.
            || c.aggro_radius < 0.
            || r.get("attack")
                .and_then(|v| v.get("speed"))
                .is_some_and(|v| v.as_f64().is_none_or(|n| n <= 0.))
        {
            return Err("invalid armor, aggro radius or attack speed".into());
        }
        if r.contains_key("variants") && !(1..=16).contains(&c.variants) {
            return Err("variants must be 1 through 16".into());
        }
        if let Some(loot) = c.loot
            && (loot.gold_share() < 0.
                || ![loot.junk, loot.gear]
                    .into_iter()
                    .all(|n| (0.0..=1.0).contains(&n))
                || loot
                    .items
                    .iter()
                    .any(|i| i.item.is_empty() || !(0.0..=1.0).contains(&i.chance)))
        {
            return Err("give nonnegative gold and loot chances from 0 to 1".into());
        }
        let mut picked = BTreeSet::new();
        let mut abilities = Vec::new();
        for mut p in c.abilities {
            if !picked.insert(p.id.clone()) {
                return Err(format!("{} is picked twice", p.id));
            }
            self.check_pick(&mut p, from)?;
            abilities.push(if p.params.is_empty() {
                json!(p.id)
            } else {
                json!({"id":p.id,"params":p.params})
            });
        }
        if abilities.is_empty() {
            r.remove("abilities");
        } else {
            r.insert("abilities".into(), json!(abilities));
        }
        let removed = |id: &str| {
            !picked.contains(id)
                && before
                    .and_then(|b| b.get("abilities"))
                    .and_then(Value::as_array)
                    .is_some_and(|a| a.iter().any(|p| pick_id(p) == id))
        };
        if removed(&c.on_death) {
            r.remove("onDeath");
        } else if !c.on_death.is_empty() && !picked.contains(&c.on_death) {
            self.check_pick(
                &mut AbilityPick {
                    id: c.on_death,
                    ..Default::default()
                },
                from,
            )?;
        }
        let r_on_death = r
            .get("onDeath")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if let Some(t) = r.get_mut("tactics") {
            match c.tactics.r#type.as_str() {
                "random" => {}
                "rotation" | "priority" => {
                    let mut order = c.tactics.abilities;
                    if order.is_empty() {
                        return Err("give abilities in tactical order".into());
                    }
                    order.retain(|a| !removed(a) && r_on_death.as_str() != a);
                    if let Some(id) = order.iter().find(|a| !picked.contains(*a)) {
                        return Err(format!("tactics use unpicked {id}"));
                    }
                    if order.is_empty() {
                        r.remove("tactics");
                    } else {
                        t["abilities"] = json!(order);
                    }
                }
                _ => return Err("choose random, priority or rotation tactics".into()),
            }
        }
        if !c.stealthed.is_empty() && (self.set().is_some() || !c.stealthed.contains(':')) {
            let status = wanderdelve_source::names::qualify(from, &c.stealthed);
            let found = match status.split_once('/') {
                Some((kit, id)) => self
                    .named("kits", kit)
                    .and_then(|k| k.get("statuses").cloned())
                    .is_some_and(|v| {
                        v.as_array().is_some_and(|a| {
                            a.iter().any(|s| {
                                s["id"] == id || s["id"] == wanderdelve_source::names::own_id(&status)
                            })
                        })
                    }),
                None => self.named("statuses", &status).is_some(),
            };
            if !found {
                return Err(format!("no stealth status {}", c.stealthed));
            }
        }
        Ok(())
    }
}

/// The abilities a JSON ability or status casts with castAbility, anywhere inside it.
fn cast_names(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            if m.get("type").and_then(Value::as_str) == Some("castAbility")
                && let Some(a) = m.get("ability").and_then(Value::as_str)
            {
                out.push(a.to_string());
            }
            m.values().for_each(|v| cast_names(v, out));
        }
        Value::Array(l) => l.iter().for_each(|v| cast_names(v, out)),
        _ => {}
    }
}

/// The statuses a JSON ability names anywhere inside it.
fn status_names(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            if let Some(s) = m.get("status").and_then(Value::as_str) {
                out.push(s.to_string());
            }
            m.values().for_each(|v| status_names(v, out));
        }
        Value::Array(l) => l.iter().for_each(|v| status_names(v, out)),
        _ => {}
    }
}

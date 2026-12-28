//! An instanced Land's switches, as the editors list, add, change and take them away, and what's
//! wrong with them: a condition that names a unit, group, object or switch the Land hasn't got,
//! and units and objects that go by a switch or a fight it hasn't got.

use std::collections::BTreeSet;

use serde_json::Value;
use wanderdelve_source::placements::Present;
use wanderdelve_world::switches::{Condition, SWITCHES, Switch};

use crate::Editing;
use crate::ids::from_name;
use crate::ready::Found;

/// What to set of a switch: each given part.
#[derive(Debug, Default, Clone)]
pub struct SwitchChange {
    pub name: Option<String>,
    pub when: Option<Condition>,
    /// The placed unit whose fight it belongs to; empty for one lasting the run.
    pub fight: Option<String>,
}

impl Editing {
    /// Whether the open Land is instanced, the only kind whose copies keep switches.
    fn instanced(&self) -> bool {
        self.dungeon().is_none()
            && self
                .package
                .lands
                .get(&self.land)
                .is_some_and(|l| wanderdelve_world::source::is_instanced(&l.settings))
    }

    fn switches_here(&self) -> Result<(), String> {
        match self.instanced() {
            true => Ok(()),
            false => Err("only an instanced Land has switches".into()),
        }
    }

    /// The Land's switches, in id order.
    pub fn switches(&self) -> Vec<Switch> {
        self.rows(SWITCHES)
    }

    fn switch(&self, id: &str) -> Result<Switch, String> {
        self.row(SWITCHES, id)
            .ok_or_else(|| format!("there's no switch {id}"))
    }

    /// Adds a switch turned on by `when`, with what `change` gives, its id from its name. Gives it
    /// as added.
    pub fn add_switch(&mut self, when: Condition, change: &SwitchChange) -> Result<Switch, String> {
        self.switches_here()?;
        let s = Switch {
            id: String::new(),
            name: String::new(),
            when,
            fight: String::new(),
        };
        self.set_switch(s, change)
    }

    /// Sets what `change` gives of switch `id`. Gives it as changed.
    pub fn change_switch(&mut self, id: &str, change: &SwitchChange) -> Result<Switch, String> {
        let s = self.switch(id)?;
        self.set_switch(s, change)
    }

    fn set_switch(&mut self, mut s: Switch, change: &SwitchChange) -> Result<Switch, String> {
        if let Some(name) = &change.name {
            s.name = name.trim().to_string();
        }
        if let Some(when) = &change.when {
            s.when = when.clone();
        }
        if let Some(fight) = &change.fight {
            s.fight = fight.trim().to_string();
        }
        if let Some(why) = s.when.problem() {
            return Err(format!("its condition {why}"));
        }
        if !s.fight.is_empty() && self.unit(&s.fight).is_none() {
            return Err(format!("there's no unit {} for its fight", s.fight));
        }
        if s.id.is_empty() {
            let taken = self.taken(SWITCHES);
            let taken: BTreeSet<&str> = taken.iter().map(String::as_str).collect();
            s.id = from_name(&s.name, "switch", &taken);
        }
        self.put_rows(SWITCHES, std::slice::from_ref(&s), &[])?;
        Ok(self.row(SWITCHES, &s.id).unwrap_or(s))
    }

    /// Takes switch `id` away.
    pub fn remove_switch(&mut self, id: &str) -> Result<(), String> {
        let s = self.switch(id)?;
        self.put_rows(SWITCHES, &[], std::slice::from_ref(&s))
    }

    /// What's wrong with the Land's switches and what goes by them: a switch on a Land that isn't
    /// instanced, a condition naming what isn't there, and units and objects going by a switch or
    /// fight there isn't.
    pub fn switches_not_ready(&self) -> Vec<Found> {
        let switches = self.switches();
        let units = self.units();
        let unit_ids: BTreeSet<&str> = units.iter().map(|u| u.id.as_str()).collect();
        let groups: BTreeSet<&str> = units
            .iter()
            .filter_map(|u| u.settings.get("group").and_then(Value::as_str))
            .collect();
        let objects: Vec<(String, [f64; 2], Option<Present>)> = self.terrain.read_placed(|ps| {
            ps.all()
                .filter_map(|p| {
                    let present = p.settings.as_ref().and_then(Present::of).and_then(Result::ok);
                    Some((p.id.clone()?, [p.x(), p.z()], present))
                })
                .collect()
        });
        let object_ids: BTreeSet<&str> = objects.iter().map(|o| o.0.as_str()).collect();
        let switch_ids: BTreeSet<&str> = switches.iter().map(|s| s.id.as_str()).collect();
        let mut out = Vec::new();
        let found = |kind: &'static str, id: &str, name: &str, say: String, at: Option<[f64; 2]>| Found {
            kind,
            id: id.to_string(),
            name: name.to_string(),
            why: "switch".into(),
            say,
            at,
            ..Found::default()
        };
        if !switches.is_empty() && !self.instanced() {
            out.push(found(
                "switch",
                &switches[0].id,
                switches[0].shown(),
                "this Land isn't instanced, so its switches never turn on".into(),
                None,
            ));
        }
        for s in &switches {
            let mut wrong = Vec::new();
            if let Some(p) = s.when.problem() {
                wrong.push(format!("its condition {p}"));
            }
            let named = s.when.named();
            wrong.extend(
                named
                    .units
                    .iter()
                    .filter(|u| !unit_ids.contains(*u))
                    .map(|u| format!("there's no unit {u}")),
            );
            wrong.extend(
                named
                    .groups
                    .iter()
                    .filter(|g| !groups.contains(*g))
                    .map(|g| format!("no unit is in group {g}")),
            );
            wrong.extend(
                named
                    .objects
                    .iter()
                    .filter(|o| !object_ids.contains(*o))
                    .map(|o| format!("there's no object {o}")),
            );
            wrong.extend(
                named
                    .switches
                    .iter()
                    .filter(|w| !switch_ids.contains(*w))
                    .map(|w| format!("there's no switch {w}")),
            );
            if !s.fight.is_empty() && !unit_ids.contains(s.fight.as_str()) {
                wrong.push(format!("there's no unit {} for its fight", s.fight));
            }
            out.extend(
                wrong
                    .into_iter()
                    .map(|w| found("switch", &s.id, s.shown(), w, None)),
            );
        }
        for u in &units {
            let appears = u
                .settings
                .get("appears")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if !appears.is_empty() && !switch_ids.contains(appears) {
                let say = format!("it appears by switch {appears}, which there isn't");
                out.push(found("unit", &u.id, u.kind(), say, Some([u.at.0, u.at.2])));
            }
        }
        for (id, at, present) in &objects {
            let Some(p) = present else { continue };
            for s in p.switches().filter(|s| !switch_ids.contains(s)) {
                let say = format!("it's present by switch {s}, which there isn't");
                out.push(found("object", id, id, say, Some(*at)));
            }
            if !p.during.is_empty() && !unit_ids.contains(p.during.as_str()) {
                let say = format!(
                    "it's present during the fight of unit {}, which there isn't",
                    p.during
                );
                out.push(found("object", id, id, say, Some(*at)));
            }
        }
        out
    }
}

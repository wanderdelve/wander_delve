//! An instanced Land's switches: each on or off, kept in each of its copies and off in a new one.
//! A switch turns on when its condition holds, built with and, or, xor and not over deaths, a group
//! all dead, an object used, an area entered, a boss's phase starting and other switches, and stays
//! on: for the run, or with `fight` for its boss's fight, off again when that fight resets. Each is
//! a record of the Land's own, kept as `switches`.
//!
//! What switches do is said where they do it: an object is present only while one is on or off,
//! and a unit appears when one turns on.

use serde::{Deserialize, Serialize};

pub use wanderdelve_source::placements::{fight_flag, switch_flag};

/// The records a Land's switches are.
pub const SWITCHES: &str = "switches";

/// A switch, as its record says.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Switch {
    #[serde(default)]
    pub id: String,
    /// What the editors call it, or "" for its id.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// What turns it on.
    pub when: Condition,
    /// The placed unit whose fight it belongs to, or "" for one lasting the run. It goes off when
    /// that fight resets: everyone fighting it dies or it leashes home.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fight: String,
}

/// What turns a switch on: one fact, or a sum of others.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Condition {
    /// The placed unit by this id has died.
    Died(String),
    /// Every placed unit of this group, by the units' `group` setting, has died.
    GroupDead(String),
    /// A character has used the placed object by this id.
    Used(String),
    /// A character has stood inside this area, its corners [x, z] in the Land's feet.
    Entered(Vec<[f64; 2]>),
    /// The placed unit has started its creature's phase or intermission by this name.
    Phase {
        unit: String,
        phase: String,
    },
    /// Another switch is on.
    Switch(String),
    And(Vec<Condition>),
    Or(Vec<Condition>),
    /// An odd number of them hold.
    Xor(Vec<Condition>),
    Not(Box<Condition>),
}

/// What's happened in a copy, that conditions ask about.
pub trait Facts {
    fn died(&self, unit: &str) -> bool;
    fn group_dead(&self, group: &str) -> bool;
    fn used(&self, object: &str) -> bool;
    fn entered(&self, area: &[[f64; 2]]) -> bool;
    fn phase(&self, unit: &str, phase: &str) -> bool;
    fn on(&self, switch: &str) -> bool;
}

/// The things a condition names, each by its kind.
#[derive(Debug, Default, PartialEq)]
pub struct Named<'a> {
    pub units: Vec<&'a str>,
    pub groups: Vec<&'a str>,
    pub objects: Vec<&'a str>,
    pub areas: Vec<&'a [[f64; 2]]>,
    pub switches: Vec<&'a str>,
}

impl Condition {
    /// Whether it holds, given `facts`.
    pub fn holds(&self, facts: &dyn Facts) -> bool {
        match self {
            Condition::Died(u) => facts.died(u),
            Condition::GroupDead(g) => facts.group_dead(g),
            Condition::Used(o) => facts.used(o),
            Condition::Entered(area) => facts.entered(area),
            Condition::Phase { unit, phase } => facts.phase(unit, phase),
            Condition::Switch(s) => facts.on(s),
            Condition::And(all) => all.iter().all(|c| c.holds(facts)),
            Condition::Or(any) => any.iter().any(|c| c.holds(facts)),
            Condition::Xor(some) => some.iter().filter(|c| c.holds(facts)).count() % 2 == 1,
            Condition::Not(c) => !c.holds(facts),
        }
    }

    /// What it names.
    pub fn named(&self) -> Named<'_> {
        let mut out = Named::default();
        self.name_into(&mut out);
        out
    }

    fn name_into<'a>(&'a self, out: &mut Named<'a>) {
        match self {
            Condition::Died(u) | Condition::Phase { unit: u, .. } => out.units.push(u),
            Condition::GroupDead(g) => out.groups.push(g),
            Condition::Used(o) => out.objects.push(o),
            Condition::Entered(area) => out.areas.push(area),
            Condition::Switch(s) => out.switches.push(s),
            Condition::And(all) | Condition::Or(all) | Condition::Xor(all) => {
                all.iter().for_each(|c| c.name_into(out));
            }
            Condition::Not(c) => c.name_into(out),
        }
    }

    /// What's wrong with it on its own, if anything: an empty sum or name, or an area of fewer
    /// than three corners.
    pub fn problem(&self) -> Option<String> {
        match self {
            Condition::Died(s) | Condition::GroupDead(s) | Condition::Used(s) | Condition::Switch(s)
                if s.is_empty() =>
            {
                Some("names nothing".into())
            }
            Condition::Phase { unit, phase } if unit.is_empty() || phase.is_empty() => {
                Some("a phase needs its unit and its name".into())
            }
            Condition::Entered(area) if area.len() < 3 => Some("an area needs three corners or more".into()),
            Condition::And(all) | Condition::Or(all) | Condition::Xor(all) if all.is_empty() => {
                Some("joins nothing".into())
            }
            Condition::And(all) | Condition::Or(all) | Condition::Xor(all) => {
                all.iter().find_map(Condition::problem)
            }
            Condition::Not(c) => c.problem(),
            _ => None,
        }
    }
}

impl Switch {
    /// What the editors call it.
    pub fn shown(&self) -> &str {
        if self.name.is_empty() {
            &self.id
        } else {
            &self.name
        }
    }
}

/// Reads a Land's switch records, leaving out, with a warning, any that don't read.
pub fn read_switches(land: &str, records: Vec<(String, serde_json::Value)>) -> Vec<Switch> {
    records
        .into_iter()
        .filter_map(|(id, r)| {
            let mut s: Switch = match serde_json::from_value(r) {
                Ok(s) => s,
                Err(e) => {
                    tracing::warn!("worlds: skipping switch {id} of {land}: {e}");
                    return None;
                }
            };
            s.id = id;
            Some(s)
        })
        .collect()
}

/// Why switch record `r` doesn't read, or its condition is wrong on its own, if it is.
pub fn switch_problem(r: &serde_json::Map<String, serde_json::Value>) -> Option<String> {
    match serde_json::from_value::<Switch>(r.clone().into()) {
        Err(e) => Some(e.to_string()),
        Ok(s) => s.when.problem().map(|p| format!("its condition {p}")),
    }
}

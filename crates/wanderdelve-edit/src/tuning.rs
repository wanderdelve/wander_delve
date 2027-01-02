//! A rough guess at whether a dungeon's groups are tuned for each of its sizes, from how many units
//! each has and what they are, with no sim: each unit weighs as many elites as its classification
//! and role make it, and each group is held to a target its difficulty and the size set. The
//! numbers are placeholders, to be corrected by sims and play. Boss groups are left to sims.

use serde::Serialize;
use serde_json::Value;

use crate::Editing;
use crate::groups::{Difficulty, Group};
use crate::ready::Found;
use crate::units::Unit;

/// What a unit weighs, in elites, by its classification; a solo pull weighs `SOLO_PULL`.
const WEIGHTS: [(&str, f64); 3] = [("trivial", 0.25), ("normal", 0.5), ("elite", 1.0)];
const SOLO_PULL: f64 = 2.5;
/// What a healer weighs on top, for the way it draws a fight out.
const HEALER: f64 = 0.5;
/// A normal group's target for one player, in elites: an elite or two with one or two normals.
const FOR_ONE: f64 = 2.5;
/// How much the target grows with each player past one; little, as each unit's built for the size.
const EACH_MORE: f64 = 0.25;
/// Below and above these shares of its target a group is likely under or over-tuned.
const UNDER: f64 = 0.7;
const OVER: f64 = 1.4;

/// How much harder than a normal group each difficulty is.
fn times(d: Difficulty) -> f64 {
    match d {
        Difficulty::Easy => 0.6,
        Difficulty::Normal => 1.0,
        Difficulty::Hard => 1.4,
        Difficulty::Deadly => 2.0,
    }
}

/// A group's target in size `size`, in elites.
pub fn target(d: Difficulty, size: i64) -> f64 {
    FOR_ONE * (1.0 + EACH_MORE * (size - 1).max(0) as f64) * times(d)
}

/// One group in one size: what its units weigh against its target, and what that likely means.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tuning {
    pub group: String,
    pub name: String,
    pub size: i64,
    pub difficulty: Difficulty,
    pub units: usize,
    pub weight: f64,
    pub target: f64,
    /// under, fine or over.
    pub verdict: &'static str,
}

impl Tuning {
    /// It, as check ready notes it, when it's off its target.
    fn found(&self, g: &Group) -> Option<Found> {
        let (why, fix) = match self.verdict {
            "under" => ("under-tuned", "add units to it in that size, or make some elite"),
            "over" => (
                "over-tuned",
                "take units out of it in that size, or lower its difficulty",
            ),
            _ => return None,
        };
        Some(Found {
            kind: "group",
            id: g.id.clone(),
            name: g.name.clone(),
            why: why.into(),
            say: format!(
                "in size {} it has {}, weighing about {:.1} elites against a {} target of {:.1}",
                self.size,
                plural(self.units),
                self.weight,
                self.difficulty.name(),
                self.target
            ),
            fixes: vec![fix.into()],
            at: Some([g.at[0], g.at[2]]),
            spots: g.points(),
            ..Found::default()
        })
    }
}

fn plural(n: usize) -> String {
    match n {
        1 => "1 unit".into(),
        n => format!("{n} units"),
    }
}

impl Editing {
    /// What unit `u` weighs, in elites. An NPC weighs nothing.
    fn weight_of(&mut self, u: &Unit) -> f64 {
        if u.is_npc() {
            return 0.0;
        }
        let Some(kind) = self.unit_kind(false, &u.creature) else {
            return 0.0;
        };
        let class = u.classification(&kind).to_string();
        let mut weight = match u.solo_pull() {
            true => SOLO_PULL,
            false => WEIGHTS.iter().find(|(c, _)| *c == class).map_or(1.0, |w| w.1),
        };
        let creature = self.among().named("creatures", &u.creature).cloned();
        let tags = creature
            .as_ref()
            .and_then(|c| c.get("tags"))
            .and_then(Value::as_array);
        if tags.is_some_and(|t| t.iter().any(|t| t == "healer")) {
            weight += HEALER;
        }
        weight
    }

    /// The open flow's groups, bosses aside, in each of the dungeon's sizes or in `size` alone:
    /// what their units there weigh against their targets. A group with no units in a size has
    /// no row for it, as check ready finds that already.
    pub fn group_tuning(&mut self, size: Option<i64>) -> Result<Vec<Tuning>, String> {
        let groups = self.groups()?;
        let sizes = self.sizes();
        if let Some(n) = size
            && !sizes.contains(&n)
        {
            return Err(format!("the dungeon doesn't come in size {n}"));
        }
        let units = self.units();
        let mut out = Vec::new();
        for g in &groups {
            let inside: Vec<&Unit> = units
                .iter()
                .filter(|u| u.settings.get("group").and_then(Value::as_str) == Some(g.id.as_str()))
                .collect();
            let boss = inside.iter().any(|u| {
                let kind = self.unit_kind(u.is_npc(), u.kind());
                kind.is_some_and(|k| u.classification(&k) == "boss")
            });
            if boss {
                continue;
            }
            for &n in sizes.iter().filter(|&&n| size.is_none_or(|s| s == n)) {
                let here: Vec<&Unit> = inside.iter().copied().filter(|u| self.size_of(u) == n).collect();
                if here.is_empty() {
                    continue;
                }
                let weight: f64 = here.iter().map(|u| self.weight_of(u)).sum();
                let target = target(g.difficulty, n);
                let verdict = match weight / target {
                    r if r < UNDER => "under",
                    r if r > OVER => "over",
                    _ => "fine",
                };
                out.push(Tuning {
                    group: g.id.clone(),
                    name: g.name.clone(),
                    size: n,
                    difficulty: g.difficulty,
                    units: here.len(),
                    weight,
                    target,
                    verdict,
                });
            }
        }
        Ok(out)
    }

    /// The open flow's groups likely under or over-tuned for a size of an instanced Land. Listed,
    /// but they don't keep it from being ready.
    pub(crate) fn tuning_noted(&mut self) -> Vec<Found> {
        if !self.in_copies() {
            return Vec::new();
        }
        let (Ok(rows), Ok(groups)) = (self.group_tuning(None), self.groups()) else {
            return Vec::new();
        };
        let group = |id: &str| groups.iter().find(|g| g.id == id);
        rows.iter().filter_map(|r| r.found(group(&r.group)?)).collect()
    }
}

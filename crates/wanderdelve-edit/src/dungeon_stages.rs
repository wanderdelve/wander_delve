//! A dungeon's design stages summed up, one row each: whether it's started, how much it holds, and
//! how many of its things aren't ready, so where the stages disagree shows at a glance.

use std::collections::BTreeSet;

use serde::Serialize;

use crate::Editing;
use crate::ready::{Found, STAGES};

/// One stage of a dungeon, summed up.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StageRow {
    /// One of STAGES.
    pub stage: &'static str,
    /// Whether it holds anything yet.
    pub started: bool,
    /// How many things it holds, and what they are.
    pub count: usize,
    pub things: &'static str,
    /// How many of its things aren't ready.
    pub not_ready: usize,
    /// How many are listed only to look at, not keeping it from being ready.
    pub noted: usize,
}

impl StageRow {
    /// The row as a line: "masses: 64 masses, all ready".
    pub fn line(&self) -> String {
        if !self.started {
            return format!("{}: not started", self.stage);
        }
        let things = match (self.count, self.things) {
            (1, "masses") => "mass",
            (1, "groups and patrols") => "group or patrol",
            (1, "portal ends and Linkstones") => "portal end or Linkstone",
            (1, plural) => plural.strip_suffix('s').unwrap_or(plural),
            (_, plural) => plural,
        };
        let mut line = format!("{}: {} {things}", self.stage, self.count);
        match self.not_ready {
            0 => line.push_str(", all ready"),
            n => line.push_str(&format!(", {n} not ready")),
        }
        if self.noted > 0 {
            line.push_str(&format!(", {} noted", self.noted));
        }
        line
    }
}

impl Editing {
    /// The open dungeon's stages, in order, summed up from what it holds and `found` and `noted`,
    /// its not-ready and noted items.
    pub fn dungeon_stages(&self, found: &[Found], noted: &[Found]) -> Result<Vec<StageRow>, String> {
        if self.dungeon().is_none() && self.flow().is_none() {
            return Err("design stages are a flow's: pick one with --flow".into());
        }
        let flow = self.flow().unwrap_or_default();
        let groups: BTreeSet<String> = self.groups()?.into_iter().map(|g| g.id).collect();
        let units = self.units();
        let units = match self.flow() {
            // A flow's units are those in its groups.
            Some(_) => units
                .iter()
                .filter(|u| {
                    let group = u.settings.get("group").and_then(serde_json::Value::as_str);
                    group.is_some_and(|g| groups.contains(g))
                })
                .count(),
            None => units.len(),
        };
        let graph = self.graph()?;
        let structures: BTreeSet<String> = self
            .dungeon_plans()
            .0
            .floors
            .into_iter()
            .map(|f| f.structure)
            .collect();
        let ways = [crate::portals::KIND, crate::linkstones::KIND]
            .iter()
            .map(|kind| self.land_rows(kind).count())
            .sum();
        let counts = |stage: &str| -> (usize, &'static str) {
            match stage {
                "graph" => (graph.spaces.len(), "spaces"),
                "masses" => (self.masses().map_or(0, |m| m.len()), "masses"),
                "floor-plans" => (structures.len(), "structures"),
                "groups" => (groups.len(), "groups and patrols"),
                "units" => (units, "units"),
                _ => (ways, "portal ends and Linkstones"),
            }
        };
        let of = |list: &[Found], stage: &str| {
            let ours = |f: &&Found| f.stage == stage && f.flow == flow;
            list.iter().filter(ours).count()
        };
        Ok(STAGES
            .iter()
            .map(|&stage| {
                let (count, things) = counts(stage);
                StageRow {
                    stage,
                    started: count > 0 || of(found, stage) > 0,
                    count,
                    things,
                    not_ready: of(found, stage),
                    noted: of(noted, stage),
                }
            })
            .collect())
    }
}

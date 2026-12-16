//! The classes editor's simulator, as the old editor's Simulate tab had it: a class as the
//! package has it saved, at a level and build, in typical gear, fought many times against a
//! same-level normal mob on the game's own combat, its medians set against the design's base line
//! (docs/balance.md) as the balance tool's solo fight judges them.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use wanderdelve_rules::combat::base_line;
use wanderdelve_sim::sim::{Setup, Summary, many, summarize};
use wanderdelve_world::World;
use wanderdelve_world::source::Source;

/// What to simulate.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SimAsk {
    /// The class, by the id the package gives it, or another package's as `<package>:<id>`.
    pub class: String,
    pub level: i64,
    pub specialization: String,
    /// Talents picked, by tier level.
    pub talents: BTreeMap<String, String>,
    /// The creature fought, by id; left out, the World's first plain normal melee mob for the
    /// level, as the balance tool picks it.
    pub creature: String,
    /// The typical gear's quality: "uncommon", the base line's own, when left out.
    pub quality: String,
    pub runs: usize,
    pub seed: u64,
}

/// How the fights went, and the base line's band for each judged median.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SimReport {
    pub creature: String,
    pub summary: Summary,
    pub time_to_kill: Band,
    pub health_lost: Band,
    /// Only uncommon gear, the base line's own, is judged.
    pub judged: bool,
    /// What fell outside its band, as sentences.
    pub missed: Vec<String>,
}

/// A median and the band the base line puts it in.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Band {
    pub median: f64,
    pub low: f64,
    pub high: f64,
}

/// The World saved in `folder`, read among the packages in `packages`.
fn world(folder: &Path, packages: &[PathBuf]) -> Result<World, String> {
    World::read(source(folder, packages)?).map_err(|e| e.to_string())
}

/// What that World's read from.
pub(crate) fn source(folder: &Path, packages: &[PathBuf]) -> Result<Source, String> {
    let set = wanderdelve_source::PackageSet::among(folder, packages).map_err(|e| e.to_string())?;
    let f = wanderdelve_source::files::Folder::open(folder).map_err(|e| e.to_string())?;
    let slug = wanderdelve_source::Manifest::read(&f)
        .map_err(|e| e.to_string())?
        .slug;
    Source::package(Arc::new(set), &slug).map_err(|e| e.to_string())
}

/// Simulates `ask` in the World saved in `folder`.
pub fn simulate(folder: &Path, packages: &[PathBuf], ask: &SimAsk) -> Result<SimReport, String> {
    let w = world(folder, packages)?;
    let level = ask.level.max(1);
    let class = if w.classes.iter().any(|c| c.id == ask.class) {
        ask.class.clone()
    } else {
        let has: Vec<&str> = w.classes.iter().map(|c| c.id.as_str()).collect();
        return Err(format!(
            "the World has no class {}: it has {}",
            ask.class,
            has.join(", ")
        ));
    };
    let creature = if ask.creature.is_empty() {
        wanderdelve_sim::tools::balance::creature_for(&w, level)
    } else {
        ask.creature.clone()
    };
    if creature.is_empty() {
        return Err(format!(
            "the World has no normal melee mob at level {level} to fight"
        ));
    }
    let quality = if ask.quality.is_empty() {
        "uncommon".to_string()
    } else {
        ask.quality.clone()
    };
    let mut s = Setup::new(Arc::new(w));
    s.class = class;
    s.level = level;
    s.specialization = ask.specialization.clone();
    s.talents = ask.talents.clone();
    s.creature = creature.clone();
    s.typical.quality = quality.clone();
    let runs = many(&s, ask.runs.clamp(1, 1000), ask.seed.max(1))?;
    let summary = summarize(&runs);
    let target = base_line(level);
    let per = target.health_per_kill();
    let time_to_kill = Band {
        median: summary.time_to_kill.median,
        low: 0.7 * target.kill_time,
        high: 1.4 * target.kill_time,
    };
    let health_lost = Band {
        median: summary.health_lost.median,
        low: 0.4 * per,
        high: 1.6 * per,
    };
    let judged = quality == "uncommon";
    let mut missed = Vec::new();
    if judged {
        for (what, b) in [("time to kill", time_to_kill), ("health lost", health_lost)] {
            if b.median < b.low || b.median > b.high {
                missed.push(format!(
                    "Its {what}, {:.3}, is outside {:.3} to {:.3}.",
                    b.median, b.low, b.high
                ));
            }
        }
    }
    Ok(SimReport {
        creature,
        summary,
        time_to_kill,
        health_lost,
        judged,
        missed,
    })
}

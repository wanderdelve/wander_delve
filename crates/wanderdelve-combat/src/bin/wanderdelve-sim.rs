//! wanderdelve-sim simulates a class's damage on a target that never dies, on the native combat engine,
//! for each of a config's strategies, over runs of the lengths it asks for. It reads the Go
//! server's cmd/sim config, and its runs roll the same dice as cmd/sim's, so the two can be held
//! to each other. Usage:
//!
//!     wanderdelve-sim [--runs 20x20s,5x5m] [--level N] [--spec ID] [--target-level N] [--distance FT]
//!         [--pack N] [--rotations FILE [--rotation NAME] [--focus NAME]] [--json] config.json
//!
//! Creature files come later; it fights a normal mob.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use clap::Parser;
use serde::{Deserialize, Serialize};
use wanderdelve_combat::sim::{
    SimResult, SimSetup, SimStrategy, read_class, rotation_strategies, run_seed, sim_normal_health, simulate,
};
use wanderdelve_combat::typical::Typical;
use wanderdelve_rules::combat::{Build, Class};
use wanderdelve_rules::items::Item;
use wanderdelve_rules::rotation;

#[derive(Parser)]
#[command(about = "Simulates a class's damage on the native combat engine, as cmd/sim does")]
struct Args {
    /// Runs as COUNTxLENGTH, comma-separated, as 20x20s,5x5m (over the config's).
    #[arg(long)]
    runs: Option<String>,
    /// The character's level (over the config's).
    #[arg(long, default_value_t = 0)]
    level: i64,
    /// The specialization (over the config's).
    #[arg(long, default_value = "")]
    spec: String,
    /// The target's level (over the config's).
    #[arg(long, default_value_t = 0)]
    target_level: i64,
    /// How many mobs the target's pack has, 1 when 0.
    #[arg(long, default_value_t = 0)]
    pack: i64,
    /// How far away the target starts, in feet (over the config's).
    #[arg(long, default_value_t = 0.0)]
    distance: f64,
    /// The class's rotations file (over the config's).
    #[arg(long, default_value = "")]
    rotations: String,
    /// Only this rotation of the rotations file (over the config's).
    #[arg(long, default_value = "")]
    rotation: String,
    /// The rotations file's gear focus for the typical gear (over the config's).
    #[arg(long, default_value = "")]
    focus: String,
    /// Prints the results as JSON.
    #[arg(long)]
    json: bool,
    /// The config file.
    config: PathBuf,
}

#[derive(Debug, Clone, Copy, Deserialize)]
struct Runs {
    seconds: f64,
    count: u64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Config {
    class: String,
    class_data: Option<Box<serde_json::value::RawValue>>,
    level: i64,
    specialization: String,
    talents: BTreeMap<String, String>,
    target_level: i64,
    distance: f64,
    runs: Vec<Runs>,
    strategies: Vec<SimStrategy>,
    gear: Option<Vec<Item>>,
    typical: Typical,
    fights_back: bool,
    rotations: String,
    rotation: String,
    focus: String,
}

/// A strategy's runs of one length, as cmd/sim's --json gives them.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    strategy: String,
    seconds: f64,
    runs: u64,
    #[serde(rename = "meanDPS")]
    mean: f64,
    #[serde(rename = "minDPS")]
    min: f64,
    #[serde(rename = "maxDPS")]
    max: f64,
    #[serde(rename = "secondsToKillNormal")]
    kill_normal: f64,
    damage_shares: BTreeMap<String, f64>,
    uses_per_minute: BTreeMap<String, f64>,
    idle_share: BTreeMap<String, f64>,
    uptime_share: BTreeMap<String, f64>,
    gained_per_minute: BTreeMap<String, f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Output {
    class: String,
    level: i64,
    specialization: String,
    target_level: i64,
    normal_health: f64,
    results: Vec<Summary>,
}

fn parse_runs(arg: &str) -> Result<Vec<Runs>, String> {
    arg.split(',')
        .map(|part| {
            let part = part.trim();
            let bad =
                || format!("--runs: {part:?} isn't COUNTxLENGTH, a length in s or m, as 20x20s or 5x10m");
            let (count, span) = part.split_once('x').ok_or_else(bad)?;
            let count: u64 = count.parse().map_err(|_| bad())?;
            let unit = match span.chars().last() {
                Some('s') => 1.0,
                Some('m') => 60.0,
                _ => return Err(bad()),
            };
            let secs: f64 = span[..span.len() - 1].parse().map_err(|_| bad())?;
            if count < 1 || secs <= 0.0 {
                return Err(bad());
            }
            Ok(Runs {
                seconds: secs * unit,
                count,
            })
        })
        .collect()
}

/// A path the config names, relative to the config.
fn beside(config: &Path, path: &str) -> PathBuf {
    let p = Path::new(path);
    if p.is_absolute() {
        return p.to_path_buf();
    }
    config.parent().unwrap_or(Path::new(".")).join(p)
}

/// Runs a strategy's runs of one length at once, each on a thread of its own.
fn summarize(setup: &SimSetup, s: &SimStrategy, r: Runs, target_level: i64) -> Result<Summary, String> {
    let results: Vec<SimResult> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..r.count)
            .map(|i| scope.spawn(move || simulate(setup, s, r.seconds, run_seed(i, r.seconds))))
            .collect();
        handles.into_iter().map(|h| h.join().expect("a run")).collect()
    });
    if let Some(e) = results.iter().find(|res| !res.rotation_err.is_empty()) {
        return Err(format!("strategy {:?}: {}", s.name, e.rotation_err));
    }
    let n = r.count as f64;
    let minutes = r.seconds / 60.0;
    let mut sum = Summary {
        strategy: s.name.clone(),
        seconds: r.seconds,
        runs: r.count,
        mean: 0.0,
        min: f64::INFINITY,
        max: 0.0,
        kill_normal: 0.0,
        damage_shares: BTreeMap::new(),
        uses_per_minute: BTreeMap::new(),
        idle_share: BTreeMap::new(),
        uptime_share: BTreeMap::new(),
        gained_per_minute: BTreeMap::new(),
    };
    let mut total = 0.0;
    for res in &results {
        let dps = res.dps();
        sum.mean += dps / n;
        sum.min = sum.min.min(dps);
        sum.max = sum.max.max(dps);
        total += res.damage;
        for (k, v) in &res.by_ability {
            *sum.damage_shares.entry(k.clone()).or_default() += v;
        }
        for (k, v) in &res.uses {
            *sum.uses_per_minute.entry(k.clone()).or_default() += *v as f64 / minutes / n;
        }
        for (k, v) in &res.idle {
            *sum.idle_share.entry(k.clone()).or_default() += v / r.seconds / n;
        }
        for (k, v) in &res.uptime {
            *sum.uptime_share.entry(k.clone()).or_default() += v / r.seconds / n;
        }
        for (k, v) in &res.gained {
            *sum.gained_per_minute.entry(k.clone()).or_default() += *v as f64 / minutes / n;
        }
    }
    for v in sum.damage_shares.values_mut() {
        *v /= total.max(1.0);
    }
    if sum.mean > 0.0 {
        sum.kill_normal = sim_normal_health(target_level) / sum.mean;
    }
    Ok(sum)
}

fn run(args: Args) -> Result<(), String> {
    let raw = std::fs::read(&args.config).map_err(|e| format!("{}: {e}", args.config.display()))?;
    let mut conf: Config = serde_json::from_slice(&raw).map_err(|e| format!("the config: {e}"))?;
    let mut class: Class = match &conf.class_data {
        Some(data) => {
            let mut c: Class = serde_json::from_str(data.get()).map_err(|e| format!("the class: {e}"))?;
            c.with_builtins();
            c
        }
        None if conf.class.is_empty() => return Err("the config needs a class file or classData".into()),
        None => read_class(beside(&args.config, &conf.class)).map_err(|e| e.to_string())?,
    };
    if let Some(r) = &args.runs {
        conf.runs = parse_runs(r)?;
    }
    if args.target_level > 0 {
        conf.target_level = args.target_level;
    }
    if args.distance > 0.0 {
        conf.distance = args.distance;
    }
    if args.level > 0 {
        conf.level = args.level;
    }
    if !args.spec.is_empty() {
        conf.specialization = args.spec.clone();
    }
    if conf.runs.is_empty() {
        conf.runs = vec![
            Runs {
                seconds: 20.0,
                count: 20,
            },
            Runs {
                seconds: 300.0,
                count: 5,
            },
            Runs {
                seconds: 600.0,
                count: 5,
            },
        ];
    }
    let rotations = if args.rotations.is_empty() {
        (!conf.rotations.is_empty()).then(|| beside(&args.config, &conf.rotations))
    } else {
        Some(PathBuf::from(&args.rotations))
    };
    if !args.rotation.is_empty() {
        conf.rotation = args.rotation.clone();
    }
    if let Some(path) = &rotations {
        let more = rotation_strategies(path, &class, &conf.specialization, &conf.rotation)
            .map_err(|e| e.to_string())?;
        conf.strategies.extend(more);
    }
    if !args.focus.is_empty() {
        conf.focus = args.focus.clone();
    }
    if !conf.focus.is_empty() {
        let Some(path) = &rotations else {
            return Err(format!(
                "focus {} needs a rotations file to come from",
                conf.focus
            ));
        };
        let file = rotation::read(path).map_err(|e| e.to_string())?;
        let Some(fo) = file.focus_named(&conf.specialization, &conf.focus) else {
            return Err(format!("{} has no gear focus {}", path.display(), conf.focus));
        };
        conf.typical.focus = fo.weights.clone();
    }
    if conf.strategies.is_empty() {
        return Err("the config has no strategies".into());
    }
    for s in &conf.strategies {
        if let Some(id) = s.abilities.iter().find(|id| class.ability(id).is_none()) {
            return Err(format!("strategy {:?}: the class has no ability {id}", s.name));
        }
        if s.rotation.is_none() && s.r#type != "priority" && s.r#type != "rotation" {
            return Err(format!(
                "strategy {:?}: type must be priority or rotation",
                s.name
            ));
        }
    }
    let build = Build {
        specialization: conf.specialization.clone(),
        talents: conf.talents.clone(),
    };
    let level = conf.level.max(1);
    let spec = class.allowed(&build, level).specialization;
    let name = std::mem::take(&mut class.name);
    let setup = SimSetup {
        class: Arc::new(class),
        level,
        build,
        target_level: conf.target_level,
        distance: conf.distance,
        gear: conf.gear.clone(),
        typical: conf.typical.clone(),
        fights_back: conf.fights_back,
        pack: args.pack,
    };
    let target_level = if conf.target_level > 0 {
        conf.target_level
    } else {
        level
    };
    let mut results = Vec::new();
    for s in &conf.strategies {
        for r in &conf.runs {
            results.push(summarize(&setup, s, *r, target_level)?);
        }
    }
    if args.json {
        let out = Output {
            class: name,
            level,
            specialization: spec,
            target_level,
            normal_health: sim_normal_health(target_level),
            results,
        };
        println!(
            "{}",
            serde_json::to_string_pretty(&out).expect("the output encodes")
        );
        return Ok(());
    }
    println!(
        "{name}, level {level}, {}, against a normal mob at level {target_level}, with {} health\n",
        if spec.is_empty() {
            "no specialization"
        } else {
            &spec
        },
        sim_normal_health(target_level)
    );
    println!(
        "{:>40}  {:>7}  {:>4}  {:>9}  {:>9}  {:>9}  {:>13}",
        "strategy", "length", "runs", "mean DPS", "min", "max", "kill a normal"
    );
    for s in &results {
        println!(
            "{:>40}  {:>6}s  {:>4}  {:>9.1}  {:>9.1}  {:>9.1}  {:>11.1} s",
            s.strategy, s.seconds, s.runs, s.mean, s.min, s.max, s.kill_normal
        );
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Error: {e}");
            ExitCode::FAILURE
        }
    }
}

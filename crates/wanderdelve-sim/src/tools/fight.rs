//! fight times described group fights (schema/fight.schema.json): each pull, by each size of its
//! group, on seeded runs of the bot sim on the game itself, reporting the kill times, how hard the
//! tank was hit between kills, the healing it took, and how it ended. Usage:
//!
//!     wanderdelve-fight --world ../testbed [--runs 20] [--sizes 2,3,4,5] [--seed 1]
//!         [--rotations-dir data] [--json out.json] fights/*.json
//!
//! With no fight files it runs the stock fights, this crate's fights/. --json writes every run,
//! with the tank's health each second.

use std::io::Write;
use std::path::{Path, PathBuf};

use clap::Parser;
use serde::Serialize;

use super::put;
use crate::sim::{FightFile, Run, load_once, many, read_fight, rotations_in};

/// Where the stock fights and the classes' rotations are, in this repo.
fn here(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)
}

#[derive(Parser, Debug)]
#[command(
    name = "wanderdelve-fight",
    about = "Times described group fights at each size of their group"
)]
pub struct Args {
    /// The world whose classes and creatures to use, a folder or zip.
    #[arg(long, default_value = "")]
    world: String,
    /// Seeded runs of each fight at each size.
    #[arg(long, default_value_t = 20)]
    runs: usize,
    /// The group sizes to run each fight at, as 2,3,5 (its whole group when blank).
    #[arg(long, default_value = "")]
    sizes: String,
    /// The first run's seed.
    #[arg(long, default_value_t = 1)]
    seed: u64,
    /// Where the classes' rotations files are, as <dir>/stock-system/rotations/knight.json.
    #[arg(long)]
    rotations_dir: Option<PathBuf>,
    /// A file to write every run to.
    #[arg(long)]
    json: Option<PathBuf>,
    /// The fight files.
    fights: Vec<PathBuf>,
}

/// A fight at one size of its group, over its runs.
#[derive(Debug, Serialize)]
pub struct Result {
    pub fight: String,
    pub size: usize,
    pub runs: Vec<Run>,
    #[serde(rename = "summary")]
    pub sum: Sum,
}

/// A fight's medians over its runs. Seconds are from the first hit.
#[derive(Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sum {
    /// The share of runs the group won, and the median members dead.
    pub won: f64,
    pub deaths: f64,
    /// How long the fight went, and when each mob died, of the runs it died in, in the fight's
    /// order (0 for one no run killed).
    pub length: f64,
    pub killed_at: Vec<f64>,
    /// The least of its health the tank had, a share, and how many seconds it would have lasted
    /// unhealed in each stretch between kills (0 for none taken).
    pub tank_lowest: f64,
    pub tank_unhealed: Vec<f64>,
    /// The group's damage a second; the damage it took a second, which healing had to make up;
    /// and the healing it got a second.
    pub dps: f64,
    pub needed: f64,
    pub healed: f64,
    /// The share of their pool the healers spent, and the least share they had (both 0 with no
    /// healer).
    pub healer_spent: f64,
    pub healer_lowest: f64,
}

/// Runs fight on its arguments, the first being the command's name, writing to out and errs.
pub fn run(args: &[String], out: &mut dyn Write, errs: &mut dyn Write) -> std::result::Result<(), String> {
    let a = Args::try_parse_from(args).map_err(|e| e.to_string())?;
    if a.world.is_empty() {
        return Err("give a --world".into());
    }
    let mut paths = a.fights.clone();
    if paths.is_empty() {
        let dir = here("fights");
        paths = std::fs::read_dir(&dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        paths.sort();
    }
    let fights: Vec<FightFile> = paths
        .iter()
        .map(|p| read_fight(p))
        .collect::<std::result::Result<_, _>>()?;
    let world = load_once(Path::new(&a.world)).map_err(|e| format!("reading the world: {e}"))?;
    let rotations_dir = a.rotations_dir.clone().unwrap_or_else(|| here("../../data"));
    let mut results = Vec::new();
    for f in &fights {
        for n in sizes_of(&a.sizes, f.group.len())? {
            let s = f
                .setup(&world, Some(rotations_in(&rotations_dir)), n)
                .map_err(|e| format!("{}: {e}", f.name))?;
            put(errs, &format!("{}, {n} of the group\n", f.name))?;
            let rs = many(&s, a.runs, a.seed).map_err(|e| format!("{} with {n}: {e}", f.name))?;
            let sum = summarize(&rs, f.mobs.len());
            results.push(Result {
                fight: f.name.clone(),
                size: n,
                runs: rs,
                sum,
            });
        }
    }
    report(out, &results)?;
    if let Some(path) = &a.json {
        let text = serde_json::to_string_pretty(&results).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

/// The group sizes to run a fight at, none over its group's.
fn sizes_of(list: &str, most: usize) -> std::result::Result<Vec<usize>, String> {
    if list.is_empty() {
        return Ok(vec![most]);
    }
    let mut out = Vec::new();
    for p in list.split(',') {
        let n = match p.trim().parse::<usize>() {
            Ok(n) if n >= 1 => n,
            _ => return Err(format!("--sizes: {p:?} isn't a group size")),
        };
        if n <= most && !out.contains(&n) {
            out.push(n);
        }
    }
    Ok(out)
}

fn summarize(runs: &[Run], mobs: usize) -> Sum {
    let mut s = Sum::default();
    let (mut deaths, mut length, mut lowest) = (Vec::new(), Vec::new(), Vec::new());
    let (mut dps, mut needed, mut healed) = (Vec::new(), Vec::new(), Vec::new());
    let (mut spent, mut healer_low) = (Vec::new(), Vec::new());
    let mut killed: Vec<Vec<f64>> = vec![Vec::new(); mobs];
    let mut unhealed: Vec<Vec<f64>> = Vec::new();
    for r in runs {
        if r.won {
            s.won += 1.0;
        }
        let (mut dead, mut dealt, mut taken, mut healing) = (0.0, 0.0, 0.0, 0.0);
        for m in &r.members {
            if m.died {
                dead += 1.0;
            }
            dealt += m.damage_dealt;
            taken += m.damage_taken;
            healing += m.healing;
            if m.role == "healer" {
                let pool = pool_of(m);
                let start = m.start.get(&pool).copied().unwrap_or(0.0).max(1.0);
                spent.push(m.spent.get(&pool).copied().unwrap_or(0.0) / start);
                healer_low.push(m.lowest_share.get(&pool).copied().unwrap_or(0.0));
            }
        }
        deaths.push(dead);
        let end = length_of(r);
        length.push(end);
        if end > 0.0 {
            dps.push(dealt / end);
            needed.push(taken / end);
            healed.push(healing / end);
        }
        for (k, at) in r.killed_at.iter().enumerate() {
            if let Some(list) = r.kill_order.get(k).and_then(|i| killed.get_mut(*i)) {
                list.push(*at);
            }
        }
        if let Some(low) = r.tank_health.iter().copied().reduce(f64::min) {
            lowest.push(low);
        }
        for (k, u) in r.tank_unhealed.iter().enumerate() {
            if k >= unhealed.len() {
                unhealed.push(Vec::new());
            }
            unhealed[k].push(*u);
        }
    }
    s.won /= runs.len().max(1) as f64;
    (s.deaths, s.length, s.tank_lowest) = (median(&deaths), median(&length), median(&lowest));
    (s.dps, s.needed, s.healed) = (median(&dps), median(&needed), median(&healed));
    (s.healer_spent, s.healer_lowest) = (median(&spent), median(&healer_low));
    // 0 for one no run killed.
    s.killed_at = killed.iter().map(|k| median(k)).collect();
    s.tank_unhealed = unhealed.iter().map(|u| median(u)).collect();
    s
}

/// How long a run's fight went: to its last kill when it won, or as far as it got.
fn length_of(r: &Run) -> f64 {
    match r.killed_at.last() {
        Some(last) if r.won => *last,
        _ => r.tank_health.len() as f64,
    }
}

/// The resource a member has the most of, which a healer heals from.
fn pool_of(m: &crate::sim::MemberRun) -> String {
    let mut pool: Option<(&String, f64)> = None;
    for (k, v) in &m.start {
        if pool.is_none_or(|(_, most)| *v > most) {
            pool = Some((k, *v));
        }
    }
    pool.map(|(k, _)| k.clone()).unwrap_or_default()
}

fn median(xs: &[f64]) -> f64 {
    if xs.is_empty() {
        return 0.0;
    }
    let mut s = xs.to_vec();
    s.sort_by(f64::total_cmp);
    let n = s.len();
    if n % 2 == 1 {
        s[n / 2]
    } else {
        (s[n / 2 - 1] + s[n / 2]) / 2.0
    }
}

fn report(out: &mut dyn Write, results: &[Result]) -> std::result::Result<(), String> {
    for r in results {
        let s = &r.sum;
        put(
            out,
            &format!(
                "{}, {} of the group: won {:.0}%, {:.0} dead, {:.1} s, {:.0} damage a second\n",
                r.fight,
                r.size,
                s.won * 100.0,
                s.deaths,
                s.length,
                s.dps
            ),
        )?;
        put(out, &format!("  each killed at {}\n", seconds(&s.killed_at)))?;
        put(
            out,
            &format!(
                "  tank: as low as {:.0}%, lasting unhealed {}\n",
                s.tank_lowest * 100.0,
                seconds(&s.tank_unhealed)
            ),
        )?;
        put(
            out,
            &format!("  healing: {:.0} needed a second, {:.0} done", s.needed, s.healed),
        )?;
        if s.healer_spent > 0.0 || s.healer_lowest > 0.0 {
            put(
                out,
                &format!(
                    ", the healer spending {:.0}% of their pool, as low as {:.0}%",
                    s.healer_spent * 100.0,
                    s.healer_lowest * 100.0
                ),
            )?;
        }
        put(out, "\n")?;
    }
    Ok(())
}

/// A list of times, a dash for a stretch with nothing taken.
fn seconds(xs: &[f64]) -> String {
    if xs.is_empty() {
        return "none".into();
    }
    xs.iter()
        .map(|x| {
            if *x == 0.0 || x.is_infinite() {
                "-".into()
            } else {
                format!("{x:.1}")
            }
        })
        .collect::<Vec<String>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::super::testing::{file, run as run_tool, temp_dir, world};
    use super::*;

    const BOARS: &str = r#"{
      "level": 10,
      "mobs": [{"creature": "stock-creatures:boar"}, {"creature": "stock-creatures:boar", "health": 1.5}, {"creature": "stock-creatures:boar"}],
      "group": [
        {"role": "tank", "class": "adventur", "spec": "tough"},
        {"role": "healer", "class": "adventur", "spec": "kind"},
        {"role": "damage", "class": "adventur", "spec": "mean"}
      ]
    }"#;

    #[test]
    fn fights_are_timed_at_each_size() {
        let path = file("boars.json", BOARS);
        let json = temp_dir().join("runs.json");
        let (w, j) = (
            world().to_string_lossy().into_owned(),
            json.to_string_lossy().into_owned(),
        );
        let (r, text, errs) = run_tool(
            run,
            &[
                "--world", &w, "--runs", "2", "--sizes", "3,1,3,9", "--json", &j, &path,
            ],
        );
        r.expect(&errs);
        for want in [
            "boars, 3 of the group: won 100%",
            "boars, 1 of the group",
            "each killed at",
            "lasting unhealed",
            "the healer spending",
        ] {
            assert!(text.contains(want), "no {want:?} in\n{text}");
        }
        let results: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&json).expect("the runs")).expect("json");
        let results = results.as_array().expect("a list");
        assert_eq!(results.len(), 2);
        assert_eq!(results[0]["runs"].as_array().map(Vec::len), Some(2));
        let s = &results[0]["summary"];
        let killed: Vec<f64> = s["killedAt"]
            .as_array()
            .expect("kills")
            .iter()
            .filter_map(|v| v.as_f64())
            .collect();
        let num = |k: &str| s[k].as_f64().expect(k);
        assert!(
            killed.len() == 3 && killed[0] > 0.0 && killed[2] >= killed[0],
            "{s}"
        );
        assert!(num("length") >= killed[2] && num("healerSpent") > 0.0, "{s}");
        assert!(num("needed") > 0.0 && num("dps") > 0.0, "{s}");
    }

    #[test]
    fn fight_needs_a_world_and_sizes() {
        let err = run_tool(run, &[]).0.expect_err("no world");
        assert!(err.contains("--world"), "{err}");
        assert!(sizes_of("2,x", 5).is_err(), "a size that isn't a number");
    }

    #[test]
    fn a_summary_is_the_runs_medians() {
        let runs = [
            Run {
                won: true,
                killed_at: vec![4.0, 10.0],
                kill_order: vec![1, 0],
                tank_health: vec![1.0, 0.5, 0.8],
                tank_unhealed: vec![20.0, 0.0],
                ..Run::default()
            },
            Run {
                killed_at: vec![6.0],
                kill_order: vec![1],
                tank_health: vec![1.0, 0.2, 0.1, 0.0],
                tank_unhealed: vec![10.0, 30.0],
                ..Run::default()
            },
        ];
        let s = summarize(&runs, 2);
        assert_eq!((s.won, s.killed_at[0], s.killed_at[1]), (0.5, 10.0, 5.0));
        assert_eq!((s.tank_lowest, s.tank_unhealed[0], s.length), (0.25, 15.0, 7.0));
        assert_eq!(seconds(&[1.25, 0.0]), "1.2, -");
    }

    /// Each stock fight reads.
    #[test]
    fn the_stock_fights_are_fights() {
        let paths: Vec<PathBuf> = std::fs::read_dir(here("fights"))
            .expect("the stock fights")
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect();
        assert!(paths.len() >= 4, "{} stock fights", paths.len());
        for p in paths {
            read_fight(&p).expect("a fight");
        }
    }
}

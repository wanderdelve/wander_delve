//! combatcompare sets fights people played beside the sims: for each fight it reads from a combat
//! log (the game server's, or a sim's), it sims the same setup (the characters in their gear, the
//! mobs that joined, placed as they stood) and lines up three numbers for each measure: the
//! design's target (docs/balance.md's base line), the sim's spread, and the real fight, saying
//! where the real one sits in the sim's spread. That tells whether the target, the sim or the
//! game is off. Usage:
//!
//!     wanderdelve-combatcompare --log combat-2026-11-19.jsonl --world ../testbed [--player NAME] [--fight N] [--last 5] [--runs 200]
//!
//! --world is the world the fights were in, a folder or zip. --player picks one player's fights,
//! and --fight one fight by its id; --last keeps only the last that many.

use std::collections::BTreeMap;
use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use clap::Parser;
use wanderdelve_world::World;

use super::{print, put};
use crate::sim::{
    LoggedFight, MemberRun, Run, load_once, many, percentile, read_fights, spread_of, summarize,
};
use crate::table::Table;

#[derive(Parser, Debug)]
#[command(
    name = "wanderdelve-combatcompare",
    about = "Sets fights from a combat log beside sims of them"
)]
pub struct Args {
    /// The combat log to read.
    #[arg(long)]
    log: Option<PathBuf>,
    /// The world the fights were in, a folder or zip.
    #[arg(long, default_value = "")]
    world: String,
    /// Only this player's fights, by name.
    #[arg(long, default_value = "")]
    player: String,
    /// Only this fight, by id.
    #[arg(long, default_value_t = 0)]
    fight: i64,
    /// Only the last this many fights.
    #[arg(long, default_value_t = 0)]
    last: usize,
    /// Sim runs for each fight.
    #[arg(long, default_value_t = 200)]
    runs: usize,
}

/// Runs combatcompare on its arguments, the first being the command's name, writing to out.
pub fn run(args: &[String], out: &mut dyn Write, _errs: &mut dyn Write) -> Result<(), String> {
    let a = Args::try_parse_from(args).map_err(|e| e.to_string())?;
    let Some(log) = a.log.as_ref().filter(|_| !a.world.is_empty()) else {
        return Err("give a --log and a --world".into());
    };
    let file = std::fs::File::open(log).map_err(|e| format!("{}: {e}", log.display()))?;
    let fights = read_fights(BufReader::new(file))?;
    let world = load_once(Path::new(&a.world)).map_err(|e| format!("reading the world: {e}"))?;
    // Each pick is a fight, its player, and the player's fight before.
    let mut picks: Vec<(usize, i64, Option<usize>)> = Vec::new();
    let mut previous: BTreeMap<i64, usize> = BTreeMap::new();
    for (i, fight) in fights.iter().enumerate() {
        for id in fight.players() {
            let Some(who) = fight.who.get(&id) else { continue };
            if (a.player.is_empty() || who.name.eq_ignore_ascii_case(&a.player))
                && (a.fight == 0 || fight.id == a.fight)
                && !who.class.is_empty()
                && !fight.mobs().is_empty()
                && fight.why != "merged"
            {
                picks.push((i, id, previous.get(&id).copied()));
            }
            previous.insert(id, i);
        }
    }
    if a.last > 0 && picks.len() > a.last {
        picks.drain(..picks.len() - a.last);
    }
    if picks.is_empty() {
        return Err("no fights in the log match".into());
    }
    for (i, player, before) in picks {
        compare(
            out,
            &fights[i],
            player,
            before.map(|b| &fights[b]),
            world.clone(),
            a.runs,
        )?;
    }
    Ok(())
}

fn compare(
    out: &mut dyn Write,
    f: &LoggedFight,
    player: i64,
    before: Option<&LoggedFight>,
    world: Arc<World>,
    runs: usize,
) -> Result<(), String> {
    let real = f.played_by(player, before);
    let setup = f.setup_of(player, world)?;
    let all = many(&setup, runs, 1)?;
    let sum = summarize(&all);
    let me = &f.who[&player];
    let mut mobs: BTreeMap<String, usize> = BTreeMap::new();
    for id in f.mobs() {
        let name = f.who[&id]
            .creature
            .trim_start_matches("stock-creatures:")
            .to_string();
        *mobs.entry(name).or_default() += 1;
    }
    let against: Vec<String> = mobs.iter().map(|(name, n)| format!("{n} {name}")).collect();
    let why = if f.why.is_empty() { "unfinished" } else { &f.why };
    put(
        out,
        &format!(
            "fight {}: {}, {} level {}, vs {}, {why}; sim won {} of {}\n\n",
            f.id,
            me.name,
            me.class,
            me.level,
            against.join(", "),
            sum.wins,
            sum.runs
        ),
    )?;
    let (ttk_target, lost_target) = f.target(player);
    let mut t = Table::right();
    t.row(["", "target", "sim median", "sim p10-p90", "real", "real's place"]);
    let mut row =
        |name: &str, target: Option<f64>, of: &dyn Fn(&Run) -> f64, real: f64, scale: f64, digits: usize| {
            let values: Vec<f64> = all.iter().map(|r| of(r) * scale).collect();
            let spread = spread_of(&values, false);
            let n = |v: f64| format!("{v:.digits$}");
            t.row([
                name.to_string(),
                target.map_or("-".into(), |v| n(v * scale)),
                n(spread.median),
                format!("{}-{}", n(spread.p10), n(spread.p90)),
                n(real * scale),
                place(percentile(&values, real * scale)),
            ]);
        };
    let r = &real.run;
    row(
        "time to kill (s)",
        Some(ttk_target),
        &|r| r.time_to_kill,
        r.time_to_kill,
        1.0,
        1,
    );
    row(
        "health lost (%)",
        Some(lost_target),
        &|r| first_member(r).health_lost,
        r.health_lost,
        100.0,
        0,
    );
    row(
        "damage taken",
        None,
        &|r| first_member(r).damage_taken,
        r.damage_taken,
        1.0,
        0,
    );
    row(
        "damage dealt",
        None,
        &|r| first_member(r).damage_dealt,
        r.damage_dealt,
        1.0,
        0,
    );
    for (k, v) in &r.spent {
        let spent = |run: &Run| first_member(run).spent.get(k).copied().unwrap_or(0.0);
        row(&format!("{k} spent"), None, &spent, *v, 1.0, 0);
    }
    print(&t, out)?;
    if before.is_some() {
        put(
            out,
            &format!(
                "\ndowntime before it: {:.1} s; moving in it: {:.1} s\n",
                real.downtime, real.moving
            ),
        )?;
    } else {
        put(out, &format!("\nmoving in it: {:.1} s\n", real.moving))?;
    }
    put(out, "\ndamage dealt by source: real share, sim median share\n")?;
    let shares = own_shares(&all);
    let mut sources: Vec<(&String, &f64)> = r.by_ability.iter().collect();
    sources.sort_by(|a, b| b.1.total_cmp(a.1));
    for (k, v) in sources {
        put(
            out,
            &format!(
                "  {k:<24} {:5.1}%  {:5.1}%\n",
                100.0 * v / r.damage_dealt.max(1.0),
                100.0 * shares.get(k).copied().unwrap_or(0.0)
            ),
        )?;
    }
    put(out, "\n")
}

/// The run's first character's, the one the fight is played by.
fn first_member(r: &Run) -> MemberRun {
    r.members.first().cloned().unwrap_or_default()
}

/// Each ability's median share of the first character's damage dealt, by ability, counting
/// runs it did nothing with as none.
fn own_shares(runs: &[Run]) -> BTreeMap<String, f64> {
    let mut shares: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for r in runs {
        let m = first_member(r);
        if m.damage_dealt > 0.0 {
            for (k, v) in &m.by_ability {
                shares.entry(k.clone()).or_default().push(v / m.damage_dealt);
            }
        }
    }
    shares
        .into_iter()
        .map(|(k, mut v)| {
            v.resize(v.len().max(runs.len()), 0.0);
            (k, spread_of(&v, false).median)
        })
        .collect()
}

/// Where a real fight sits among the sim's runs.
fn place(percentile: f64) -> String {
    if percentile.is_nan() {
        return "-".into();
    }
    if percentile < 10.0 {
        return "under the sims".into();
    }
    if percentile > 90.0 {
        return "over the sims".into();
    }
    let n = percentile.round() as i64;
    let suffix = match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{n}{suffix} percentile")
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::super::testing::{run as run_tool, temp_dir, world};
    use super::*;
    use crate::sim::{Layout, Setup, once};

    /// A combat log of two fights a sim played, as the game server logs real ones.
    fn played() -> (String, String) {
        let w = world();
        let log = Arc::new(Mutex::new(Vec::<u8>::new()));
        let s = Setup {
            class: "adventur".into(),
            level: 3,
            creature: "stock-creatures:boar".into(),
            distance: 30.0,
            limit: 600.0,
            layout: Some(Layout {
                kind: "row".into(),
                count: 2,
                spacing: 60.0,
                ..Layout::default()
            }),
            combat_log: Some(log.clone()),
            ..Setup::new(load_once(&w).expect("the world"))
        };
        once(&s, 1).expect("a run");
        let path = temp_dir().join("combat.jsonl");
        std::fs::write(&path, log.lock().expect("the log").as_slice()).expect("the log");
        (
            path.to_string_lossy().into_owned(),
            w.to_string_lossy().into_owned(),
        )
    }

    #[test]
    fn compares_real_fights_with_the_sims() {
        let (log, w) = played();
        let (r, out, errs) = run_tool(
            run,
            &["--log", &log, "--world", &w, "--player", "simbot", "--runs", "6"],
        );
        r.expect(&errs);
        for want in [
            "fight 1: Simbot, adventur level 3, vs 1 boar, killed",
            "fight 2:",
            "time to kill (s)",
            "real's place",
            "downtime before it",
            "damage dealt by source",
        ] {
            assert!(out.contains(want), "no {want:?} in:\n{out}");
        }
        let (r, out, _) = run_tool(
            run,
            &["--log", &log, "--world", &w, "--fight", "2", "--runs", "2"],
        );
        r.expect("one fight");
        assert!(!out.contains("fight 1:"), "{out}");
        let (r, out, _) = run_tool(run, &["--log", &log, "--world", &w, "--last", "1", "--runs", "2"]);
        r.expect("the last");
        assert_eq!(out.matches("fight ").count(), 1, "{out}");
    }

    #[test]
    fn bad_arguments() {
        let (log, w) = played();
        for args in [
            vec![],
            vec!["--log", &log],
            vec!["--log", "nope", "--world", &w],
            vec!["--log", &log, "--world", "nope"],
            vec!["--log", &log, "--world", &w, "--player", "nobody"],
        ] {
            assert!(run_tool(run, &args).0.is_err(), "took {args:?}");
        }
        assert_eq!(place(5.0), "under the sims");
        assert_eq!(place(95.0), "over the sims");
        assert_eq!(place(50.0), "50th percentile");
        assert_eq!(place(72.0), "72nd percentile");
        assert_eq!(place(11.2), "11th percentile");
        assert_eq!(place(21.0), "21st percentile");
    }

    /// A group's runs compare by the player's own damage, not the group's.
    #[test]
    fn shares_are_the_players_own() {
        let member = |dealt: f64, by: &[(&str, f64)]| MemberRun {
            damage_dealt: dealt,
            by_ability: by.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
            ..MemberRun::default()
        };
        let runs = [
            Run {
                members: vec![
                    member(100.0, &[("swing", 25.0), ("jab", 75.0)]),
                    member(900.0, &[("bolt", 900.0)]),
                ],
                ..Run::default()
            },
            Run {
                members: vec![member(100.0, &[("swing", 25.0), ("jab", 75.0)])],
                ..Run::default()
            },
            Run {
                members: vec![member(50.0, &[("swing", 50.0)])],
                ..Run::default()
            },
        ];
        let got = own_shares(&runs);
        assert_eq!((got["swing"], got["jab"]), (0.25, 0.75));
        assert!(!got.contains_key("bolt"));
    }
}

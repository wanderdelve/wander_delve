//! botsim runs a bot against a world's creature on the game's own combat, many times on seeded
//! dice, and reports the spread of how the fights went. It's for tuning. Usage:
//!
//!     wanderdelve-botsim [--runs 200] [--seed 1] [--sloppiness perfect,casual] [--log FILE] [--json]
//!         [--rotation NAME --rotations FILE] [--focus NAME --rotations FILE] config.json
//!
//! The config:
//!
//!     {
//!       "world": "../testbed",
//!       "class": "stock-gameplay:warrior", "level": 1, "specialization": "", "talents": {},
//!       "typical": { "quality": "uncommon", "levels": 0 },
//!       "creature": "stock-gameplay:boar", "creatureLevel": 1, "distance": 5, "arena": 200,
//!       "layout": { "kind": "row", "count": 4, "spacing": 40 },
//!       "group": [{ "role": "healer", "specialization": "kind" }], "role": "tank", "targeting": "focus",
//!       "limit": 300, "alone": true,
//!       "sloppiness": "good",
//!       "bags": { "stock-gameplay:health-potion": 3 },
//!       "bot": { "abilities": ["jab00adv"], "heal_below": 0.4, "potion_below": 0.3, "potion": "stock-gameplay:health-potion" }
//!     }
//!
//! "world" is a world's folder or zip, relative to the config. The character wears typical gear
//! for its level unless "gear" gives it items in the item format. The creature is the world's, by
//! id, at "creatureLevel" (the character's level when left out), in the middle of a round, flat
//! arena of radius "arena" feet (200), with the character "distance" feet off. "layout" places
//! several of it, in a "row" going away from the character or round a "camp", and "units" places
//! each by hand: { "creature", "level", "at": [x, z] from the middle }. "bot" is more of the fight
//! strategy's config: queue, spam, kite, potion_below, defensive_below, flee_below, rest_below and
//! the items they use. "sloppiness" is perfect, good or casual, and "bags" what it carries.
//! "alone" has the character fight as in a dungeon for one, holding its solo buffs, as a boss
//! built for one is meant to be fought.
//!
//! --log FILE logs one run's fight to FILE. --sloppiness perfect,casual runs each on the same
//! seeds and compares them. --rotation has the character play that rotation from --rotations,
//! its class's rotations file, using nothing it doesn't name; the bot config's "rotation" and
//! "rotations" do the same. --focus dresses it in typical gear whose secondary ratings lean as
//! that gear focus of the rotations file's says.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::PathBuf;

use clap::Parser;
use serde_json::{Value, json};
use wanderdelve_rules::rotation;

use super::{numbers, print, put, spread_row};
use crate::sim::{
    Layout, Run, Setup, Summary, WEIGHTS_DELTA, WEIGHTS_SPREAD, Weights, many, once, read_config, summarize,
    weigh,
};
use crate::table::Table;
use wanderdelve_bots::Log;

#[derive(Parser, Debug)]
#[command(
    name = "wanderdelve-botsim",
    about = "Runs a bot against a world's creature, many times, and reports how the fights went"
)]
pub struct Args {
    /// How many seeded runs.
    #[arg(long, default_value_t = 200)]
    runs: usize,
    /// The first run's seed.
    #[arg(long, default_value_t = 1)]
    seed: u64,
    /// Log one run's fight, on the first seed, to this file: it's long, everything the bot heard.
    #[arg(long)]
    log: Option<PathBuf>,
    /// Print the runs and summary as JSON.
    #[arg(long)]
    json: bool,
    /// The character's level, over the config's.
    #[arg(long, default_value_t = 0)]
    level: i64,
    /// How sloppily the bot plays, over the config's: perfect, good or casual, or several to
    /// compare, as perfect,casual.
    #[arg(long, default_value = "")]
    sloppiness: String,
    /// How the bots pick targets, several to compare on the same seeds, as focus,nearest.
    #[arg(long, default_value = "")]
    targeting: String,
    /// Compare the setup with and without the crowd control its marked units get.
    #[arg(long)]
    cc: bool,
    /// Pull sizes to sweep, as 1,2,3: that many of the creature in one pack, in place of the
    /// config's units.
    #[arg(long, default_value = "")]
    pulls: String,
    /// Character levels to sweep, as 4,5,6.
    #[arg(long, default_value = "")]
    levels: String,
    /// Weigh each stat: what a point of each secondary, the primary stat and weapon damage is
    /// worth, on the same seeds.
    #[arg(long)]
    weights: bool,
    /// With --weights, how many points of each stat to add.
    #[arg(long, default_value_t = WEIGHTS_DELTA)]
    delta: f64,
    /// Compare the damage dealers in typical gear this many item levels over theirs, as
    /// -15,0,15, for the threat rules.
    #[arg(long, default_value = "", allow_hyphen_values = true)]
    dps_gear: String,
    /// The rotation the character plays, by name, from --rotations, for its specialization.
    #[arg(long, default_value = "")]
    rotation: String,
    /// The class's rotations file, as data/stock-gameplay/rotations/knight.json.
    #[arg(long, default_value = "")]
    rotations: String,
    /// The gear focus from --rotations its typical gear leans to, for its specialization.
    #[arg(long, default_value = "")]
    focus: String,
    /// The config file.
    config: PathBuf,
}

/// Runs botsim on its arguments, the first being the command's name, writing to out and errs.
pub fn run(args: &[String], out: &mut dyn Write, errs: &mut dyn Write) -> Result<(), String> {
    let a = Args::try_parse_from(args).map_err(|e| e.to_string())?;
    let mut setup = read_config(&a.config)?;
    if a.level > 0 {
        setup.level = a.level;
    }
    if !a.rotation.is_empty() {
        if a.rotations.is_empty() {
            return Err("--rotation needs --rotations, the class's rotations file".into());
        }
        setup
            .bot
            .insert("rotation".into(), Value::from(a.rotation.clone()));
        setup
            .bot
            .insert("rotations".into(), Value::from(a.rotations.clone()));
    }
    if !a.focus.is_empty() {
        if a.rotations.is_empty() {
            return Err("--focus needs --rotations, the class's rotations file".into());
        }
        let file = rotation::read(&a.rotations).map_err(|e| e.to_string())?;
        let Some(focus) = file.focus_named(&setup.specialization, &a.focus) else {
            let spec = if setup.specialization.is_empty() {
                "the unspecialized class"
            } else {
                &setup.specialization
            };
            return Err(format!(
                "{} has no gear focus {} for {spec}",
                a.rotations, a.focus
            ));
        };
        setup.typical.focus = focus.weights.clone();
    }
    let compared = a.sloppiness.contains(',');
    if !a.sloppiness.is_empty() && !compared {
        setup.sloppiness = a.sloppiness.clone();
    }
    if a.weights {
        let w = weigh(&setup, a.runs, a.seed, a.delta)?;
        if a.json {
            return put(
                out,
                &format!("{}\n", serde_json::to_string(&w).map_err(|e| e.to_string())?),
            );
        }
        return report_weights(out, &setup, &w, a.seed);
    }
    if !a.dps_gear.is_empty() {
        let ways: Vec<String> = a.dps_gear.split(',').map(str::to_string).collect();
        for levels in &ways {
            if levels.trim_start_matches('+').parse::<i64>().is_err() {
                return Err(format!("--dps-gear: {levels:?} isn't a whole number"));
            }
        }
        return compare_by(out, &setup, &ways, a.runs, a.seed, |s, levels| {
            *s = s.with_damage_gear(levels.trim_start_matches('+').parse().unwrap_or(0));
        });
    }
    if !a.targeting.is_empty() {
        let ways: Vec<String> = a.targeting.split(',').map(str::to_string).collect();
        return compare_by(out, &setup, &ways, a.runs, a.seed, |s, way| {
            s.targeting = way.into()
        });
    }
    if a.cc {
        let ways = ["cc".to_string(), "no cc".to_string()];
        return compare_by(out, &setup, &ways, a.runs, a.seed, |s, way| {
            s.no_cc = way == "no cc"
        });
    }
    if !a.pulls.is_empty() || !a.levels.is_empty() {
        return sweep(out, &setup, &a.pulls, &a.levels, a.runs, a.seed);
    }
    if compared {
        let ways: Vec<String> = a.sloppiness.split(',').map(str::to_string).collect();
        return compare_by(out, &setup, &ways, a.runs, a.seed, |s, level| {
            s.sloppiness = level.into()
        });
    }
    if let Some(path) = &a.log {
        let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
        setup.log = Some(Log::new(Box::new(file), 0));
        let r = once(&setup, a.seed)?;
        put(errs, &format!("the fight's log is in {}\n", path.display()))?;
        return report(out, &setup, &[r], a.json);
    }
    let all = many(&setup, a.runs, a.seed)?;
    report(out, &setup, &all, a.json)
}

/// Runs the setup each way `set` sets it, on the same seeds, and prints their medians side by
/// side, with how the last differs from the first.
fn compare_by(
    out: &mut dyn Write,
    s: &Setup,
    ways: &[String],
    runs: usize,
    seed: u64,
    set: impl Fn(&mut Setup, &str),
) -> Result<(), String> {
    let mut sums = Vec::new();
    for way in ways {
        let mut at = s.clone();
        set(&mut at, way);
        sums.push(summarize(&many(&at, runs, seed)?));
    }
    put(
        out,
        &format!(
            "{} level {} vs {}, {runs} runs each, medians\n\n",
            s.class, s.level, s.creature
        ),
    )?;
    let mut t = Table::right();
    let mut head = vec![String::new()];
    head.extend(ways.iter().cloned());
    head.push("change".into());
    t.row(head);
    let mut row = |name: &str, of: fn(&Summary) -> f64, format: fn(f64) -> String| {
        let mut cells = vec![name.to_string()];
        cells.extend(sums.iter().map(|s| format(of(s))));
        let (first, last) = (of(&sums[0]), of(&sums[sums.len() - 1]));
        cells.push(if first != 0.0 {
            format!("{:+.0}%", (last - first) / first * 100.0)
        } else {
            String::new()
        });
        t.row(cells);
    };
    row("won", |s| s.wins as f64, |v| format!("{v:.0}"));
    row("died", |s| s.deaths as f64, |v| format!("{v:.0}"));
    row(
        "time to kill (s)",
        |s| s.time_to_kill.median,
        |v| format!("{v:.1}"),
    );
    row(
        "health lost (%)",
        |s| s.health_lost.median * 100.0,
        |v| format!("{v:.0}"),
    );
    row("dps", |s| s.dps.median, |v| format!("{v:.1}"));
    if !s.group.is_empty() {
        row("deaths", |s| s.member_deaths, |v| format!("{v:.2}"));
        row("threat lost", |s| s.threat_losses.median, |v| format!("{v:.0}"));
        row(
            "threat lead, narrowest (%)",
            |s| s.main_narrowest.median * 100.0,
            |v| format!("{v:+.0}"),
        );
        row(
            "threat lead, opening (%)",
            |s| s.opening_lead.median * 100.0,
            |v| format!("{v:+.0}"),
        );
        row("healer pulls", |s| s.healer_pulls.median, |v| format!("{v:.0}"));
    }
    print(&t, out)
}

/// Runs the setup at each character level and pull size, on the same seeds, and prints how
/// dangerous each is: how often the character dies, the health it loses, and the time to kill.
fn sweep(
    out: &mut dyn Write,
    s: &Setup,
    pulls: &str,
    levels: &str,
    runs: usize,
    seed: u64,
) -> Result<(), String> {
    let mut counts = numbers(pulls).map_err(|e| format!("--pulls: {e}"))?;
    if counts.is_empty() {
        counts = vec![0]; // the config's own units
    }
    let mut lvls = numbers(levels).map_err(|e| format!("--levels: {e}"))?;
    if lvls.is_empty() {
        lvls = vec![s.level];
    }
    put(
        out,
        &format!("{} vs {}, {runs} runs each\n\n", s.class, s.creature),
    )?;
    let mut t = Table::right();
    t.row(["level", "pull", "died", "health lost", "worst", "time to kill"]);
    for &level in &lvls {
        for &count in &counts {
            let mut at = s.clone();
            at.level = level;
            if count > 0 {
                at.units.clear();
                at.layout = Some(Layout {
                    kind: "camp".into(),
                    count,
                    spacing: 8.0,
                    packed: true,
                    ..Layout::default()
                });
            }
            let sum = summarize(&many(&at, runs, seed)?);
            t.row([
                level.to_string(),
                if count > 0 {
                    count.to_string()
                } else {
                    "config".into()
                },
                format!("{:.0}%", 100.0 * sum.deaths as f64 / sum.runs as f64),
                format!("{:.0}%", sum.health_lost.median * 100.0),
                format!("{:.0}%", sum.health_lost.worst * 100.0),
                format!("{:.1} s", sum.time_to_kill.median),
            ]);
        }
    }
    print(&t, out)
}

fn report(out: &mut dyn Write, s: &Setup, runs: &[Run], as_json: bool) -> Result<(), String> {
    let sum = summarize(runs);
    if as_json {
        let text = serde_json::to_string_pretty(&json!({"summary": sum, "runs": runs}))
            .map_err(|e| e.to_string())?;
        return put(out, &format!("{text}\n"));
    }
    put(
        out,
        &format!(
            "{} level {} vs {}, {} runs: {} won, {} died, {} timed out\n\n",
            s.class, s.level, s.creature, sum.runs, sum.wins, sum.deaths, sum.timed_out
        ),
    )?;
    let mut t = Table::right();
    t.row(["", "median", "p10", "p90", "worst"]);
    let one = |v: f64| format!("{v:.1}");
    let whole = |v: f64| format!("{v:.0}");
    let two = |v: f64| format!("{v:.2}");
    spread_row(&mut t, "time to kill (s)", sum.time_to_kill, one, &[]);
    spread_row(&mut t, "engage (s)", sum.engage, one, &[]);
    spread_row(
        &mut t,
        "health lost (%)",
        sum.health_lost.scale(100.0),
        whole,
        &[],
    );
    spread_row(&mut t, "damage taken", sum.damage_taken, whole, &[]);
    spread_row(&mut t, "damage dealt", sum.damage_dealt, whole, &[]);
    spread_row(&mut t, "dps", sum.dps, one, &[]);
    if sum.kills.worst != 1.0 || sum.kills.median != 1.0 {
        spread_row(&mut t, "kills", sum.kills, whole, &[]);
        spread_row(&mut t, "kills a minute", sum.kills_per_minute, two, &[]);
        spread_row(&mut t, "each kill (s)", sum.kill_time, one, &[]);
    }
    if sum.pulls.median > 1.0 {
        spread_row(&mut t, "pulls", sum.pulls, whole, &[]);
        spread_row(&mut t, "pulls an hour", sum.pulls_per_hour, whole, &[]);
    }
    for (k, sp) in &sum.spent {
        spread_row(&mut t, &format!("{k} spent"), *sp, whole, &[]);
    }
    if sum.worst_5s.median > 0.0 {
        spread_row(
            &mut t,
            "worst 5 s taken (%)",
            sum.worst_5s.scale(100.0),
            whole,
            &[],
        );
        spread_row(&mut t, "95th pct 5 s (%)", sum.p95_in_5s.scale(100.0), whole, &[]);
        spread_row(&mut t, "average 5 s (%)", sum.mean_in_5s.scale(100.0), one, &[]);
        spread_row(&mut t, "worst / average", sum.spikiness, two, &[]);
    }
    print(&t, out)?;
    if sum.pulls.median > 1.0 {
        put(
            out,
            &format!(
                "\n{:.2} deaths a run\n",
                sum.member_deaths * sum.members.len() as f64
            ),
        )?;
    }
    if sum.members.len() > 1 {
        put(
            out,
            &format!(
                "\nby character, medians ({:.0} threat lost a run)\n",
                sum.threat_losses.median
            ),
        )?;
        let mut mt = Table::right();
        mt.row([
            "",
            "role",
            "died",
            "health lost",
            "damage",
            "healing",
            "lowest mana or energy",
            "worst 5 s",
            "worst / average",
        ]);
        for m in &sum.members {
            mt.row([
                m.name.clone(),
                if m.role.is_empty() {
                    "-".into()
                } else {
                    m.role.clone()
                },
                format!("{:.0}%", m.died * 100.0),
                format!("{:.0}%", m.health_lost * 100.0),
                format!("{:.0}", m.damage_dealt),
                format!("{:.0}", m.healing),
                if m.lowest_mana >= 0.0 {
                    format!("{:.0}%", m.lowest_mana * 100.0)
                } else {
                    "-".into()
                },
                format!("{:.0}%", m.worst_5s * 100.0),
                // Too little taken to say.
                if m.worst_5s >= 0.02 {
                    format!("{:.2}", m.spikiness)
                } else {
                    "-".into()
                },
            ]);
        }
        print(&mt, out)?;
        if sum.threat_runs > 0 {
            report_threat(out, &sum)?;
        }
    }
    if sum.walking > 0.0 || sum.recovering > 0.05 {
        put(
            out,
            &format!(
                "\ntime: {:.0}% fighting, {:.0}% walking, {:.0}% recovering ({:.0}% resting)\n",
                sum.fighting * 100.0,
                sum.walking * 100.0,
                sum.recovering * 100.0,
                sum.rested * 100.0
            ),
        )?;
    }
    if !sum.share.is_empty() {
        put(out, "\nmedian share of damage\n")?;
        let mut shares: Vec<(&String, &f64)> = sum.share.iter().collect();
        shares.sort_by(|a, b| b.1.total_cmp(a.1));
        for (k, v) in shares {
            put(out, &format!("  {k:<24} {:5.1}%\n", v * 100.0))?;
        }
    }
    Ok(())
}

/// Prints what a point of each stat is worth, with its error, against the primary stat, and the
/// secondaries' spread against the target.
fn report_weights(out: &mut dyn Write, s: &Setup, w: &Weights, seed: u64) -> Result<(), String> {
    put(
        out,
        &format!(
            "stat weights for {} level {}, {} {:.2} over {} runs (seeds {seed} to {})\n\n",
            s.class,
            s.level,
            w.measure,
            w.base,
            w.runs,
            seed + w.runs as u64 - 1
        ),
    )?;
    let resources: BTreeSet<&String> = w.stats.iter().flat_map(|x| x.spent.keys()).collect();
    let mut t = Table::right();
    let mut head: Vec<String> = ["stat", "added", "per point", "±95%", "vs primary"]
        .map(String::from)
        .to_vec();
    head.extend(resources.iter().map(|r| format!("{r}/s per point")));
    t.row(head);
    for x in &w.stats {
        let mut cells = vec![
            x.stat.clone(),
            format!("{:.1}", x.added),
            format!("{:.4}", x.per_point),
            format!("{:.4}", x.error),
            format!("{:.2}", x.relative),
        ];
        cells.extend(
            resources
                .iter()
                .map(|r| format!("{:.4}", x.spent.get(*r).copied().unwrap_or(0.0))),
        );
        t.row(cells);
    }
    print(&t, out)?;
    let (best, worst, ratio) = w.spread();
    let verdict = if ratio > WEIGHTS_SPREAD { "OVER" } else { "within" };
    put(
        out,
        &format!(
            "\nbest secondary {best} is {ratio:.2} times worst {worst} (target {WEIGHTS_SPREAD:.1}: {verdict})\n"
        ),
    )?;
    if w.unclear {
        put(
            out,
            "two secondaries are within their errors of each other: run more, or they're about equal\n",
        )?;
    }
    Ok(())
}

/// Prints how far ahead the tank kept on threat, beside the rules.
fn report_threat(out: &mut dyn Write, sum: &Summary) -> Result<(), String> {
    put(
        out,
        &format!(
            "\ntank's threat lead over the top damage dealer, {} runs (the low end is the worst)\n",
            sum.threat_runs
        ),
    )?;
    let mut t = Table::right();
    t.row(["", "median", "p10", "p90", "worst", "rule"]);
    let lead = |v: f64| format!("{v:+.0}%");
    spread_row(
        &mut t,
        "main target, average",
        sum.main_lead.scale(100.0),
        lead,
        &[""],
    );
    spread_row(
        &mut t,
        "main target, narrowest",
        sum.main_narrowest.scale(100.0),
        lead,
        &["over +10% (melee), +30% (range)"],
    );
    spread_row(
        &mut t,
        "opening, narrowest",
        sum.opening_lead.scale(100.0),
        lead,
        &["the same, from the opener"],
    );
    if sum.others_share.median > 0.0 || sum.others_share.worst > 0.0 {
        spread_row(
            &mut t,
            "other mobs, share",
            sum.others_share.scale(100.0),
            |v| format!("{v:.0}%"),
            &["15% to 80%"],
        );
    }
    spread_row(
        &mut t,
        "healer pulls",
        sum.healer_pulls,
        |v| format!("{v:.0}"),
        &["none"],
    );
    print(&t, out)
}

#[cfg(test)]
#[path = "botsim_tests.rs"]
mod tests;

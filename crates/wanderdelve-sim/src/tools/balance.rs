//! balance runs combat's full balance matrix on demand: every class and specialization in a
//! world, at each level and gear tier, in each kind of scenario, sims each many times on seeded
//! dice and sets their medians against the design's curves (docs/balance.md's base line),
//! failures first, with what each moved since the last run. It's for balance tuning and changes
//! that touch combat, and never part of a normal test run (the smoke set is). Usage:
//!
//!     wanderdelve-balance --world ../testbed [--levels 1,10,20,30,40,50,60] [--gear common,uncommon,uncommon+10,uncommon+25]
//!         [--kinds solo,pull3,quest,weights,tank,heals,threat,cleave] [--runs 50] [--weight-runs 1000] [--tanks stock/knight/guard,...]
//!         [--healers stock/cleric/slumber,...] [--heal-tank stock/knight/praesidium] [--dealers stock/monk/artist,...]
//!         [--last tmp/balance/last.json] [--scenarios crates/wanderdelve-sim/scenarios/smoke]
//!         [--rotations-dir data] [--rotation full] [--off-only]
//!
//! Kinds: "solo" is one same-level normal mob, judged on time to kill (0.7 to 1.4 times the base
//! line's) and health lost (0.4 to 1.6 times); "pull3" is a pack of three, judged on deaths
//! (under half); "quest" is three apart, reported as kills a minute; "weights" weighs the stats
//! in the solo fight (on --weight-runs), judged on the best secondary being worth at most 1.5
//! times the worst, and on a class's specs not all having the same best one; "tank" is each of
//! --tanks (class/spec) alone against a same-level elite, judged on its worst 5 s of damage taken
//! being at most 1.5 times its average 5 s, and on the tanks' worst 5 s being within 15% of each
//! other's at a level and gear tier; "heals" is each of --healers (class/spec): its main heal (the
//! biggest of its heals cast in 2.5 to 3 s) as a share of the health of --heal-tank in the same
//! gear, judged on the 30% (before 20) or 40% (from 20) target, a third either way; its quick
//! heal (the biggest cast in 1.5 s) as a share of the main, about a half, and its resource per
//! point healed over the main's, about 1.25; the bar spent on main heals as times the tank's
//! health, about 3.5, and how long that takes, about 30 s; and how long the bar takes to refill,
//! about 50 s; "threat" is each of --tanks with two of each of --dealers and the first of
//! --healers against a packed three, in equal gear and with the damage dealers a tier up, judged
//! on the tank's narrowest leads, its threat on the other mobs and healer pulls; "cleave" is each
//! damage spec's --rotation on one mob at a time against the best of its cleave rotations on a
//! packed three that don't fight back (the combat engine's own sim, on a plain normal mob),
//! judged on the pack falling faster, by under 10% (docs/class-design.md). A spec with no cleave
//! rotations has no cleave cell. A gear tier is a quality and how many item levels over the
//! character's typical gear it is. Only plain uncommon gear, the base line's own, is judged on
//! the curves; the other tiers are shown beside it. Every bot plays its spec's --rotation,
//! "full" by default, from its class's rotations file under --rotations-dir
//! (rotations/<name>.json beside the class), and one with none every ability it knows in its
//! class's order; the report says which ("plays"). The mob is the first by id of the world's
//! normal, hostile melee creatures at the level with plain health, damage and armor.
//! --scenarios runs a folder of scenarios with their own bands as well.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use clap::Parser;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use wanderdelve_combat::sim::{SimSetup, SimStrategy, simulate};
use wanderdelve_combat::sim_heals::{SimHealing, sim_heals, sim_max_health};
use wanderdelve_combat::typical::Typical;
use wanderdelve_rules::combat::{Build, Class, base_line};
use wanderdelve_rules::rotation::{self, CLEAVE, Rotation};
use wanderdelve_world::World;

use super::sweep::tier;
use super::{class_and_spec, numbers, print, put};
use crate::sim::{Layout, Member, Setup, WEIGHTS_SPREAD, load_once, many, read_scenarios, summarize, weigh};
use crate::table::Table;

#[derive(Parser, Debug)]
#[command(
    name = "wanderdelve-balance",
    about = "Runs combat's balance matrix and sets it against the design's curves"
)]
pub struct Args {
    /// The world whose classes and creatures to use, a folder or zip.
    #[arg(long, default_value = "")]
    world: String,
    /// Character levels.
    #[arg(long, default_value = "1,10,20,30,40,50,60")]
    levels: String,
    /// Gear tiers: a quality, and item levels over the character's typical, as uncommon+10.
    #[arg(long, default_value = "common,uncommon,uncommon+10,uncommon+25")]
    gear: String,
    /// Scenario kinds.
    #[arg(long, default_value = "solo,pull3,quest")]
    kinds: String,
    /// Sim runs for each cell.
    #[arg(long, default_value_t = 50)]
    runs: usize,
    /// The specializations that tank, as class/spec,class/spec, for the tank kind.
    #[arg(long, default_value = "")]
    tanks: String,
    /// The specializations that heal, as class/spec,class/spec, for the heals kind.
    #[arg(long, default_value = "")]
    healers: String,
    /// The tank, as class/spec, whose health the heals kind sizes heals against.
    #[arg(long, default_value = "")]
    heal_tank: String,
    /// The damage dealers, as class/spec,class/spec, two of each beside the tank in the threat
    /// kind.
    #[arg(long, default_value = "")]
    dealers: String,
    /// Sim runs for each stat in a weights cell.
    #[arg(long, default_value_t = 1000)]
    weight_runs: usize,
    /// Where the last run's results are kept, to diff against and to replace.
    #[arg(long, default_value = "tmp/balance/last.json")]
    last: PathBuf,
    /// A folder of scenarios with their own bands to run as well.
    #[arg(long)]
    scenarios: Option<PathBuf>,
    /// Where the classes' rotations files are, by class id, as stock-gameplay/rotations/knight.json, or
    /// "" for none.
    #[arg(long)]
    rotations_dir: Option<String>,
    /// The rotation each spec plays by, from its class's rotations file.
    #[arg(long, default_value = "full")]
    rotation: String,
    /// Report only the cells off their curves, and how many there are.
    #[arg(long)]
    off_only: bool,
}

/// One cell of the matrix as it came out.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Row {
    /// Kind, class/spec, level, gear.
    pub key: String,
    pub kind: String,
    /// The rotation its character played by, or "class order" with none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub plays: String,
    pub class: String,
    pub level: i64,
    pub gear: String,
    pub creature: String,
    pub time_to_kill: f64,
    pub health_lost: f64,
    pub deaths: f64,
    #[serde(rename = "killsPerMinute")]
    pub kills_per_m: f64,
    pub missed: Vec<String>,
    pub judged: bool,
    /// A tank cell's worst 5 s of damage taken and its average, as shares of most health.
    #[serde(rename = "worst5s")]
    pub worst_5s: f64,
    #[serde(rename = "mean5s")]
    pub mean_5s: f64,
    /// A weights cell's best secondary, how many times its worst it's worth, and whether its
    /// order is unclear at the runs it had.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub top: String,
    pub spread: f64,
    pub unclear: bool,
    /// A heals cell's numbers, a threat cell's margins, and a cleave cell's damage apart and
    /// packed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heals: Option<Heals>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub threat: Option<Margins>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cleave: Option<Cleaved>,
}

/// The most times its average 5 s a tank's worst 5 s may be, and how far apart the tanks' worst
/// 5 s may be, as a share of the least.
const TANK_SPIKINESS: f64 = 1.5;
const TANK_SPREAD: f64 = 0.15;

/// Runs balance on its arguments, the first being the command's name, writing to out and errs.
pub fn run(args: &[String], out: &mut dyn Write, errs: &mut dyn Write) -> Result<(), String> {
    let a = Args::try_parse_from(args).map_err(|e| e.to_string())?;
    if a.world.is_empty() {
        return Err("give a --world".into());
    }
    let w = load_once(Path::new(&a.world)).map_err(|e| format!("reading the world: {e}"))?;
    let dir = a.rotations_dir.clone().unwrap_or_else(rotations_dir);
    let mut book = Book::new(&dir, &a.rotation);
    let lvls = numbers(&a.levels).map_err(|e| format!("--levels: {e}"))?;
    let gear = a.gear.split(',').map(|g| Ok((g, tier(g)?)));
    let gear: Vec<(&str, Typical)> = gear
        .collect::<Result<_, String>>()
        .map_err(|e| format!("--gear: {e}"))?;
    let list = |s: &str| s.split(',').map(str::to_string).collect::<Vec<_>>();
    let (tanks, healers, dealers) = (list(&a.tanks), list(&a.healers), list(&a.dealers));
    let mut rows = Vec::new();
    let all = classes(&w);
    let total: usize = all.iter().map(|c| specs_of(c).len()).sum();
    let mut done = 0;
    for class in &all {
        for spec in specs_of(class) {
            // A line as each spec starts, to show how far along a long run is.
            done += 1;
            let name = format!("{}/{spec}", class.id);
            put(errs, &format!("{done} of {total}: {}\n", name.trim_matches('/')))?;
            for &level in &lvls {
                let creature = creature_for(&w, level);
                for (quality, typical) in &gear {
                    for kind in a.kinds.split(',') {
                        // Heals are sized and cleaves timed without one.
                        if creature.is_empty() && !matches!(kind, "heals" | "cleave") {
                            continue;
                        }
                        let n = if kind == "weights" { a.weight_runs } else { a.runs };
                        let c = Cell {
                            w: &w,
                            class,
                            spec: &spec,
                            level,
                            quality,
                            typical,
                            creature: &creature,
                            runs: n,
                        };
                        match kind {
                            "tank" if !tanks.contains(&name) => {}
                            "threat" => {
                                if tanks.contains(&name) {
                                    rows.push(c.threatened(&mut book, &dealers, &healers[0])?);
                                }
                            }
                            "cleave" => rows.extend(c.cleaved(&mut book)?),
                            "heals" => {
                                if healers.contains(&name) {
                                    rows.push(c.healed(&a.heal_tank)?);
                                }
                            }
                            _ => rows.push(c.cell(&mut book, kind)?),
                        }
                    }
                }
            }
        }
    }
    same_tops(&mut rows);
    tanks_apart(&mut rows);
    if let Some(dir) = &a.scenarios {
        for sc in read_scenarios(dir)? {
            let o = sc.run(1)?;
            rows.push(Row {
                key: format!("scenario {}", o.name),
                kind: "scenario".into(),
                class: o.name.clone(),
                judged: true,
                missed: o.missed.clone(),
                time_to_kill: o.summary.time_to_kill.median,
                health_lost: o.summary.health_lost.median,
                deaths: o.summary.member_deaths,
                kills_per_m: o.summary.kills_per_minute.median,
                ..Row::default()
            });
        }
    }
    let before = read_last(&a.last);
    report(out, &mut rows, &before, a.off_only)?;
    write_last(&a.last, &rows)
}

/// One cell of the matrix to sim.
struct Cell<'a> {
    w: &'a Arc<World>,
    class: &'a Arc<Class>,
    spec: &'a str,
    level: i64,
    quality: &'a str,
    typical: &'a Typical,
    creature: &'a str,
    runs: usize,
}

impl Cell<'_> {
    fn name(&self) -> String {
        if self.spec.is_empty() {
            self.class.id.clone()
        } else {
            format!("{}/{}", self.class.id, self.spec)
        }
    }

    fn row(&self, kind: &str) -> Row {
        Row {
            key: format!("{kind} {} {} {}", self.name(), self.level, self.quality),
            kind: kind.into(),
            class: self.name(),
            level: self.level,
            gear: self.quality.into(),
            creature: self.creature.into(),
            ..Row::default()
        }
    }

    fn setup(&self) -> Setup {
        Setup {
            class: self.class.id.clone(),
            level: self.level,
            specialization: self.spec.into(),
            typical: self.typical.clone(),
            creature: self.creature.into(),
            creature_level: self.level,
            distance: 30.0,
            ..Setup::new(self.w.clone())
        }
    }

    /// Sims one cell of the solo, pull3, quest, weights or tank kind.
    fn cell(&self, book: &mut Book, kind: &str) -> Result<Row, String> {
        let mut row = self.row(kind);
        let mut s = self.setup();
        if kind == "quest" {
            s.bot.insert("rest_below".into(), Value::from(0.6));
        }
        row.plays = book.give(&mut s, matches!(kind, "solo" | "quest"))?;
        match kind {
            "solo" => {}
            "pull3" => s.layout = Some(camp_of_three()),
            "quest" => {
                s.layout = Some(Layout {
                    kind: "row".into(),
                    count: 3,
                    spacing: 70.0,
                    ..Layout::default()
                });
                s.limit = 900.0;
            }
            "weights" => return weighed(row, &s, self.runs),
            "tank" => (s.classification, s.role) = ("elite".into(), "tank".into()),
            _ => {
                return Err(format!(
                    "there's no scenario kind {kind:?}: there are solo, pull3, quest, weights, tank, heals, threat and cleave"
                ));
            }
        }
        let all = many(&s, self.runs, 1).map_err(|e| format!("{}: {e}", row.key))?;
        let sum = summarize(&all);
        (row.time_to_kill, row.health_lost) = (sum.time_to_kill.median, sum.health_lost.median);
        (row.deaths, row.kills_per_m) = (sum.member_deaths, sum.kills_per_minute.median);
        (row.worst_5s, row.mean_5s) = (sum.worst_5s.median, sum.mean_in_5s.median);
        let target = base_line(self.level);
        row.judged = self.quality == "uncommon" && kind != "quest";
        if !row.judged {
            return Ok(row);
        }
        let mut band = |what: &str, v: f64, lo: f64, hi: f64| {
            if v < lo || v > hi {
                row.missed
                    .push(format!("{what} {v:.3}, outside {lo:.3} to {hi:.3}"));
            }
        };
        match kind {
            "solo" => {
                band(
                    "time to kill",
                    sum.time_to_kill.median,
                    0.7 * target.kill_time,
                    1.4 * target.kill_time,
                );
                let per = target.health_per_kill();
                band("health lost", sum.health_lost.median, 0.4 * per, 1.6 * per);
            }
            "pull3" => band("deaths", sum.member_deaths, 0.0, 0.5),
            "tank" if row.mean_5s > 0.0 && row.worst_5s > TANK_SPIKINESS * row.mean_5s => {
                row.missed.push(format!(
                    "worst 5 s {:.0}% is {:.2} times its average, over {TANK_SPIKINESS:.1}",
                    row.worst_5s * 100.0,
                    row.worst_5s / row.mean_5s
                ));
            }
            _ => {}
        }
        Ok(row)
    }

    /// Sizes a healer's heals at a level and gear tier against the tank's health in the same.
    fn healed(&self, tank: &str) -> Result<Row, String> {
        let mut row = self.row("heals");
        row.creature.clear();
        let (tank_class, tank_spec) = class_and_spec(self.w, tank);
        let Some(them) = self.w.classes.iter().find(|c| c.id == tank_class) else {
            return Err(format!(
                "give a --heal-tank the world has, as class/spec: not {tank:?}"
            ));
        };
        let setup = |class: &Arc<Class>, spec: &str| SimSetup {
            class: class.clone(),
            level: self.level,
            build: Build {
                specialization: spec.into(),
                ..Build::default()
            },
            typical: self.typical.clone(),
            ..SimSetup::default()
        };
        let tank_health = sim_max_health(&setup(them, &tank_spec));
        let got = sim_heals(&setup(self.class, self.spec), 1);
        let h = sized(&got, tank_health);
        row.judged = self.quality == "uncommon";
        if row.judged {
            row.missed = judge_heals(&h, self.level);
        }
        row.heals = Some(h);
        Ok(row)
    }

    /// A tank's threat at a level and gear tier.
    fn threatened(&self, book: &mut Book, dealers: &[String], healer: &str) -> Result<Row, String> {
        let mut row = self.row("threat");
        if dealers.first().is_none_or(|d| d.is_empty()) {
            return Err("the threat kind needs --dealers, as class/spec,class/spec".into());
        }
        let mut s = self.setup();
        s.role = "tank".into();
        s.layout = Some(camp_of_three());
        let member = |both: &str, role: &str| {
            let (class, specialization) = class_and_spec(self.w, both);
            Member {
                class,
                specialization,
                role: role.into(),
                ..Member::default()
            }
        };
        for d in dealers {
            s.group.push(member(d, "damage"));
            s.group.push(member(d, "damage"));
        }
        if !healer.is_empty() {
            s.group.push(member(healer, "healer"));
        }
        row.plays = book.give(&mut s, false)?;
        let runs = self.runs.max(THREAT_RUNS_EACH);
        let same = many(&s, runs, 1).map_err(|e| format!("{}: {e}", row.key))?;
        let ahead = many(&s.with_damage_gear(TIER_UP), runs, 1)
            .map_err(|e| format!("{}, a tier up: {e}", row.key))?;
        let (sum, up) = (summarize(&same), summarize(&ahead));
        (row.time_to_kill, row.health_lost) = (sum.time_to_kill.median, sum.health_lost.median);
        (row.deaths, row.kills_per_m) = (sum.member_deaths, sum.kills_per_minute.median);
        let m = Margins {
            lead: sum.main_lead.median,
            narrowest: sum.main_narrowest.median,
            opening: sum.opening_lead.median,
            others: sum.others_share.median,
            healer_pulls: sum.healer_pulls.median,
            up: up.main_narrowest.median,
            dealers: dealers.join(", "),
        };
        row.judged = self.quality == "uncommon";
        if row.judged {
            if sum.threat_runs == 0 {
                row.missed
                    .push("no threat sampled: no fight with the tank and a damage dealer".into());
            } else {
                if m.narrowest < PULLS_AT {
                    row.missed.push(format!(
                        "narrowest lead {:+.0}%, under {:+.0}%, so an equal-gear damage dealer pulls",
                        m.narrowest * 100.0,
                        PULLS_AT * 100.0
                    ));
                }
                if m.opening < PULLS_AT {
                    row.missed.push(format!(
                        "opening lead {:+.0}%, under {:+.0}%",
                        m.opening * 100.0,
                        PULLS_AT * 100.0
                    ));
                }
                if m.others < OTHERS_LOW || m.others > OTHERS_HIGH {
                    row.missed.push(format!(
                        "threat on the others {:.0}%, outside {:.0}% to {:.0}%",
                        m.others * 100.0,
                        OTHERS_LOW * 100.0,
                        OTHERS_HIGH * 100.0
                    ));
                }
                if !healer.is_empty() && m.healer_pulls > 0.0 {
                    row.missed
                        .push(format!("the healer pulls {:.1} a fight", m.healer_pulls));
                }
            }
        }
        row.threat = Some(m);
        Ok(row)
    }

    /// A cleave cell: the spec's single-target rotation on one mob at a time, against each of its
    /// cleave rotations on a packed three, the best of them judged. A spec with no cleave
    /// rotations, or no single-target one, has no cell.
    fn cleaved(&self, book: &mut Book) -> Result<Option<Row>, String> {
        let Some(single) = book.of(&self.class.id, self.spec)? else {
            return Ok(None);
        };
        let packers = book.for_job(&self.class.id, self.spec, CLEAVE)?;
        if packers.is_empty() {
            return Ok(None);
        }
        let mut row = self.row("cleave");
        row.plays = single.name.clone();
        let setup = SimSetup {
            class: self.class.clone(),
            level: self.level,
            build: self.class.allowed(
                &Build {
                    specialization: self.spec.into(),
                    ..Build::default()
                },
                self.level,
            ),
            typical: self.typical.clone(),
            ..SimSetup::default()
        };
        let mut c = Cleaved {
            single: single.name.clone(),
            single_dps: mean_dps(&setup, &single, 1, self.runs).map_err(|e| format!("{}: {e}", row.key))?,
            ..Cleaved::default()
        };
        for r in &packers {
            let dps = mean_dps(&setup, r, CLEAVE_PACK, self.runs).map_err(|e| format!("{}: {e}", row.key))?;
            if c.best.is_empty() || dps > c.best_dps {
                (c.best, c.best_dps) = (r.name.clone(), dps);
            }
        }
        if c.single_dps > 0.0 {
            c.gain = c.best_dps / c.single_dps - 1.0;
        }
        row.judged = self.quality == "uncommon";
        if row.judged {
            row.missed = judge_cleave(&c);
        }
        row.cleave = Some(c);
        Ok(Some(row))
    }
}

fn camp_of_three() -> Layout {
    Layout {
        kind: "camp".into(),
        count: 3,
        spacing: 8.0,
        packed: true,
        ..Layout::default()
    }
}

/// A weights cell: the stats weighed in the solo fight, judged on uncommon gear.
fn weighed(mut row: Row, s: &Setup, runs: usize) -> Result<Row, String> {
    let w = weigh(s, runs, 1, 0.0).map_err(|e| format!("{}: {e}", row.key))?;
    let (best, worst, ratio) = w.spread();
    // JSON has no infinity, for a worst worth nothing, so the last run's file keeps 999.
    (row.top, row.spread, row.unclear) = (best.clone(), ratio.min(999.0), w.unclear);
    row.judged = row.gear == "uncommon";
    if row.judged && ratio > WEIGHTS_SPREAD {
        row.missed.push(format!(
            "best secondary {best} is {ratio:.2} times worst {worst}, over {WEIGHTS_SPREAD:.1}"
        ));
    }
    Ok(row)
}

/// Marks the judged weights cells of a class whose specs, two or more at a level, all have the
/// same best secondary.
fn same_tops(rows: &mut [Row]) {
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, r) in rows.iter().enumerate() {
        if r.kind == "weights" && r.judged && !r.top.is_empty() {
            // A class's id can have a slash of its own.
            let class = r.class.rsplit_once('/').map_or(r.class.as_str(), |(c, _)| c);
            groups.entry(format!("{class} {}", r.level)).or_default().push(i);
        }
    }
    for idx in groups.values().filter(|idx| idx.len() >= 2) {
        let top = rows[idx[0]].top.clone();
        if idx.iter().all(|i| rows[*i].top == top) {
            for i in idx {
                rows[*i]
                    .missed
                    .push(format!("every spec's best secondary is {top}"));
            }
        }
    }
}

/// Marks the judged tank cells at a level and gear tier whose worst 5 s are more than
/// TANK_SPREAD over the least of them.
fn tanks_apart(rows: &mut [Row]) {
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, r) in rows.iter().enumerate() {
        if r.kind == "tank" && r.judged && r.worst_5s > 0.0 {
            groups
                .entry(format!("{} {}", r.level, r.gear))
                .or_default()
                .push(i);
        }
    }
    for idx in groups.values() {
        let least = idx
            .iter()
            .map(|i| rows[*i].worst_5s)
            .fold(f64::INFINITY, f64::min);
        for i in idx {
            let over = rows[*i].worst_5s / least - 1.0;
            if over > TANK_SPREAD {
                rows[*i]
                    .missed
                    .push(format!("worst 5 s {:.0}% over the least tank's", over * 100.0));
            }
        }
    }
}

/// Where the stock classes' rotations are.
pub(super) fn rotations_dir() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data")
        .to_string_lossy()
        .into_owned()
}

/// The world's own classes and the stock ones it has, not items'.
pub(super) fn classes(w: &World) -> Vec<Arc<Class>> {
    w.classes
        .iter()
        .filter(|c| !c.id.starts_with("item") && !c.id.contains("items/"))
        .cloned()
        .collect()
}

/// A class's specializations, or just none.
fn specs_of(c: &Class) -> Vec<String> {
    if c.specializations.is_empty() {
        return vec![String::new()];
    }
    c.specializations.iter().map(|s| s.id.clone()).collect()
}

/// A normal, hostile melee creature that comes at a level, with plain numbers, the first by id,
/// or else the first without plain numbers.
pub fn creature_for(w: &World, level: i64) -> String {
    let plain = |v: f64| v == 0.0 || v == 1.0;
    let mut fallback = String::new();
    for c in &w.creatures {
        if c.reaction != "hostile" || (!c.classification.is_empty() && c.classification != "normal") {
            continue;
        }
        if c.levels
            .as_ref()
            .is_some_and(|l| level < l.0[0] || level > l.0[1])
        {
            continue;
        }
        if !c.tags.iter().any(|t| t == "melee") {
            continue;
        }
        if plain(c.health) && plain(c.damage) && plain(c.armor) {
            return c.id.clone();
        }
        if fallback.is_empty() {
            fallback = c.id.clone();
        }
    }
    fallback
}

fn report(
    out: &mut dyn Write,
    rows: &mut [Row],
    before: &BTreeMap<String, Row>,
    off_only: bool,
) -> Result<(), String> {
    rows.sort_by_key(|r| std::cmp::Reverse(r.missed.len()));
    let failed = rows.iter().filter(|r| !r.missed.is_empty()).count();
    put(
        out,
        &format!("{} cells, {failed} off their curves\n\n", rows.len()),
    )?;
    let mut t = Table::left();
    t.row([
        "",
        "kind",
        "class",
        "plays",
        "level",
        "gear",
        "mob",
        "ttk",
        "lost",
        "deaths",
        "kills/min",
        "stats or spikes",
        "since last",
    ]);
    for r in rows.iter() {
        if off_only && r.missed.is_empty() {
            continue;
        }
        let verdict = if !r.missed.is_empty() {
            format!("OFF: {}", r.missed.join("; "))
        } else if !r.judged {
            "-".into()
        } else {
            "ok".into()
        };
        let was = before.get(&r.key);
        let mut moved = match was {
            Some(was) if r.kind == "weights" => format!("spread {}", change(was.spread, r.spread)),
            Some(was) => format!(
                "ttk {}, lost {}",
                change(was.time_to_kill, r.time_to_kill),
                change(was.health_lost, r.health_lost)
            ),
            None => "new".into(),
        };
        let mut top = "-".to_string();
        if r.kind == "tank" {
            top = format!(
                "worst 5 s {:.0}%, {:.2}x average",
                r.worst_5s * 100.0,
                r.worst_5s / r.mean_5s.max(1e-9)
            );
        }
        if let Some(m) = &r.threat {
            top = m.to_string();
            if let Some(w) = was.and_then(|w| w.threat.as_ref()) {
                moved = format!(
                    "narrowest {:+.0}% was {:+.0}%",
                    m.narrowest * 100.0,
                    w.narrowest * 100.0
                );
            }
        }
        if let Some(c) = &r.cleave {
            top = c.to_string();
            if let Some(w) = was.and_then(|w| w.cleave.as_ref()) {
                moved = format!("gain {:+.1}% was {:+.1}%", c.gain * 100.0, w.gain * 100.0);
            }
        }
        if let Some(h) = &r.heals {
            top = h.to_string();
            if let Some(w) = was.and_then(|w| w.heals.as_ref()) {
                moved = format!(
                    "main {}, bar {}",
                    change(w.main_share, h.main_share),
                    change(w.bar, h.bar)
                );
            }
        }
        if !r.top.is_empty() {
            top = format!("{}, {:.2}x worst", r.top.trim_end_matches("Rating"), r.spread);
            if r.unclear {
                top += " (unclear)";
            }
        }
        t.row([
            verdict,
            r.kind.clone(),
            r.class.clone(),
            if r.plays.is_empty() {
                "-".into()
            } else {
                r.plays.clone()
            },
            r.level.to_string(),
            r.gear.clone(),
            r.creature.trim_start_matches("stock-gameplay:").to_string(),
            format!("{:.1}", r.time_to_kill),
            format!("{:.0}%", r.health_lost * 100.0),
            format!("{:.0}%", r.deaths * 100.0),
            format!("{:.2}", r.kills_per_m),
            top,
            moved,
        ]);
    }
    print(&t, out)
}

fn change(was: f64, now: f64) -> String {
    if was == 0.0 {
        return "-".into();
    }
    let d = (now - was) / was * 100.0;
    if d.abs() < 0.5 {
        "same".into()
    } else {
        format!("{d:+.0}%")
    }
}

fn read_last(path: &Path) -> BTreeMap<String, Row> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return BTreeMap::new();
    };
    let rows: Vec<Row> = serde_json::from_str(&text).unwrap_or_default();
    rows.into_iter().map(|r| (r.key.clone(), r)).collect()
}

fn write_last(path: &Path, rows: &[Row]) -> Result<(), String> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let text = serde_json::to_string_pretty(rows).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The classes' rotations the sim's bots play by: each class's rotations file under dir, by its
/// id, as stock-gameplay/rotations/knight.json for stock-gameplay:warrior, and in it each spec's rotation called
/// name. A class or spec with none plays as the bot does on its own, every ability it knows in
/// its class's order.
pub(super) struct Book {
    dir: String,
    name: String,
    /// By class id, None for a class with no file.
    files: BTreeMap<String, Option<(PathBuf, rotation::File)>>,
}

impl Book {
    pub(super) fn new(dir: &str, name: &str) -> Book {
        Book {
            dir: dir.into(),
            name: name.into(),
            files: BTreeMap::new(),
        }
    }

    /// Where a class's rotations file is under dir: rotations/<name>.json beside it, out of the
    /// way of the classes themselves.
    fn path(&self, class: &str) -> PathBuf {
        let (place, base) = class.rsplit_once(['/', ':']).unwrap_or(("", class));
        Path::new(&self.dir)
            .join(place)
            .join("rotations")
            .join(format!("{base}.json"))
    }

    /// The class's rotations file and where it is, or None when it has none.
    pub(super) fn file(&mut self, class: &str) -> Result<Option<&(PathBuf, rotation::File)>, String> {
        if self.dir.is_empty() {
            return Ok(None);
        }
        if !self.files.contains_key(class) {
            let path = self.path(class);
            let file = if path.exists() {
                Some((path.clone(), rotation::read(&path).map_err(|e| e.to_string())?))
            } else {
                None
            };
            self.files.insert(class.to_string(), file);
        }
        Ok(self.files.get(class).and_then(Option::as_ref))
    }

    /// The class's spec's rotation, or None.
    fn of(&mut self, class: &str, spec: &str) -> Result<Option<Rotation>, String> {
        let name = self.name.clone();
        Ok(self.file(class)?.and_then(|(_, f)| f.named(spec, &name).cloned()))
    }

    /// The class's spec's rotations for a job, none when it has no file.
    pub(super) fn for_job(&mut self, class: &str, spec: &str, job: &str) -> Result<Vec<Rotation>, String> {
        Ok(self
            .file(class)?
            .map(|(_, f)| f.for_job(spec, job).into_iter().cloned().collect())
            .unwrap_or_default())
    }

    /// Has the setup's character and each of its group play by their rotations, saying which
    /// rotation its own character plays, or that it plays in class order. Fighting `alone`, its own
    /// character plays its spec's solo rotation when it has one, as a healer questing does.
    fn give(&mut self, s: &mut Setup, alone: bool) -> Result<String, String> {
        let mut with = |bot: &mut wanderdelve_bots::Config,
                        class: &str,
                        spec: &str,
                        alone: bool|
         -> Result<String, String> {
            let name = self.name.clone();
            let Some((path, f)) = self.file(class)? else {
                return Ok(String::new());
            };
            let solo = alone
                .then(|| f.for_job(spec, rotation::SOLO).into_iter().next())
                .flatten();
            let Some(r) = solo.or_else(|| f.named(spec, &name)) else {
                return Ok(String::new());
            };
            bot.insert("rotation".into(), Value::from(r.name.clone()));
            bot.insert(
                "rotations".into(),
                Value::from(path.to_string_lossy().into_owned()),
            );
            Ok(r.name.clone())
        };
        let mine = with(&mut s.bot, &s.class.clone(), &s.specialization.clone(), alone)?;
        for m in &mut s.group {
            with(&mut m.bot, &m.class.clone(), &m.specialization.clone(), false)?;
        }
        Ok(if mine.is_empty() {
            "class order".into()
        } else {
            mine
        })
    }
}

/// A healer's numbers against docs/balance.md's heal targets: the heals' names; the main heal as
/// a share of the tank's health, the quick heal's as a share of the main's, and its resource per
/// point healed over the main's; the bar spent on main heals, counting what comes back as it
/// casts, in times the tank's health, the seconds that takes, and the seconds an empty bar takes
/// to fill.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Heals {
    pub main: String,
    pub quick: String,
    pub main_share: f64,
    pub quick_share: f64,
    pub quick_cost: f64,
    pub bar: f64,
    pub empty_in: f64,
    pub refill: f64,
    pub tank_health: f64,
    pub main_heal: f64,
    /// The bar is mana, which the bar's targets are for: another, like energy, is shown but not
    /// judged on them.
    pub mana: bool,
}

impl std::fmt::Display for Heals {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let quick = if self.quick.is_empty() {
            "no quick heal".to_string()
        } else {
            format!(
                "quick {} {:.2}x main at {:.2}x cost a point",
                self.quick, self.quick_share, self.quick_cost
            )
        };
        let bar = if self.mana { "bar" } else { "bar (not mana)" };
        write!(
            f,
            "main {} {:.0}% of tank, {quick}, {bar} {:.1}x in {:.0} s, refills in {:.0} s",
            self.main,
            self.main_share * 100.0,
            self.bar,
            self.empty_in,
            self.refill
        )
    }
}

/// The heal targets (docs/balance.md).
const MAIN_BEFORE_20: f64 = 0.30;
const MAIN_FROM_20: f64 = 0.40;
const MAIN_LEEWAY: f64 = 1.0 / 3.0; // either way
const QUICK_SHARE: f64 = 0.5;
const QUICK_COST: f64 = 1.25;
const BAR_TIMES: f64 = 3.5;
const BAR_SECONDS: f64 = 30.0;
const REFILL_SECONDS: f64 = 50.0;

/// Picks the main and quick heals and works out the bar.
fn sized(got: &SimHealing, tank_health: f64) -> Heals {
    let mut h = Heals {
        tank_health,
        mana: got.kind == "mana",
        ..Heals::default()
    };
    let (mut main, mut quick) = (None, None);
    for heal in &got.heals {
        if heal.base_cast >= 2.5 && heal.base_cast <= 3.0 {
            if main.is_none_or(|m: &wanderdelve_combat::sim_heals::SimHeal| heal.average > m.average) {
                main = Some(heal);
            }
        } else if heal.base_cast == 1.5
            && quick.is_none_or(|q: &wanderdelve_combat::sim_heals::SimHeal| heal.average > q.average)
        {
            quick = Some(heal);
        }
    }
    if got.regen > 0.0 {
        h.refill = got.max / got.regen;
    }
    let Some(main) = main.filter(|m| m.average > 0.0 && tank_health > 0.0) else {
        return h;
    };
    (h.main, h.main_heal, h.main_share) = (main.name.clone(), main.average, main.average / tank_health);
    if let Some(quick) = quick.filter(|q| q.average > 0.0) {
        (h.quick, h.quick_share) = (quick.name.clone(), quick.average / main.average);
        if main.cost > 0.0 {
            h.quick_cost = (quick.cost / quick.average) / (main.cost / main.average);
        }
    }
    // Casting main heals without a break: each cast costs its cost less what comes back as it
    // casts.
    let net = main.cost - got.regen * main.cast_time;
    if net > 0.0 {
        let casts = got.max / net;
        (h.bar, h.empty_in) = (casts * main.average / tank_health, casts * main.cast_time);
    }
    h
}

/// Which heal targets a healer misses.
fn judge_heals(h: &Heals, level: i64) -> Vec<String> {
    if h.main.is_empty() {
        return vec!["no main heal: none cast in 2.5 to 3 s".into()];
    }
    let mut missed = Vec::new();
    let main = if level < 20 { MAIN_BEFORE_20 } else { MAIN_FROM_20 };
    band(&mut missed, "main heal share", h.main_share, main, MAIN_LEEWAY);
    if h.quick.is_empty() {
        missed.push("no quick heal: none cast in 1.5 s".into());
    } else {
        band(
            &mut missed,
            "quick heal over main",
            h.quick_share,
            QUICK_SHARE,
            0.3,
        );
        if h.quick_cost > 0.0 {
            band(
                &mut missed,
                "quick heal cost a point over main's",
                h.quick_cost,
                QUICK_COST,
                0.2,
            );
        }
    }
    if !h.mana {
        return missed;
    }
    if h.bar == 0.0 {
        missed.push("the bar never empties on main heals".into());
    } else {
        band(&mut missed, "bar in tank healths", h.bar, BAR_TIMES, 0.25);
        band(&mut missed, "seconds to empty", h.empty_in, BAR_SECONDS, 0.33);
    }
    band(&mut missed, "seconds to refill", h.refill, REFILL_SECONDS, 0.2);
    missed
}

/// Says when v is outside want, leeway either way.
fn band(missed: &mut Vec<String>, what: &str, v: f64, want: f64, leeway: f64) {
    let (lo, hi) = (want * (1.0 - leeway), want * (1.0 + leeway));
    if v < lo || v > hi {
        missed.push(format!("{what} {v:.3}, outside {lo:.3} to {hi:.3}"));
    }
}

/// A cleave cell's numbers: the damage a second of the spec's single-target rotation on mobs
/// apart, one at a time, and of its best cleave rotation on a packed three that don't fight
/// back, and how much faster the pack falls (gain, a share).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Cleaved {
    pub single: String,
    pub best: String,
    #[serde(rename = "singleDPS")]
    pub single_dps: f64,
    #[serde(rename = "bestDPS")]
    pub best_dps: f64,
    pub gain: f64,
}

impl std::fmt::Display for Cleaved {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} on 3 {:+.1}% over {} apart ({:.0} to {:.0} a second)",
            self.best,
            self.gain * 100.0,
            self.single,
            self.single_dps,
            self.best_dps
        )
    }
}

/// How much faster cleave may make a pack of 3 fall than single-target play, the pack it's
/// judged on (docs/class-design.md: it beats single-target on 3, by under 10%), and each fight's
/// length.
pub(super) const CLEAVE_MOST: f64 = 0.10;
const CLEAVE_PACK: i64 = 3;
const CLEAVE_SECONDS: f64 = 120.0;

/// What a cleave cell misses: cleave must beat single-target on the pack, by under CLEAVE_MOST.
fn judge_cleave(c: &Cleaved) -> Vec<String> {
    if c.gain <= 0.0 {
        return vec![format!(
            "cleave on {CLEAVE_PACK} {:+.1}%, not over single-target",
            c.gain * 100.0
        )];
    }
    if c.gain >= CLEAVE_MOST {
        return vec![format!(
            "cleave on {CLEAVE_PACK} {:+.1}%, {:.0}% or more",
            c.gain * 100.0,
            CLEAVE_MOST * 100.0
        )];
    }
    Vec::new()
}

/// A rotation's mean damage a second over runs fights of a pack of n, side by side.
fn mean_dps(setup: &SimSetup, r: &Rotation, n: i64, runs: usize) -> Result<f64, String> {
    let setup = SimSetup {
        pack: n,
        ..setup.clone()
    };
    let strategy = SimStrategy {
        name: r.name.clone(),
        rotation: Some(r.clone()),
        ..SimStrategy::default()
    };
    let results: Vec<(f64, String)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..runs)
            .map(|run| {
                let (setup, strategy) = (&setup, &strategy);
                scope.spawn(move || {
                    let res = simulate(setup, strategy, CLEAVE_SECONDS, (run as u64 + 1) * 7919);
                    (res.dps(), res.rotation_err)
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or((0.0, "a run failed".into())))
            .collect()
    });
    if let Some((_, problem)) = results.iter().find(|(_, p)| !p.is_empty()) {
        return Err(format!("{}: {problem}", r.name));
    }
    Ok(results.iter().map(|(d, _)| d).sum::<f64>() / runs.max(1) as f64)
}

/// Threat margins, by docs/class-design.md's threat rules: a tank with two of each damage dealer
/// and the first healer against a packed three, in the same gear and with the damage dealers a
/// tier up. Mobs switch at 110% from melee, so in equal gear the tank's narrowest lead on the
/// main target, and its narrowest in the opening, stay above 1/1.1 - 1; its threat on the other
/// mobs is 15% to 80% of a damage dealer's on the main one; and the healer pulls none. up is the
/// main target's narrowest lead with the damage dealers TIER_UP item levels ahead.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Margins {
    pub lead: f64,
    pub narrowest: f64,
    pub opening: f64,
    pub others: f64,
    pub healer_pulls: f64,
    pub up: f64,
    pub dealers: String,
}

/// The lead under which a melee damage dealer takes the mob.
const PULLS_AT: f64 = 1.0 / 1.1 - 1.0;
const OTHERS_LOW: f64 = 0.15;
const OTHERS_HIGH: f64 = 0.8;
/// Item levels a gear tier steps, and the runs a threat cell needs at least.
const TIER_UP: i64 = 25;
const THREAT_RUNS_EACH: usize = 3;

impl std::fmt::Display for Margins {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "with {}: lead {:+.0}%, narrowest {:+.0}%, opening {:+.0}%, others {:.0}%, healer pulls {:.1}; a tier up, narrowest {:+.0}%",
            self.dealers,
            self.lead * 100.0,
            self.narrowest * 100.0,
            self.opening * 100.0,
            self.others * 100.0,
            self.healer_pulls,
            self.up * 100.0
        )
    }
}

#[cfg(test)]
#[path = "balance_tests.rs"]
mod tests;

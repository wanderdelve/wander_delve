//! sweep ranks each damage specialization's rotations, a port of the Go server's cmd/sweep: every
//! rotation in every gear focus, at each level and gear tier, simmed many times against a long
//! fight on a normal mob of its level that never dies or fights back (the combat engine's own
//! sim). It also fights packs of the mob, ranking the damage, cleave and aoe rotations together on
//! each. It writes a page for each class, <class>-sims.md, with the rankings, the area checks and
//! each rotation's best focus. `.agents/class-sweeps.md` says how to read one. It's slow, for
//! after a balance change, and never part of a normal test run. Usage:
//!
//!     wanderdelve-sweep --world WORLD [--only druid,monk/artist] [--levels 10,20,30,40,50,60]
//!         [--gear worn,uncommon,uncommon+10,uncommon+25] [--packs 1,2,3,5] [--runs 20]
//!         [--seconds 120] [--jobs 12] [--rotations-dir data] [--out tmp/sweep]
//!         [--cache tmp/sweep/cache] [--fresh]
//!
//! Only specializations whose role is "damage" are swept, and of their rotations those for damage,
//! cleave and aoe. A lone mob is fought by the damage rotations, a pack by those and the cleave
//! ones, and from 3 by the aoe ones too. Packs are fought in the first gear tier only, to keep the
//! cost down. Each cell's runs are kept in --cache by everything that goes into them, this program
//! too, so a rerun sims only what changed.

mod page;

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use clap::Parser;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use wanderdelve_combat::sim::{SimClass, SimSetup, SimStrategy, run_seed, simulate};
use wanderdelve_combat::typical::Typical;
use wanderdelve_rules::combat::{Build, Class};
use wanderdelve_rules::rotation::{AOE, CLEAVE, DAMAGE, Focus, Rotation};

use super::balance::{Book, classes};
use super::{numbers, put};
use crate::sim::load_once;

#[derive(Parser, Debug)]
#[command(
    name = "wanderdelve-sweep",
    about = "Ranks each damage specialization's rotations, and writes a page for each class"
)]
pub struct Args {
    /// The world whose classes to sweep, a folder or zip.
    #[arg(long)]
    world: PathBuf,
    /// The classes or class/specs to sweep, as druid,monk/artist: every damage one when empty.
    #[arg(long, default_value = "")]
    only: String,
    /// Character levels.
    #[arg(long, default_value = "10,20,30,40,50,60")]
    levels: String,
    /// Gear tiers: worn, the gear a character of the level really wears, or a whole set of a
    /// quality and item levels over the character's typical, as uncommon+10.
    #[arg(long, default_value = "worn,uncommon,uncommon+10,uncommon+25")]
    gear: String,
    /// Pack sizes to fight, 1 being a lone mob.
    #[arg(long, default_value = "1,2,3,5")]
    packs: String,
    /// Sim runs for each cell.
    #[arg(long, default_value_t = 20)]
    runs: usize,
    /// How long each fight lasts, in seconds.
    #[arg(long, default_value_t = 120.0)]
    seconds: f64,
    /// How many sims run at once: one a core when left out.
    #[arg(long)]
    jobs: Option<usize>,
    /// Where the classes' rotations are, as rotations/<name>.json beside the class: this repo's
    /// data when left out.
    #[arg(long)]
    rotations_dir: Option<String>,
    /// Where the pages are written, as <class>-sims.md.
    #[arg(long, default_value = "tmp/sweep")]
    out: PathBuf,
    /// Where cells' runs are kept between sweeps.
    #[arg(long, default_value = "tmp/sweep/cache")]
    cache: PathBuf,
    /// Sims every cell again, not only those whose inputs changed.
    #[arg(long)]
    fresh: bool,
}

/// One rotation in one focus at one level and gear tier, as its runs came out.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Cell {
    rotation: String,
    focus: String,
    level: i64,
    gear: String,
    /// How many mobs it fought.
    pack: i64,
    mean: f64,
    /// The mean's standard error: the runs' spread over the root of how many there are.
    error: f64,
}

/// A swept specialization and its cells.
struct Spec {
    id: String,
    name: String,
    /// Its damage, cleave and aoe rotations, in that order.
    rotations: Vec<Rotation>,
    focuses: Vec<Focus>,
    cells: Vec<Cell>,
}

/// A class's swept specializations.
struct Sweep {
    class: Arc<Class>,
    specs: Vec<Spec>,
}

/// What a sweep was run on, as its pages say.
struct Grid {
    levels: Vec<i64>,
    gear: Vec<String>,
    packs: Vec<i64>,
    runs: usize,
    seconds: f64,
    jobs: usize,
    commit: String,
    date: String,
    /// Stands for the code the cells came from.
    code: String,
}

/// Where a cell is fought.
#[derive(Clone, Debug, PartialEq)]
struct Place {
    pack: i64,
    level: i64,
    gear: String,
}

/// A cell still to sim: where it goes in the spec's cells, its cache key, its focus and place.
struct Todo<'a> {
    at: usize,
    key: String,
    focus: &'a Focus,
    place: Place,
}

/// Runs the tool on its arguments.
pub fn run(args: &[String], out: &mut dyn Write, errs: &mut dyn Write) -> Result<(), String> {
    let a = Args::try_parse_from(args).map_err(|e| e.to_string())?;
    let list = |flag: &str, given: &str| match numbers(given) {
        Ok(n) if n.is_empty() => Err(format!("{flag}: give one or more")),
        n => n.map_err(|e| format!("{flag}: {e}")),
    };
    let grid = Grid {
        levels: list("--levels", &a.levels)?,
        gear: a.gear.split(',').map(str::to_string).collect(),
        packs: list("--packs", &a.packs)?,
        runs: a.runs,
        seconds: a.seconds,
        jobs: a
            .jobs
            .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, usize::from)),
        commit: commit(),
        date: wanderdelve_server::stamps::now()[..10].to_string(),
        code: code()?,
    };
    for g in &grid.gear {
        tier(g).map_err(|e| format!("--gear: {e}"))?;
    }
    if grid.jobs < 1 {
        return Err("--jobs needs at least 1".into());
    }
    if grid.runs < 2 || !(grid.seconds > 0.0 && grid.seconds.is_finite()) {
        return Err("--runs needs at least 2 and --seconds more than 0, for a spread".into());
    }
    let w = load_once(&a.world).map_err(|e| format!("reading the world: {e}"))?;
    let dir = a.rotations_dir.unwrap_or_else(super::balance::rotations_dir);
    let mut sweeps = load(&classes(&w), &mut Book::new(&dir, ""), &a.only)?;
    if sweeps.is_empty() {
        return Err("no class in the world has a damage specialization with rotations to sweep".into());
    }
    let cells = |s: &Spec| -> usize {
        let places = |r| places_of(r, &grid).len();
        s.focuses.len() * s.rotations.iter().map(places).sum::<usize>()
    };
    let total: usize = sweeps.iter().flat_map(|s| &s.specs).map(cells).sum();
    let (mut done, mut simmed) = (0, 0);
    // A page is named by its class's short id, or the whole of it where two share that.
    let short = |id: &str| id.rsplit(['/', ':']).next().unwrap_or_default().to_string();
    let whole = |id: &str| id.replace(['/', ':'], "-");
    let shorts: Vec<String> = sweeps.iter().map(|s| short(&s.class.id)).collect();
    for sweep in &mut sweeps {
        let file = a.cache.join(format!("{}.json", whole(&sweep.class.id)));
        let mut cache = if a.fresh {
            BTreeMap::new()
        } else {
            read_cache(&file)
        };
        for s in &mut sweep.specs {
            for r in s.rotations.clone() {
                let places = places_of(&r, &grid);
                if places.is_empty() {
                    continue;
                }
                // A line as each rotation starts, to show how far along a long run is.
                let name = format!("{}/{} {}", sweep.class.id, s.id, r.name);
                put(errs, &format!("{done} of {total} cells: {name}\n"))?;
                let mut todo = Vec::new();
                for focus in &s.focuses {
                    for place in &places {
                        let key = key(&sweep.class, &s.id, &r, focus, place, &grid);
                        // Kept by what the focus weighs, whatever it was called then.
                        let kept = cache.get(&key).cloned().map(|cell| Cell {
                            focus: focus.name.clone(),
                            ..cell
                        });
                        if kept.is_none() {
                            let (at, place) = (s.cells.len(), place.clone());
                            todo.push(Todo {
                                at,
                                key,
                                focus,
                                place,
                            });
                        }
                        s.cells.push(kept.unwrap_or_default());
                        done += 1;
                    }
                }
                let fought =
                    fight(&sweep.class, &s.id, &r, &todo, &grid).map_err(|e| format!("{name}: {e}"))?;
                simmed += todo.len();
                for (t, cell) in todo.into_iter().zip(fought) {
                    cache.insert(t.key, cell.clone());
                    s.cells[t.at] = cell;
                }
                // Kept as each rotation's done, so a stopped sweep picks up where it was.
                write(&file, &serde_json::to_string(&cache).map_err(|e| e.to_string())?)?;
            }
        }
        let name = short(&sweep.class.id);
        let name = match shorts.iter().filter(|s| **s == name).count() {
            1 => name,
            _ => whole(&sweep.class.id),
        };
        let page = a.out.join(format!("{name}-sims.md"));
        write(&page, &page::render(sweep, &grid))?;
        put(out, &format!("wrote {}\n", page.display()))?;
    }
    let kept = done - simmed;
    put(
        out,
        &format!(
            "{done} cells, {simmed} simmed, {kept} from {}\n",
            a.cache.display()
        ),
    )
}

/// The damage specializations of `classes` with rotations, those `only` names or all of them when
/// it's empty. A name that picks nothing is refused.
fn load(classes: &[Arc<Class>], book: &mut Book, only: &str) -> Result<Vec<Sweep>, String> {
    let wanted: Vec<&str> = only.split(',').map(str::trim).filter(|w| !w.is_empty()).collect();
    let mut found = vec![false; wanted.len()];
    let mut out = Vec::new();
    for class in classes {
        let short = class.id.rsplit(['/', ':']).next().unwrap_or_default();
        let mut specs = Vec::new();
        for spec in class.specializations.iter().filter(|s| s.role == DAMAGE) {
            let names = [&class.id, short].map(|c| [c.to_string(), format!("{c}/{}", spec.id)]);
            let mut picked = wanted.is_empty();
            for (w, found) in wanted.iter().zip(&mut found) {
                if names.iter().flatten().any(|n| n == w) {
                    (picked, *found) = (true, true);
                }
            }
            let rotations = if picked {
                rotations_of(class, &spec.id, book)?
            } else {
                Vec::new()
            };
            if rotations.is_empty() {
                continue;
            }
            let mut focuses: Vec<Focus> = match book.file(&class.id)? {
                Some((_, f)) => f.focuses_of(&spec.id).into_iter().cloned().collect(),
                None => Vec::new(),
            };
            if focuses.is_empty() {
                focuses.push(Focus {
                    name: "even".into(),
                    about: "crit and haste alike, typical gear's own".into(),
                    ..Focus::default()
                });
            }
            specs.push(Spec {
                id: spec.id.clone(),
                name: if spec.name.is_empty() {
                    spec.id.clone()
                } else {
                    spec.name.clone()
                },
                rotations,
                focuses,
                cells: Vec::new(),
            });
        }
        if !specs.is_empty() {
            let class = class.clone();
            out.push(Sweep { class, specs });
        }
    }
    match found.iter().position(|f| !f) {
        Some(k) => Err(format!(
            "--only: the world has no damage specialization for {:?}",
            wanted[k]
        )),
        None => Ok(out),
    }
}

/// A specialization's damage, cleave and aoe rotations, or none when none is for damage.
fn rotations_of(class: &Class, spec: &str, book: &mut Book) -> Result<Vec<Rotation>, String> {
    if let Some((path, f)) = book.file(&class.id)? {
        let problems = f.check(&SimClass(class));
        if !problems.is_empty() {
            let problems = problems.join("\n  ");
            return Err(format!("{} doesn't fit the class:\n  {problems}", path.display()));
        }
    }
    let mut out = book.for_job(&class.id, spec, DAMAGE)?;
    if !out.is_empty() {
        out.extend(book.for_job(&class.id, spec, CLEAVE)?);
        out.extend(book.for_job(&class.id, spec, AOE)?);
    }
    Ok(out)
}

/// A gear tier's typical gear.
pub(super) fn tier(g: &str) -> Result<Typical, String> {
    if g == "worn" {
        return Ok(Typical::default());
    }
    let (quality, over) = g.split_once('+').unwrap_or((g, "0"));
    match over.parse::<u32>() {
        Ok(levels) if ["common", "uncommon", "rare", "epic"].contains(&quality) => Ok(Typical {
            quality: quality.into(),
            levels: levels.into(),
            ..Typical::default()
        }),
        _ => Err(format!(
            "{g:?} isn't worn or a quality, as uncommon or uncommon+10"
        )),
    }
}

/// Whether a rotation fights a pack of `n`: damage ones every pack, cleave ones 2 or more, and aoe
/// ones 3 or more, where they're meant to lose to single-target.
fn plays(r: &Rotation, n: i64) -> bool {
    match r.r#for.as_str() {
        CLEAVE => n >= 2,
        AOE => n >= 3,
        _ => true,
    }
}

/// Where a rotation is fought, in each focus: every level in every tier on a lone mob, and every
/// level in the first tier on each pack it plays.
fn places_of(r: &Rotation, grid: &Grid) -> Vec<Place> {
    let mut out = Vec::new();
    for &pack in grid.packs.iter().filter(|n| plays(r, **n)) {
        let tiers = if pack == 1 { grid.gear.len() } else { 1 };
        for &level in &grid.levels {
            out.extend(grid.gear[..tiers].iter().map(|g| Place {
                pack,
                level,
                gear: g.clone(),
            }));
        }
    }
    out
}

/// Sims every run of each of a rotation's cells, `grid.jobs` at a time, giving the cells in order.
fn fight(
    class: &Arc<Class>,
    spec: &str,
    r: &Rotation,
    todo: &[Todo],
    grid: &Grid,
) -> Result<Vec<Cell>, String> {
    let build = Build {
        specialization: spec.into(),
        ..Build::default()
    };
    let mut setups = Vec::new();
    for t in todo {
        setups.push(SimSetup {
            class: class.clone(),
            level: t.place.level,
            build: class.allowed(&build, t.place.level),
            typical: Typical {
                focus: t.focus.weights.clone(),
                ..tier(&t.place.gear)?
            },
            pack: t.place.pack,
            ..SimSetup::default()
        });
    }
    let strategy = SimStrategy {
        name: r.name.clone(),
        rotation: Some(r.clone()),
        ..SimStrategy::default()
    };
    let next = AtomicUsize::new(0);
    // Each thread takes the next run of any cell till there are none.
    let work = || -> Result<Vec<(usize, f64)>, String> {
        let mut out = Vec::new();
        loop {
            let k = next.fetch_add(1, Ordering::Relaxed);
            if k >= todo.len() * grid.runs {
                return Ok(out);
            }
            let seed = run_seed((k % grid.runs) as u64, grid.seconds);
            let fought = simulate(&setups[k / grid.runs], &strategy, grid.seconds, seed);
            if !fought.rotation_err.is_empty() {
                next.store(usize::MAX / 2, Ordering::Relaxed); // the rest needn't run
                return Err(fought.rotation_err);
            }
            out.push((k, fought.dps()));
        }
    };
    let threads: Vec<_> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..grid.jobs).map(|_| scope.spawn(work)).collect();
        threads.into_iter().map(|t| t.join()).collect()
    });
    let mut dps = vec![0.0; todo.len() * grid.runs];
    for ran in threads {
        for (k, v) in ran.map_err(|_| "a run failed")?? {
            dps[k] = v;
        }
    }
    let cells = todo.iter().zip(dps.chunks(grid.runs)).map(|(t, dps)| {
        let (mean, error) = mean_and_error(dps);
        Cell {
            rotation: r.name.clone(),
            focus: t.focus.name.clone(),
            level: t.place.level,
            gear: t.place.gear.clone(),
            pack: t.place.pack,
            mean,
            error,
        }
    });
    Ok(cells.collect())
}

/// The mean of two values or more, and its standard error.
fn mean_and_error(v: &[f64]) -> (f64, f64) {
    let n = v.len() as f64;
    let mean = v.iter().sum::<f64>() / n;
    let squares: f64 = v.iter().map(|x| (x - mean).powi(2)).sum();
    (mean, (squares / (n - 1.0) / n).sqrt())
}

/// What a cell's runs come from, hashed: the class as the game plays it, the rotation, the focus,
/// the place, how many runs and how long, and the code.
fn key(class: &Class, spec: &str, r: &Rotation, focus: &Focus, at: &Place, grid: &Grid) -> String {
    let from = format!(
        "{class:?}\0{r:?}\0{:?}\0{spec}|{at:?}|{}|{}|{}",
        focus.weights, grid.runs, grid.seconds, grid.code
    );
    hex(&Sha256::digest(from))
}

/// A hash's first 12 bytes, in hex.
fn hex(hash: &[u8]) -> String {
    hash[..12].iter().map(|b| format!("{b:02x}")).collect()
}

/// The cells kept in a file, none when there isn't one or it can't be read.
fn read_cache(file: &Path) -> BTreeMap<String, Cell> {
    let raw = std::fs::read(file).unwrap_or_default();
    serde_json::from_slice(&raw).unwrap_or_default()
}

/// Writes a file, making its folder. One stopped partway leaves the file as it was.
fn write(file: &Path, text: &str) -> Result<(), String> {
    let whole = || {
        std::fs::create_dir_all(file.parent().unwrap_or(Path::new(".")))?;
        let part = file.with_extension("part");
        std::fs::write(&part, text)?;
        std::fs::rename(&part, file)
    };
    whole().map_err(|e: std::io::Error| format!("{}: {e}", file.display()))
}

/// What stands for the code a sweep runs: this program's own bytes, so any change to the combat
/// engine, committed or not, sims everything again.
fn code() -> Result<String, String> {
    let read = std::env::current_exe().and_then(std::fs::read);
    Ok(hex(&Sha256::digest(
        read.map_err(|e| format!("reading this program: {e}"))?,
    )))
}

/// The checkout's commit, with "+" when it has changes, or "unknown" outside git.
fn commit() -> String {
    let git = |args: &[&str]| {
        let ran = Command::new("git").args(args).output().ok()?;
        let text = String::from_utf8_lossy(&ran.stdout).trim().to_string();
        ran.status.success().then_some(text)
    };
    let Some(sha) = git(&["rev-parse", "--short", "HEAD"]) else {
        return "unknown".into();
    };
    let dirty = git(&["status", "--porcelain", "--untracked-files=no"]).is_some_and(|s| !s.is_empty());
    if dirty { sha + "+" } else { sha }
}

#[cfg(test)]
#[path = "sweep_tests.rs"]
mod tests;

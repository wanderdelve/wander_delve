//! The commands on packages as a whole: starting one, saying what it builds on, and giving it
//! Lands, instanced or not.

use super::{
    Among, OnLand, OnPackage, Printed, catalog, catalog_saved, json_object, levels_of, opened_among,
};
use crate::dungeons::DungeonChange;
use crate::packages::{SQUARE_FT, change_manifest, depend_on, installed, new_land, new_package, slug_for};
use crate::setup::{GroundShape, Setup, USUAL_DEPTH_FT, WayIn, new_instanced_land};
use anyhow::{Result, anyhow, bail};
use clap::Subcommand;
use serde_json::json;
use std::path::PathBuf;
use wanderdelve_source::manifest::Version;
use wanderdelve_world::dungeons::{DungeonSky, Scenery, SkyKind, SkyTime};

/// What `world` does.
#[derive(Subcommand, Debug)]
pub enum WorldCommand {
    /// Makes the package a World, called what the package is, and saves it. Prints its settings.
    Make {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Prints the World's settings. Changes nothing.
    Show {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Changes the World's name, levelCap, dailyReset, notes, classes, score or sounds, given as
    /// JSON, null taking one away, and saves the package. `classes` are other packages', each
    /// <package>:<id>. `origin offer` and `profession` set its origins and professions.
    Change {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        fields: String,
    },
    /// Joins the World's slots: open portal ends, or open Linkstones, of the packages it plays.
    #[command(subcommand)]
    Join(JoinCommand),
}

/// What `world join` does. Each join is two names, of open portal ends or open Linkstones, another
/// package's as `<package>:<name>`, such as `cavern-door castle:gate`. A portal end takes one join,
/// and a Linkstone can take several. `check ready` says which can't be.
#[derive(Subcommand, Debug)]
pub enum JoinCommand {
    /// Lists the World's joins. Changes nothing.
    List {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Joins two ends, and saves the package. Prints the joins.
    Add {
        #[command(flatten)]
        on: OnPackage,
        a: String,
        b: String,
    },
    /// Takes a join away, and saves the package. Prints the joins.
    Remove {
        #[command(flatten)]
        on: OnPackage,
        a: String,
        b: String,
    },
}

pub(super) fn world(command: WorldCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        WorldCommand::Make { on } => {
            let name = wanderdelve_source::Manifest::read(&super::open(&on.folder)?)?.name;
            let mut c = catalog(&on)?;
            let out = json!(c.make_world(&name).map_err(msg)?);
            catalog_saved(c, out)
        }
        WorldCommand::Show { on } => Printed::json(&json!(catalog(&on)?.world_settings().map_err(msg)?)),
        WorldCommand::Change { on, fields } => {
            let fields = json_object(&fields, "fields")?;
            let mut c = catalog(&on)?;
            let out = json!(c.change_world_settings(&fields).map_err(msg)?);
            catalog_saved(c, out)
        }
        WorldCommand::Join(JoinCommand::List { on }) => {
            Printed::json(&json!(catalog(&on)?.joins().map_err(msg)?))
        }
        WorldCommand::Join(JoinCommand::Add { on, a, b }) => {
            let mut c = catalog(&on)?;
            let out = json!(c.add_join(&a, &b).map_err(msg)?);
            catalog_saved(c, out)
        }
        WorldCommand::Join(JoinCommand::Remove { on, a, b }) => {
            let mut c = catalog(&on)?;
            let out = json!(c.remove_join(&a, &b).map_err(msg)?);
            catalog_saved(c, out)
        }
    }
}

/// What `depend` does.
#[derive(Subcommand, Debug)]
pub enum DependCommand {
    /// Has the package build on an installed one, in place of what it said of it before, and saves
    /// its manifest. Prints what it builds on.
    Add {
        /// The package's source folder.
        folder: PathBuf,
        /// The other package's slug.
        slug: String,
        /// The installed packages it's found among.
        #[arg(long)]
        packages: PathBuf,
        /// The lowest version that will do, one that's installed. The newest installed if not given.
        #[arg(long, value_parser = version)]
        version: Option<Version>,
        /// Takes exactly that release, by its hash, and no later one.
        #[arg(long)]
        exact: bool,
    },
    /// Has the package no longer build on another, and saves its manifest. Prints what it still
    /// builds on.
    Remove {
        /// The package's source folder.
        folder: PathBuf,
        /// The other package's slug.
        slug: String,
    },
}

/// A version given as MAJOR.MINOR.PATCH.
fn version(text: &str) -> Result<Version, String> {
    text.parse()
        .map_err(|_| "give a version as two numbers, such as 1.2".to_string())
}

pub(super) fn depend(command: DependCommand) -> Result<Printed> {
    let manifest = match command {
        DependCommand::Add {
            folder,
            slug,
            packages,
            version,
            exact,
        } => {
            let wanted = version.map_or_else(|| slug.clone(), |v| format!("{slug} {v}"));
            // Release zips only for an exact one, as a source folder has no hash.
            let (found, at) = installed(&packages)
                .into_iter()
                .rfind(|(m, at)| {
                    m.slug == slug && version.is_none_or(|v| m.version == v) && (!exact || at.is_file())
                })
                .ok_or_else(|| {
                    let how = if exact { " as a release" } else { "" };
                    anyhow!("{wanted} isn't installed{how} in {}", packages.display())
                })?;
            let hash = exact
                .then(|| wanderdelve_source::release::hash_of(&at))
                .transpose()?;
            change_manifest(&folder, |m| depend_on(m, &slug, found.version, hash))
        }
        DependCommand::Remove { folder, slug } => {
            let mut had = false;
            let changed = change_manifest(&folder, |m| {
                had = m.dependencies.iter().any(|d| d.slug == slug);
                m.dependencies.retain(|d| d.slug != slug);
            });
            if changed.is_ok() && !had {
                bail!("the package doesn't build on {slug}");
            }
            changed
        }
    }
    .map_err(|e| anyhow!(e))?;
    Printed::json(&json!({ "dependencies": manifest.dependencies }))
}

/// What `land` does.
#[derive(Subcommand, Debug)]
pub enum LandCommand {
    /// Gives the package a Land of flat ground 10 ft over the sea, about 0,0. Prints its key, its
    /// name and its size in feet.
    Add {
        /// The package's source folder.
        folder: PathBuf,
        /// Its name, as players see it. Its key is made from it.
        name: String,
        /// How many squares of ground it has, west to east by north to south, ACROSSxDOWN: 1 to 8
        /// each way.
        #[arg(long, value_parser = squares)]
        squares: [i32; 2],
    },
    /// Gives the package an instanced Land, played in copies as a dungeon is, from a setup: flat
    /// ground under a boundary of the size given, a lumpy oval, with a portal end named for its key
    /// 40 ft inside its south edge, facing in. Prints its key, name, squares, boundary and portal
    /// end.
    Instanced {
        /// The package's source folder.
        folder: PathBuf,
        /// Its name, as players see it. Its key is made from it.
        name: String,
        /// Its boundary's rough width and depth, WIDTHxDEPTH feet: 600x600 unless given.
        #[arg(long, value_parser = size_ft)]
        size: Option<[f64; 2]>,
        /// The levels it's for, LOW,HIGH: 1,5 unless given.
        #[arg(long, value_parser = levels_of)]
        levels: Option<[u32; 2]>,
        /// The most characters in one copy of it: 1 unless given.
        #[arg(long)]
        players: Option<u32>,
        /// Its ground's shape: flat, rolling hills, a basin ringed by hills, or a gorge running
        /// north to south between steep walls. Flat unless given.
        #[arg(long, value_enum, default_value_t)]
        shape: GroundShape,
        /// The biome painted over all its ground, by name, such as stock-objects:forest. Its
        /// climate's otherwise.
        #[arg(long)]
        biome: Option<String>,
        /// The installed packages its biome is looked for among: the newest of each it depends on.
        #[arg(long, default_value = "packages")]
        packages: PathBuf,
        /// Its kind of sky: normal, overcast, all cloud with no sun to be seen, or black for the dark
        /// with nothing round it. Normal unless given.
        #[arg(long, value_parser = named(&SkyKind::ALL))]
        sky: Option<SkyKind>,
        /// Its time of day: dawn, morning, noon, afternoon, dusk, midnight, or world for the
        /// World's own. Afternoon unless given.
        #[arg(long, value_parser = named(&SkyTime::ALL))]
        time: Option<SkyTime>,
        /// What stands round it under its sky: plain, mountains, pine-mountains, deep-forest,
        /// tiny-island or space-rock. Plain unless given.
        #[arg(long, value_parser = named(&Scenery::ALL))]
        scenery: Option<Scenery>,
        /// Where its first portal end stands: on the surface inside its south edge, or in a first
        /// cavern under its middle. The surface unless given.
        #[arg(long, value_enum, default_value_t)]
        way_in: WayInKind,
        /// How far under the ground the first cavern's floor is, feet, with --way-in cave: 80 unless
        /// given, and 56 at least.
        #[arg(long)]
        depth: Option<f64>,
    },
    /// Changes what's given of an instanced Land's dungeon settings, such as how long its mobs stay
    /// dead. Prints them as changed.
    Dungeon {
        /// The package's source folder.
        folder: PathBuf,
        /// The instanced Land's key.
        #[arg(long)]
        land: String,
        #[command(flatten)]
        settings: DungeonSettings,
    },
}

/// Where an instanced Land's first portal end stands.
#[derive(clap::ValueEnum, Clone, Copy, Debug, Default)]
pub enum WayInKind {
    /// On the surface inside its south edge.
    #[default]
    Surface,
    /// In a first cavern under its middle.
    Cave,
}

/// A size given as WIDTHxDEPTH feet.
fn size_ft(text: &str) -> Result<[f64; 2], String> {
    let parsed = text
        .split_once('x')
        .and_then(|(wide, deep)| Some([wide.trim().parse().ok()?, deep.trim().parse().ok()?]));
    parsed.ok_or_else(|| "give a size as WIDTHxDEPTH, in feet, such as 600x400".to_string())
}

/// A count of squares given as ACROSSxDOWN.
fn squares(text: &str) -> Result<[i32; 2], String> {
    let parsed = text
        .split_once('x')
        .and_then(|(across, down)| Some([across.parse().ok()?, down.parse().ok()?]));
    parsed.ok_or_else(|| "give squares as ACROSSxDOWN, such as 2x2".to_string())
}

pub(super) fn land(command: LandCommand) -> Result<Printed> {
    match command {
        LandCommand::Add {
            folder,
            name,
            squares,
        } => {
            let key = new_land(&folder, &name, squares).map_err(|e| anyhow!(e))?;
            let feet = squares.map(|n| f64::from(n) * SQUARE_FT);
            Printed::json(&json!({"land": key, "name": name.trim(), "feet": feet}))
        }
        LandCommand::Instanced {
            folder,
            name,
            size,
            levels,
            players,
            shape,
            biome,
            packages,
            sky,
            time,
            scenery,
            way_in,
            depth,
        } => {
            let usual = Setup::default();
            let setup = Setup {
                size: size.unwrap_or(usual.size),
                levels: levels.unwrap_or(usual.levels),
                players: players.unwrap_or(usual.players),
                shape,
                biome,
                sky: DungeonSky {
                    kind: sky.unwrap_or(usual.sky.kind),
                    time: time.unwrap_or(usual.sky.time),
                    scenery: scenery.unwrap_or(usual.sky.scenery),
                },
                way_in: match way_in {
                    WayInKind::Surface if depth.is_some() => bail!("--depth is for --way-in cave"),
                    WayInKind::Surface => WayIn::Surface,
                    WayInKind::Cave => WayIn::Cave {
                        depth: depth.unwrap_or(USUAL_DEPTH_FT),
                    },
                },
            };
            let made = new_instanced_land(&folder, &name, &setup, &[packages]).map_err(|e| anyhow!(e))?;
            let mut out = serde_json::to_value(&made)?;
            out["portal"] = super::clockwise::facings(out["portal"].take());
            Printed::json(&out)
        }
        LandCommand::Dungeon {
            folder,
            land,
            settings,
        } => {
            let row = crate::dungeons::change_instanced(&folder, &land, &settings.change(None))
                .map_err(|e| anyhow!(e))?;
            Printed::json(&serde_json::to_value(row)?)
        }
    }
}

pub(super) fn new(dir: &std::path::Path, name: &str, slug: Option<&str>) -> Result<Printed> {
    let name = name.trim();
    let slug = slug.map_or_else(|| slug_for(name), str::to_string);
    if slug.is_empty() {
        bail!("{name:?} has no letters to make a slug from. Give one with --slug.");
    }
    let folder = new_package(dir, &slug, name).map_err(|e| anyhow!(e))?;
    Printed::json(&json!({"slug": slug, "name": name, "folder": folder}))
}

/// What a dungeon's settings are set to.
#[derive(clap::Args, Debug)]
pub struct DungeonSettings {
    /// The levels it's for, LOW,HIGH: the lowest is the least you can be to go in.
    #[arg(long, value_parser = levels_of)]
    levels: Option<[u32; 2]>,
    /// The sizes it comes in, as 1,3,5: each the most characters in one copy of that size.
    #[arg(long, value_delimiter = ',', num_args = 1..)]
    sizes: Option<Vec<i64>>,
    /// How far you see in it, feet, where it's less than your own setting. 0 for as far as that.
    #[arg(long)]
    sight: Option<f64>,
    /// Its kind of sky: normal, overcast, all cloud with no sun to be seen, or black for the dark
    /// with nothing round it.
    #[arg(long, value_parser = named(&SkyKind::ALL))]
    sky: Option<SkyKind>,
    /// Its time of day: dawn, morning, noon, afternoon, dusk, midnight, or world for the World's own.
    #[arg(long, value_parser = named(&SkyTime::ALL))]
    time: Option<SkyTime>,
    /// What stands round it under its sky: plain, mountains, pine-mountains, deep-forest, tiny-island
    /// or space-rock.
    #[arg(long, value_parser = named(&Scenery::ALL))]
    scenery: Option<Scenery>,
    /// Whether players can reset their copies of it, true or false.
    #[arg(long)]
    resettable: Option<bool>,
    /// How long its mobs stay dead, in seconds, where a mob doesn't say: 7200 (2 hours) unless
    /// given, about four times the run a competent group makes without wiping.
    #[arg(long)]
    respawn: Option<f64>,
    /// How far apart its masses are put by default, feet. Nothing has to keep to it.
    #[arg(long)]
    wall_width: Option<f64>,
}

/// Reads one of `all` by its name, refusing any other.
pub(crate) fn named<T: Copy + Send + Sync + 'static>(
    all: &'static [(T, &'static str)],
) -> impl Fn(&str) -> std::result::Result<T, String> + Clone {
    move |s: &str| {
        all.iter().find(|(_, n)| *n == s).map(|(t, _)| *t).ok_or_else(|| {
            let names: Vec<&str> = all.iter().map(|(_, n)| *n).collect();
            format!("one of {}", names.join(", "))
        })
    }
}

impl DungeonSettings {
    fn change(self, name: Option<String>) -> DungeonChange {
        DungeonChange {
            name,
            levels: self.levels.map(|l| l.map(i64::from)),
            sizes: self.sizes,
            sight: self.sight.map(|ft| (ft != 0.0).then_some(ft)),
            sky_kind: self.sky,
            time: self.time,
            scenery: self.scenery,
            resettable: self.resettable,
            respawn: self.respawn,
            wall_width: self.wall_width,
        }
    }
}

/// What `dungeon` does.
#[derive(Subcommand, Debug)]
pub enum DungeonCommand {
    /// Sums up the flow `--flow` names, a row for each design stage in order: graph, masses,
    /// floor plans, groups and units, then play. Each says whether it's started, how many things it
    /// holds, and how many aren't ready or are noted, as `check ready` lists them. Changes nothing.
    Stages {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        /// The Land's flow to sum up, by id.
        #[arg(long, value_name = "ID")]
        flow: Option<String>,
    },
    /// Guesses, from their units' classifications and roles, which of the flow's groups are likely
    /// under or over-tuned for each size: each unit weighs as many elites as it's like, against a
    /// target the group's difficulty and the size set. Bosses are left to sims. Changes nothing.
    Tuning {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        /// The Land's flow whose groups to weigh, by id.
        #[arg(long, value_name = "ID")]
        flow: Option<String>,
        /// The size to weigh them in; left out, every size.
        #[arg(long)]
        size: Option<i64>,
    },
    /// Adds a size to the dungeon, with a copy of each unit in another size, each with an id of
    /// its own, in the same group, and saves the Land. Prints the copies.
    AddSize {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        /// The size to add: the most characters in one copy of it.
        #[arg(long)]
        size: i64,
        /// The size whose units are copied, one it comes in.
        #[arg(long)]
        from: i64,
    },
}

pub(super) fn dungeon(command: DungeonCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        DungeonCommand::AddSize {
            land,
            among,
            size,
            from,
        } => {
            let mut e = opened_among(&land, &among)?;
            let copies = e.add_size(size, from).map_err(msg)?;
            super::saved(e, super::clockwise::units(serde_json::to_value(copies)?))
        }
        DungeonCommand::Tuning {
            land,
            among,
            flow,
            size,
        } => {
            let mut e = opened_among(&land, &among)?;
            e.pick_flow(flow.as_deref()).map_err(msg)?;
            Printed::json(&serde_json::to_value(e.group_tuning(size).map_err(msg)?)?)
        }
        DungeonCommand::Stages { land, among, flow } => {
            let mut e = opened_among(&land, &among)?;
            e.pick_flow(flow.as_deref()).map_err(msg)?;
            let found = e.not_ready().map_err(msg)?;
            let noted = e.noted();
            let rows = e.dungeon_stages(&found, &noted).map_err(msg)?;
            let rows: Vec<serde_json::Value> = rows
                .iter()
                .map(|r| {
                    let mut v = serde_json::to_value(r).expect("a row is JSON");
                    v["line"] = json!(r.line());
                    v
                })
                .collect();
            Printed::json(&json!(rows))
        }
    }
}

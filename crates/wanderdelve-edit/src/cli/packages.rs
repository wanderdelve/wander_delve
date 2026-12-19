//! The commands on packages as a whole: starting one, saying what it builds on, and giving it a Land.

use super::{OnPackage, Printed, catalog, catalog_saved, json_object};
use crate::packages::{SQUARE_FT, change_manifest, depend_on, installed, new_land, new_package, slug_for};
use anyhow::{Result, anyhow, bail};
use clap::Subcommand;
use serde_json::json;
use std::path::PathBuf;
use wanderdelve_source::manifest::Version;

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
        .map_err(|_| "give a version as three numbers, such as 1.2.0".to_string())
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
        /// each way. It can't be changed later.
        #[arg(long, value_parser = squares)]
        squares: [i32; 2],
    },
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

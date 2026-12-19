//! The commands on packages as a whole: starting one, and giving one a Land.

use super::Printed;
use crate::packages::{SQUARE_FT, new_land, new_package, slug_for};
use anyhow::{Result, anyhow, bail};
use clap::Subcommand;
use serde_json::json;
use std::path::PathBuf;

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

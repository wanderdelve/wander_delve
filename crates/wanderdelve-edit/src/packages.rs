//! Packages as a whole, as the Build screen works with them: starting one, what one holds, and
//! giving one a new Land.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value;
use wanderdelve_source::files::Folder;
use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::manifest::{Holds, Manifest, is_slug};
use wanderdelve_source::records::Texts;
use wanderdelve_source::{Package, assets};

/// The slug to offer for a package called `name`: its words in lowercase joined by dashes, from
/// its first letter on. Empty where it has no letters a slug can have.
pub fn slug_for(name: &str) -> String {
    let lower = name.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    words
        .join("-")
        .trim_start_matches(|c: char| !c.is_ascii_lowercase())
        .to_string()
}

/// Starts an empty package called `name` in a new folder in `dir` named for its `slug`: where it is.
pub fn new_package(dir: &Path, slug: &str, name: &str) -> Result<PathBuf, String> {
    if !is_slug(slug) {
        return Err(format!(
            "{slug:?} can't be an id: use lowercase letters, digits and dashes, starting with a letter."
        ));
    }
    let manifest = Manifest::new(slug, name.trim());
    manifest.check().map_err(|e| e.to_string())?;
    let folder = dir.join(slug);
    if folder.exists() {
        return Err(format!("{} is there already.", folder.display()));
    }
    Package::new(manifest).write(&folder).map_err(|e| e.to_string())?;
    Ok(folder)
}

/// The kinds of things the package in `folder` holds: as its release says, or by its source's
/// folders.
pub fn holds(folder: &Folder, manifest: &Manifest) -> Result<Holds, String> {
    if let Some(holds) = &manifest.holds {
        return Ok(holds.clone());
    }
    let kinds = |dir: &str| folder.folders(dir).map_err(|e| e.to_string());
    Ok(Holds {
        records: kinds("records")?,
        lands: kinds("lands")?,
        assets: kinds(assets::DIR)?,
    })
}

/// What a package holds, counted.
#[derive(Debug, Clone, PartialEq)]
pub struct Contents {
    pub manifest: Manifest,
    /// Its Lands, each with its key and its name.
    pub lands: Vec<(String, String)>,
    /// How many of its own records or assets it has of each kind it holds any of. A structure's
    /// old versions aren't counted.
    pub counts: BTreeMap<String, usize>,
}

/// What the package at `path`, a source folder or a release zip, holds.
pub fn contents(path: &Path) -> Result<Contents, String> {
    let folder = Folder::open(path).map_err(|e| e.to_string())?;
    let manifest = Manifest::read(&folder).map_err(|e| e.to_string())?;
    let holds = holds(&folder, &manifest)?;
    let records = Texts::read(&folder, "records").map_err(|e| e.to_string())?;
    let mut counts = BTreeMap::new();
    for kind in &holds.records {
        let count = match kind.as_str() {
            "structures" => records
                .of(kind)
                .filter(|(_, r)| !r.contains_key("revisionOf"))
                .count(),
            _ => records.ids(kind).count(),
        };
        *counts.entry(kind.clone()).or_default() += count;
    }
    for kind in &holds.assets {
        let listed = assets::list(&folder, kind).map_err(|e| e.to_string())?;
        *counts.entry(kind.clone()).or_default() += listed.len();
    }
    counts.retain(|_, n| *n > 0);
    let mut lands = Vec::new();
    for key in holds.lands {
        let settings = Land::settings(&folder, &key).map_err(|e| e.to_string())?;
        let name = settings.get("name").and_then(Value::as_str).unwrap_or(&key);
        lands.push((key.clone(), name.to_string()));
    }
    Ok(Contents {
        manifest,
        lands,
        counts,
    })
}

/// How wide a square of a Land's ground is, feet: the least it comes in.
pub const SQUARE_FT: f64 = wanderdelve_source::placements::CHUNK_FT;
/// The most squares a new Land has each way.
pub const MOST_SQUARES: i32 = 8;
/// How high a new Land's ground is over the sea, quarter feet.
const NEW_GROUND: i32 = 40;

/// Gives the package in source folder `folder` a Land called `name`, all flat ground a little
/// over the sea, `squares` across from west to east and from north to south about its middle: its
/// key.
pub fn new_land(folder: &Path, name: &str, squares: [i32; 2]) -> Result<String, String> {
    let name = name.trim();
    let key = slug_for(name);
    if key.is_empty() {
        return Err("A Land's name needs a letter from a to z.".into());
    }
    if squares.iter().any(|n| !(1..=MOST_SQUARES).contains(n)) {
        return Err(format!("A Land is from 1 to {MOST_SQUARES} squares each way."));
    }
    let at = Folder::open(folder).map_err(|e| e.to_string())?;
    if at.folders("lands").map_err(|e| e.to_string())?.contains(&key) {
        return Err(format!("There's already a Land {key}."));
    }
    let mut land = Land::new(&key).map_err(|e| e.to_string())?;
    land.settings.insert("name".into(), Value::from(name));
    let [across, down] = squares;
    for cx in 0..across {
        for cz in 0..down {
            land.ground
                .insert(cx - across / 2, cz - down / 2, Chunk::flat(NEW_GROUND));
        }
    }
    land.write(&at).map_err(|e| e.to_string())?;
    Ok(key)
}

#[cfg(test)]
#[path = "packages_tests.rs"]
mod tests;

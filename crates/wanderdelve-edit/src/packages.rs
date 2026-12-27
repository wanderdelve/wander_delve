//! Packages as a whole, as the Build screen works with them: starting one, what one holds, giving
//! one a new Land, changing its name, version and what it builds on, and copying an installed one to
//! edit.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::dungeons::DungeonRow;
use serde_json::Value;
use wanderdelve_source::Dungeon;
use wanderdelve_source::files::Folder;
use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::manifest::{Dependency, Holds, Manifest, Version, is_slug};
use wanderdelve_source::records::Texts;
use wanderdelve_source::{Package, assets};

use crate::ids::dashed;

/// The slug to offer for a package called `name`: its words in lowercase joined by dashes, from
/// its first letter on. Empty where it has no letters a slug can have.
pub fn slug_for(name: &str) -> String {
    dashed(name)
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
        dungeons: kinds("dungeons")?,
        assets: kinds(assets::DIR)?,
    })
}

/// What a package holds, counted.
#[derive(Debug, Clone, PartialEq)]
pub struct Contents {
    pub manifest: Manifest,
    /// Its Lands, each with its key and its name.
    pub lands: Vec<(String, String)>,
    pub dungeons: Vec<DungeonRow>,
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
    let mut dungeons = Vec::new();
    for id in holds.dungeons {
        let settings = Dungeon::settings(&folder, &id).map_err(|e| e.to_string())?;
        dungeons.push(DungeonRow::of(&id, &settings));
    }
    Ok(Contents {
        manifest,
        lands,
        dungeons,
        counts,
    })
}

/// Changes the manifest of the package in source folder `folder` as `change` says, and gives it
/// as it is then. One that wouldn't do isn't written.
pub fn change_manifest(folder: &Path, change: impl FnOnce(&mut Manifest)) -> Result<Manifest, String> {
    let at = Folder::open(folder).map_err(|e| e.to_string())?;
    let mut manifest = Manifest::read(&at).map_err(|e| e.to_string())?;
    let slug = manifest.slug.clone();
    change(&mut manifest);
    if manifest.slug != slug {
        return Err("A package's id can't be changed.".into());
    }
    manifest
        .check_pins(Manifest::source_is_world(&at))
        .map_err(|e| e.to_string())?;
    manifest.write(&at).map_err(|e| e.to_string())?;
    Ok(manifest)
}

/// Has `manifest` build on `version` or later of package `slug`, or on exactly the release that
/// hashes to `hash`, in place of what it said of it before.
pub fn depend_on(manifest: &mut Manifest, slug: &str, version: Version, hash: Option<String>) {
    let need = Dependency {
        slug: slug.to_string(),
        version: Some(version),
        hash,
    };
    match manifest.dependencies.iter_mut().find(|d| d.slug == slug) {
        Some(d) => *d = need,
        None => manifest.dependencies.push(need),
    }
}

/// The packages installed in folder `dir`, release zips and source folders, each with where it is,
/// in order of slug then version. Those that don't read are left out.
pub fn installed(dir: &Path) -> Vec<(Manifest, PathBuf)> {
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut out: Vec<(Manifest, PathBuf)> = entries
        .map(|e| e.path())
        .filter(|p| p.is_dir() || p.extension().is_some_and(|e| e == "zip"))
        .filter_map(|p| {
            let manifest = Folder::open(&p).and_then(|f| Manifest::read(&f)).ok()?;
            Some((manifest, p))
        })
        .collect();
    out.sort_by(|(a, at), (b, bt)| (&a.slug, a.version, at).cmp(&(&b.slug, b.version, bt)));
    out
}

/// Copies the installed package at `from`, a release zip or a source folder, into a new folder in
/// `dir` named for its slug, as source to edit: where it is.
pub fn copy_to_edit(from: &Path, dir: &Path) -> Result<PathBuf, String> {
    let source = Folder::open(from).map_err(|e| e.to_string())?;
    let slug = Manifest::read(&source).map_err(|e| e.to_string())?.slug;
    let to = dir.join(&slug);
    if to.exists() {
        return Err(format!("{} is there already.", to.display()));
    }
    // Made beside it first, so a copy that fails part way is never taken for the package.
    let part = dir.join(format!(".{slug}.part"));
    let io = |e: std::io::Error| format!("{}: {e}", part.display());
    if part.exists() {
        std::fs::remove_dir_all(&part).map_err(io)?;
    }
    let copied = match source.is_release() {
        true => wanderdelve_source::release::unpack(from, &part).map(|_| ()),
        false => copy_files(&source, &part),
    };
    if let Err(e) = copied {
        let _ = std::fs::remove_dir_all(&part);
        return Err(e.to_string());
    }
    std::fs::rename(&part, &to).map_err(io)?;
    Ok(to)
}

/// Copies every file of the package in `source` into folder `to`.
fn copy_files(source: &Folder, to: &Path) -> Result<(), wanderdelve_source::Error> {
    let out = Folder::create(to)?;
    for file in source.walk("")? {
        if let Some(bytes) = source.read(&file)? {
            out.write(&file, &bytes)?;
        }
    }
    Ok(())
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
    let (at, mut land) = flat_land(folder, name, squares)?;
    land.write(&at).map_err(|e| e.to_string())?;
    Ok(land.key)
}

/// A Land called `name` for the package in source folder `folder`, as `new_land` makes it, not yet
/// written, and the folder it goes in.
pub(crate) fn flat_land(folder: &Path, name: &str, squares: [i32; 2]) -> Result<(Folder, Land), String> {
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
    Ok((at, land))
}

/// The middle of a new Land's ground `squares` across, [x, z] ft.
pub fn land_middle(squares: [i32; 2]) -> [f64; 2] {
    squares.map(|n| (f64::from(n) / 2.0 - f64::from(n / 2)) * SQUARE_FT)
}

#[cfg(test)]
#[path = "packages_tests.rs"]
mod tests;

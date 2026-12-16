//! Packages as a whole, as the Build screen works with them: starting one, and what one holds.

use std::path::{Path, PathBuf};

use wanderdelve_source::files::Folder;
use wanderdelve_source::manifest::{Holds, Manifest, is_slug};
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

#[cfg(test)]
#[path = "packages_tests.rs"]
mod tests;

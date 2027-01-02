//! Upgrades a release in an older package format to this app's.
//!
//! A package's format is `major.minor` (`wanderdelve_source::FORMAT`). A new minor only adds to
//! the format, so a release in an older minor of this app's major reads as it is and needs nothing
//! here. A new major renames, takes away or changes something, and comes with a step (steps.rs)
//! that takes a release in the major before it to the first minor of its own. Upgrading a release
//! runs every step from its major to this app's, one at a time, then writes it afresh.
//!
//! A step works on the release raw (raw.rs): its manifest's JSON, each table of its records file
//! row by row, and every other file's bytes. It never reads the app's own types, so changing the
//! app can't break it. Steps are kept for good.
//!
//! A Game's `game.toml` has a format of its own, a whole number, upgraded the same way
//! (game_file.rs).

mod game_file;
mod raw;
mod steps;
mod to_4;

use std::collections::BTreeMap;
use std::path::Path;

use wanderdelve_source::FORMAT;
use wanderdelve_source::manifest::Version;
use wanderdelve_source::release::Release;

pub use game_file::{GAME_FORMAT, GAME_STEPS, GameStep, game_format_of, upgrade_game_file};
pub use raw::{Cell, Peeked, Raw, Table, peek};
pub use steps::{STEPS, Step, creature_body_in_3};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Source(#[from] wanderdelve_source::Error),
    #[error("{0}: {1}")]
    Invalid(String, String),
    /// What has no step upgrading it, a package or game.toml, from the major it's in.
    #[error("nothing upgrades {0} from format {1}")]
    NoStep(&'static str, u32),
    /// What failed to upgrade, from the major it was in, and why.
    #[error("upgrading {0} from format {1}: {2}")]
    Step(&'static str, u32, String),
}

/// Whether a package in format `format` has to be upgraded before this app reads it: whether it's
/// in an older major than this app's.
pub fn needs_upgrade(format: Version) -> bool {
    format.major < FORMAT.major
}

/// The release zip at `path`, upgraded to this app's format: a new release, with a new hash, of
/// the same package at the same version. A release in this app's major comes out in this app's
/// minor, and one newer than this app is refused.
pub fn upgrade(path: &Path) -> Result<Release, Error> {
    upgrade_through(path, STEPS, &BTreeMap::new())
}

/// The release zip at `path` upgraded through `steps` to this app's format, as `upgrade` does,
/// with each dependency pinned by a hash that `pins` has a new one for pinned by that instead: a
/// World's pins, rewritten to the upgraded releases of what it pins. `steps` is `STEPS` but in
/// tests, which have no older format to upgrade from.
pub fn upgrade_through(
    path: &Path,
    steps: &[Step],
    pins: &BTreeMap<String, String>,
) -> Result<Release, Error> {
    let mut raw = Raw::read(path)?;
    steps::run(&mut raw, steps, FORMAT)?;
    // The manifest's in this app's format now, so its dependencies are as this app has them.
    if let Some(serde_json::Value::Array(deps)) = raw.manifest.get_mut("dependencies") {
        for dep in deps {
            let new = dep.get("hash").and_then(|h| h.as_str()).and_then(|h| pins.get(h));
            if let Some(new) = new {
                dep["hash"] = serde_json::Value::String(new.clone());
            }
        }
    }
    raw.write()
}

#[cfg(test)]
mod tests;

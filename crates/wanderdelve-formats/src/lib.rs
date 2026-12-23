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

use std::path::Path;

use wanderdelve_source::FORMAT;
use wanderdelve_source::manifest::Version;
use wanderdelve_source::release::Release;

pub use game_file::{GAME_FORMAT, GAME_STEPS, GameStep, game_format_of, upgrade_game_file};
pub use raw::{Cell, Raw, Table};
pub use steps::{STEPS, Step};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Source(#[from] wanderdelve_source::Error),
    #[error("{0}: {1}")]
    Invalid(String, String),
    #[error("nothing upgrades a package from format {0}")]
    NoStep(Version),
    #[error("upgrading from format {0}: {1}")]
    Step(u32, String),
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
    let mut raw = Raw::read(path)?;
    steps::run(&mut raw, STEPS, FORMAT)?;
    raw.write()
}

#[cfg(test)]
mod tests;

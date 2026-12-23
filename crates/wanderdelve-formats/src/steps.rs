//! The steps from each older major of the package format to the next.
//!
//! A step takes a release in any minor of major `from` to the first minor of `from + 1`. Since a
//! minor only adds, a step written against its major's last minor reads every earlier one.
//!
//! Every format change that renames, takes away or changes something ships a new major and its
//! step here, with a fixture of the major it reads in `testdata/formats/`. Steps are kept for
//! good, and each reads the release only raw, with types of its own for what it changes.

use wanderdelve_source::manifest::Version;

use crate::{Error, Raw};

/// A step from major `from` of the package format to `from + 1`.
pub struct Step {
    pub from: u32,
    pub apply: fn(&mut Raw) -> Result<(), String>,
}

/// Every step there is, in order of `from`. None yet: format 1 is the first.
pub const STEPS: &[Step] = &[];

/// Runs every step in `steps` from `raw`'s major to `to`'s, in order, and gives it format `to`.
/// A release in `to`'s major takes its minor with nothing changed, since a minor only adds. One
/// newer than `to` is refused, as is one no step upgrades.
pub(crate) fn run(raw: &mut Raw, steps: &[Step], to: Version) -> Result<(), Error> {
    if raw.format > to {
        return Err(wanderdelve_source::Error::Newer(raw.format).into());
    }
    while raw.format.major < to.major {
        let from = raw.format.major;
        let step = steps
            .iter()
            .find(|s| s.from == from)
            .ok_or(Error::NoStep(raw.format))?;
        (step.apply)(raw).map_err(|why| Error::Step(from, why))?;
        raw.format = Version {
            major: from + 1,
            minor: 0,
        };
    }
    raw.format = to;
    Ok(())
}

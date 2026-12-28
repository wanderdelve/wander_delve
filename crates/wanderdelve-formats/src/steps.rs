//! The steps from each older major of the package format to the next.
//!
//! A step takes a release in any minor of major `from` to the first minor of `from + 1`. Since a
//! minor only adds, a step written against its major's last minor reads every earlier one.
//!
//! Every format change that renames, takes away or changes something ships a new major and its
//! step here, with a fixture of the major it reads in `testdata/formats/`. Steps are kept for
//! good, and each reads the release only raw, with types of its own for what it changes.

use wanderdelve_source::manifest::Version;

/// What a package's steps upgrade, as errors name it.
pub(crate) const PACKAGE: &str = "a package";

use crate::{Error, Raw};

/// A step from major `from` of a format to `from + 1`, on what's upgraded: a package's release,
/// read raw, unless it says otherwise, as `game.toml`'s table does.
pub struct Step<T = Raw> {
    pub from: u32,
    pub apply: fn(&mut T) -> Result<(), String>,
}

/// Runs the steps in `steps` on `it`, `what` in major `from`, one major at a time up to `to`,
/// with `now_in` saying each major it comes to, so the next step sees it in that major. One no
/// step upgrades is refused, saying what it was.
pub(crate) fn run_majors<T>(
    it: &mut T,
    steps: &[Step<T>],
    what: &'static str,
    (from, to): (u32, u32),
    now_in: fn(&mut T, u32),
) -> Result<(), Error> {
    for major in from..to {
        let step = steps
            .iter()
            .find(|s| s.from == major)
            .ok_or(Error::NoStep(what, major))?;
        (step.apply)(it).map_err(|why| Error::Step(what, major, why))?;
        now_in(it, major + 1);
    }
    Ok(())
}

/// Every step there is, in order of `from`.
pub const STEPS: &[Step] = &[Step {
    from: 1,
    apply: drop_old_dungeons,
}];

/// 1 to 2: old dungeons go, with nothing kept of them. Each was a `dungeons/<id>/` of its own,
/// with its settings and records in the records file's `dungeons` and `dungeon_records` tables and
/// its ids in the manifest's `holds.dungeons`. A dungeon is an instanced Land now, which a release
/// in format 1 can hold already.
fn drop_old_dungeons(raw: &mut Raw) -> Result<(), String> {
    raw.tables.remove("dungeons");
    raw.tables.remove("dungeon_records");
    raw.files.retain(|path, _| !path.starts_with("dungeons/"));
    if let Some(serde_json::Value::Object(holds)) = raw.manifest.get_mut("holds") {
        holds.remove("dungeons");
    }
    Ok(())
}

/// Runs every step in `steps` from `raw`'s major to `to`'s, in order, and gives it format `to`.
/// A release in `to`'s major takes its minor with nothing changed, since a minor only adds. One
/// newer than `to` is refused, as is one no step upgrades.
pub(crate) fn run(raw: &mut Raw, steps: &[Step], to: Version) -> Result<(), Error> {
    if raw.format > to {
        return Err(wanderdelve_source::Error::Newer(raw.format).into());
    }
    if raw.format.major < to.major {
        let now_in = |raw: &mut Raw, major| raw.format = Version { major, minor: 0 };
        run_majors(raw, steps, PACKAGE, (raw.format.major, to.major), now_in)?;
    }
    raw.format = to;
    Ok(())
}

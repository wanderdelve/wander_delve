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
pub const STEPS: &[Step] = &[
    Step {
        from: 1,
        apply: drop_old_dungeons,
    },
    Step {
        from: 2,
        apply: creatures_say_their_looks,
    },
    Step {
        from: 3,
        apply: crate::to_4::sizes_and_groups,
    },
];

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

/// 2 to 3: a creature on a person's skeleton says its own eyes, body type and head. In format 2
/// a body file of skeleton `humanoid` that left its eyes plain, or ringed, had them glare; one with
/// a bust was built on a woman's body; and its head was 0.84 of a person's at its head slider, and
/// twice that where it was young. In 3 its look says each, its head slider past its low end where
/// it's smaller, and a young head is a plain head bigger rather than twice the size. Each body file
/// is `assets/bodies/<name>.body.json`.
fn creatures_say_their_looks(raw: &mut Raw) -> Result<(), String> {
    for (path, bytes) in raw.files.iter_mut() {
        let Some(name) = path
            .strip_prefix("assets/bodies/")
            .and_then(|p| p.strip_suffix(".body.json"))
        else {
            continue;
        };
        let Ok(mut body) = serde_json::from_slice::<serde_json::Value>(bytes) else {
            continue;
        };
        if creature_body_in_3(name, &mut body) {
            *bytes = serde_json::to_vec_pretty(&body).map_err(|e| format!("{path}: {e}"))?;
        }
    }
    Ok(())
}

/// Body file `body`, named `name`, as format 3 says what format 2 meant by it, if it's a
/// creature's on a person's skeleton: whether it changed. Tests read format 2's sample bodies
/// through it.
pub fn creature_body_in_3(name: &str, body: &mut serde_json::Value) -> bool {
    use serde_json::{Value, json};
    if body.get("skeleton").and_then(Value::as_str) != Some("humanoid") || name == "humanoid" {
        return false;
    }
    let Some(look) = body
        .as_object_mut()
        .map(|b| b.entry("look").or_insert(json!({})))
        .and_then(Value::as_object_mut)
    else {
        return false;
    };
    // Plain or ringed eyes glared.
    let glare = |v: &Value| match v.as_str() {
        Some("ring") | Some("") => json!("glare"),
        _ => v.clone(),
    };
    let eyes = match look.get("eyeStyle") {
        None | Some(Value::Null) => json!("glare"),
        Some(Value::Array(a)) => Value::Array(a.iter().map(glare).collect()),
        Some(v) => glare(v),
    };
    look.insert("eyeStyle".into(), eyes);
    // A bust made a woman, where every bust it could roll was one.
    let busty = match look.get("bust") {
        Some(Value::Array(a)) => !a.is_empty() && a.iter().all(|b| b.as_f64().is_some_and(|b| b > 0.0)),
        Some(b) => b.as_f64().is_some_and(|b| b > 0.0),
        None => false,
    };
    if busty && !look.contains_key("bodyType") {
        look.insert("bodyType".into(), json!("female"));
    }
    // The head: 0.84 of a person's at its slider, which held to 0 to 1 and moved it from 0.88 to
    // 1.12 times, then twice that where young. Format 3's slider moves it 0.24 a whole slider, past
    // either end, and a young head is a plain one bigger.
    let young = match look.get("young") {
        Some(Value::Bool(y)) => *y,
        Some(v) => v.as_f64().is_some_and(|y| y >= 0.5),
        None => false,
    };
    let head = |v: f64| {
        let v = v.clamp(0.0, 1.0);
        let slid = if v < 0.5 {
            1.0 - 0.12 * (0.5 - v) * 2.0
        } else {
            1.0 + 0.12 * (v - 0.5) * 2.0
        };
        let size = slid * 0.84;
        let size = if young { size * 2.0 - 1.0 } else { size };
        0.5 + (size - 1.0) / 0.24
    };
    let heads = match look.get("head") {
        None | Some(Value::Null) => json!(head(0.5)),
        Some(Value::Array(a)) => Value::Array(
            a.iter()
                .map(|v| v.as_f64().map_or_else(|| v.clone(), |v| json!(head(v))))
                .collect(),
        ),
        Some(v) => v.as_f64().map_or_else(|| v.clone(), |v| json!(head(v))),
    };
    look.insert("head".into(), heads);
    true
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

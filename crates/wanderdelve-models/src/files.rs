//! What model files say, as the game's reader and the models' writers both have it: their units,
//! the sliders a person's model has, the body types' names, the marks extension's name, and
//! presets as the files carry them.

use serde_json::{Value, json};

/// Feet in a meter's terms.
pub const METERS: f32 = 0.3048;

/// The name of the glTF extension carrying the marks a material's faces wear.
pub const MARKS: &str = "WDELVE_skin_marks";

/// The body types, by the names the files have and the names looks have for them.
pub const BODY_TYPES: [(&str, &str); 3] = [("broad", "male"), ("even", "andro"), ("curved", "female")];

/// The sliders, by their name in a look, each a morph target at either end.
pub const SLIDERS: [&str; 18] = [
    "build",
    "limbs",
    "shoulders",
    "waist",
    "hips",
    "jaw",
    "arms",
    "legs",
    "head",
    "faceLength",
    "chin",
    "eyeSize",
    "feet",
    "hornThickness",
    "snout",
    "brow",
    "bust",
    "rear",
];

/// What shapes a person's whole body, which a person's model has as sliders of the same name, so
/// what's worn isn't held again for each: the trappings `muscle` and `fat`, and being young.
pub const BODY_SHAPES: [&str; 3] = ["muscle", "fat", "young"];

/// Presets `presets` as model source files have them: their looks' heights in meters, and their
/// body types by the person bodies' names (broad, even, curved).
pub fn presets_in_files(presets: &Value) -> Value {
    presets_turned(presets, f64::from(METERS), &|t| {
        BODY_TYPES
            .iter()
            .find(|(_, look)| *look == t)
            .map(|(file, _)| *file)
    })
}

/// Presets `presets` from model source files, as the game has them: heights in feet, and body
/// types by the looks' names.
pub fn presets_from_files(presets: &Value) -> Value {
    presets_turned(presets, 1.0 / f64::from(METERS), &|t| {
        BODY_TYPES
            .iter()
            .find(|(file, _)| *file == t)
            .map(|(_, look)| *look)
    })
}

/// Presets `presets` with their looks' heights times `by` and body types named by `named`.
fn presets_turned(presets: &Value, by: f64, named: &dyn Fn(&str) -> Option<&'static str>) -> Value {
    let mut out = presets.clone();
    for p in out.as_object_mut().into_iter().flat_map(|o| o.values_mut()) {
        let look = &mut p["look"];
        if let Some(h) = look.get_mut("height") {
            let sized = |v: &Value| v.as_f64().map(|f| ((f * by) * 1e6).round() / 1e6);
            *h = match &*h {
                Value::Array(range) => json!(range.iter().map(sized).collect::<Vec<_>>()),
                one => json!(sized(one)),
            };
        }
        if let Some(t) = look.get_mut("bodyType") {
            let name = |v: &Value| v.as_str().and_then(named).map_or_else(|| v.clone(), |n| json!(n));
            *t = match &*t {
                Value::Array(list) => json!(list.iter().map(name).collect::<Vec<_>>()),
                one => name(one),
            };
        }
    }
    out
}

/// Options as a model file keeps them, `by` times their sizes: what a carry moves a bone by, its
/// `reach`, `out` and `up`. A model file has them in meters, the game in feet.
pub fn options_sized(options: &serde_json::Value, by: impl Fn(f64) -> f64) -> serde_json::Value {
    let mut out = options.clone();
    for o in out.as_array_mut().into_iter().flatten() {
        if let Some(carry) = o.get_mut("carries").and_then(serde_json::Value::as_object_mut) {
            for key in ["reach", "out", "up"] {
                if let Some(v) = carry.get(key).and_then(serde_json::Value::as_f64) {
                    carry.insert(key.into(), serde_json::json!(by(v)));
                }
            }
        }
    }
    out
}

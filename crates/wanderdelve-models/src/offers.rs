//! What a model offers a look, and what a body file names that the models it's drawn from don't
//! offer: an option, a preset or the model itself. A package check refuses a body naming one; the
//! game leaves such an option off and says so.

use serde_json::{Map, Value, json};

use super::bodies::{BodyDef, preset};
use super::gltf::Model;
use super::look::Look;
use super::rules::eye_style_of;

/// Each feature a look picks an option of the model's by, and its plain value, which picks none.
const FEATURES: [(&str, &str); 17] = [
    ("hands", "hands"),
    ("eyeStyle", "ring"),
    ("ears", "round"),
    ("nose", "human"),
    ("tusks", "none"),
    ("muzzle", "none"),
    ("horns", "none"),
    ("crest", "none"),
    ("tail", "none"),
    ("wings", "none"),
    ("lower", "legs"),
    ("lowerArms", "none"),
    ("flesh", "living"),
    ("hair", "bald"),
    ("beard", "none"),
    ("expression", "neutral"),
    ("lips", "default"),
];

/// The features a look has several of, each an option of the model's.
const LISTS: [&str; 3] = ["face", "jewelry", "trappings"];

/// The person model each body type is drawn on, by its id.
pub const PERSON_MODELS: [(&str, &str); 3] = [
    ("male", "person-broad"),
    ("andro", "person-even"),
    ("female", "person-curved"),
];

/// The person model a look of set `people` and body type `body_type` is drawn on: `person-broad`
/// and its siblings for the `person` set, `person-<people>-broad` and its siblings for another,
/// or none for a body type no person model draws.
pub fn person_model(people: &str, body_type: &str) -> Option<String> {
    let (_, id) = PERSON_MODELS.iter().find(|(t, _)| *t == body_type)?;
    Some(match people {
        "person" | "" => id.to_string(),
        _ => id.replacen("person-", &format!("person-{people}-"), 1),
    })
}

/// The set of person models body `body` is drawn on: the one its look names, or `person`.
pub fn people_of(body: &BodyDef) -> &str {
    body.look
        .get("people")
        .and_then(Value::as_str)
        .unwrap_or("person")
}

/// Whether model `model` has option `key` `value`.
pub fn offers(model: &Model, key: &str, value: &str) -> bool {
    model.extras["options"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|o| o["key"] == key && o["value"] == value)
}

/// Feature `key`'s value in look `look`.
fn feature<'a>(look: &'a Look, key: &str) -> &'a str {
    match key {
        "hands" => &look.hands,
        "eyeStyle" => eye_style_of(look),
        "ears" => &look.ears,
        "nose" => &look.nose,
        "tusks" => &look.tusks,
        "muzzle" => &look.muzzle,
        "horns" => &look.horns,
        "crest" => &look.crest,
        "tail" => &look.tail,
        "wings" => &look.wings,
        "lower" => &look.lower,
        "lowerArms" => &look.lower_arms,
        "flesh" => &look.flesh,
        "hair" => &look.hair,
        "beard" => &look.beard,
        "expression" => &look.expression,
        "lips" => &look.lips,
        _ => "",
    }
}

/// What look `look` has that model `model` doesn't offer, each as `key=value`, its armor among it. A trapping that
/// shapes the body is a slider of the model's, and being young is its slider too.
pub fn unoffered(model: &Model, look: &Look) -> Vec<String> {
    let shapes = |t: &str| model.extras["sliders"].get(t).is_some();
    let mut out: Vec<String> = FEATURES
        .iter()
        .filter(|(k, plain)| {
            let v = feature(look, k);
            v != *plain && !offers(model, k, v)
        })
        .map(|(k, _)| format!("{k}={}", feature(look, k)))
        .collect();
    for (key, list) in [
        ("face", &look.face),
        ("jewelry", &look.jewelry),
        ("trappings", &look.trappings),
    ] {
        for v in list {
            if !offers(model, key, v) && !(key == "trappings" && shapes(v)) {
                out.push(format!("{key}={v}"));
            }
        }
    }
    // A worn piece is its slot's option: its type, then its style unless it's fine.
    for (slot, piece) in &look.armor {
        let value = match piece.style.as_str() {
            style if super::look::ARMOR_STYLES[1..].contains(&style) => format!("{}-{style}", piece.kind),
            _ => piece.kind.clone(),
        };
        if !offers(model, &format!("armor:{slot}"), &value) {
            out.push(format!("armor:{slot}={value}"));
        }
    }
    if look.headless && !offers(model, "headless", "carried") {
        out.push("headless".into());
    }
    if look.young && !shapes("young") {
        out.push("young".into());
    }
    out
}

/// The values setting `v` of a look's recipe may pick: one, or a list to pick from.
fn picked(v: &Value) -> Vec<Value> {
    match v {
        Value::Array(list) => list.clone(),
        one => vec![one.clone()],
    }
}

/// What recipe `look` may pick that model `model` doesn't offer, each as `key=value`, a setting
/// at a time.
fn unoffered_in_recipe(model: &Model, look: &Map<String, Value>) -> Vec<String> {
    let mut out = Vec::new();
    // Each setting is checked alone, against the rest of a look left plain.
    let mut add = |one: Value| {
        let key = one
            .as_object()
            .and_then(|o| o.keys().next())
            .cloned()
            .unwrap_or_default();
        let ours = |m: &String| m == &key || m.starts_with(&format!("{key}="));
        for missing in unoffered(model, &Look::from_value(&one)).into_iter().filter(ours) {
            if !out.contains(&missing) {
                out.push(missing);
            }
        }
    };
    for (key, _) in FEATURES {
        for v in look.get(key).map(picked).unwrap_or_default() {
            add(json!({key: v}));
        }
    }
    for key in LISTS {
        // A list is the features it has, all together.
        if let Some(v) = look.get(key) {
            add(json!({key: v}));
        }
    }
    for key in ["headless", "young"] {
        if look
            .get(key)
            .is_some_and(|v| v.as_bool() == Some(true) || v.as_f64().is_some_and(|n| n >= 0.5))
        {
            add(json!({key: true}));
        }
    }
    out
}

/// The preset body `name` names, from the models `model` gives by id: in the model it names, or
/// for one on a person's skeleton that names none in any person model, or else in its own name's.
pub fn preset_of<'a>(
    name: &str,
    body: &BodyDef,
    model: &dyn Fn(&str) -> Option<&'a Model>,
) -> Option<&'a Value> {
    let p = body.preset.as_deref()?;
    match (&body.model, body.skeleton == "humanoid") {
        (Some(m), _) => model(m).and_then(|m| preset(m, p)),
        (None, true) => PERSON_MODELS
            .iter()
            .filter_map(|(t, _)| person_model(people_of(body), t))
            .find_map(|id| model(&id).and_then(|m| preset(m, p))),
        (None, false) => model(name).and_then(|m| preset(m, p)),
    }
}

/// What body `name`, as its file has it, names that the models `model` gives by id don't offer,
/// each said in a sentence: a model or preset that isn't there, or an option of its look the
/// model it's drawn on hasn't got. A body on a person's skeleton is drawn on the person model of
/// each body type it may have, and its preset found in the one it names or any person model. A
/// creature's own model is built from its preset's look, so only what the body sets over it is
/// checked.
pub fn unoffered_by<'a>(
    name: &str,
    body: &BodyDef,
    model: &dyn Fn(&str) -> Option<&'a Model>,
) -> Vec<String> {
    let person = body.skeleton == "humanoid";
    let mut out = Vec::new();
    if let Some(m) = &body.model
        && model(m).is_none()
    {
        return vec![format!("no package it's played among has the model {m}")];
    }
    let laid = match &body.preset {
        None => body.clone(),
        Some(p) => match preset_of(name, body, model) {
            Some(found) => body.over(found),
            None => return vec![format!("no model it's drawn from has the preset {p}")],
        },
    };
    let (look, drawn_on): (&Map<String, Value>, Vec<String>) = if person {
        let types = laid
            .look
            .get("bodyType")
            .map(picked)
            .unwrap_or_else(|| vec![json!("male")]);
        let people = laid
            .look
            .get("people")
            .and_then(Value::as_str)
            .unwrap_or("person");
        let ids = types
            .iter()
            .filter_map(|t| t.as_str().and_then(|t| person_model(people, t)))
            .collect();
        (&laid.look, ids)
    } else if body.preset.is_some() {
        (&body.look, vec![body.model_of(name).to_string()])
    } else {
        return out;
    };
    let named = person && people_of(&laid) != "person";
    for id in drawn_on {
        let Some(m) = model(&id) else {
            // A people it names has to be there; the plain one's models may come from elsewhere.
            if named {
                out.push(format!("no package it's played among has the model {id}"));
            }
            continue;
        };
        for missing in unoffered_in_recipe(m, look) {
            out.push(format!("{id} doesn't offer {missing}"));
        }
    }
    out
}

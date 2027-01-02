use serde_json::{Value, json};

use super::math::{hash_at, hypot, js_round, to_int32};

/// A fixture from testdata.
pub(super) fn fixture(name: &str) -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("testdata")
        .join(name);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

pub(super) use crate::testing::sample_bodies;

/// The fixtures' random numbers: a Park-Miller generator from a seed.
pub(super) fn lcg(seed: u64) -> impl FnMut() -> f64 {
    let mut s = seed;
    move || {
        s = (s * 16807) % 2147483647;
        s as f64 / 2147483647.0
    }
}

/// A look as the old client picked it, as ours picks it now: with a body type, a woman's where
/// a person rolled a bust, a person's hair held to the styles their body draws, and a creature on
/// a person's skeleton with the eyes, body type and head format 3 says of it.
pub(super) fn as_now(old: &Value) -> Value {
    let mut look = old.as_object().cloned().unwrap_or_default();
    let body = look
        .get("body")
        .and_then(Value::as_str)
        .unwrap_or("humanoid")
        .to_string();
    if sample_bodies()
        .get(&body)
        .is_some_and(|b| b.skeleton == "humanoid")
    {
        let mut file = serde_json::json!({"skeleton": "humanoid", "look": look});
        if wanderdelve_formats::creature_body_in_3(&body, &mut file) {
            look = file["look"].as_object().cloned().unwrap_or_default();
        }
    }
    let bust = look.get("bust").and_then(Value::as_f64).unwrap_or(0.0);
    let person = look
        .get("body")
        .and_then(Value::as_str)
        .is_none_or(|b| b == "humanoid");
    let body_type = if person && bust > 0.0 { "female" } else { "male" };
    look.entry("bodyType").or_insert(Value::from(body_type));
    let hair = look.get("hair").and_then(Value::as_str).unwrap_or("short");
    if person && !super::look::PERSON_HAIR.contains(&hair) {
        look.insert("hair".into(), Value::from("short"));
    }
    Value::Object(look)
}

/// Whether two JSON values match, numbers within a hair.
pub(super) fn close(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            (x - y).abs() <= 1e-12 * x.abs().max(1.0)
        }
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| close(x, y)),
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| close(v, w)))
        }
        _ => a == b,
    }
}

/// A look with every choice made, as JSON, no creature here sized by a model.
fn resolve_recipe_value(
    own: &Value,
    bodies: &super::Bodies,
    random: &mut dyn FnMut() -> f64,
) -> serde_json::Map<String, Value> {
    wanderdelve_models::recipe::resolve_recipe_value(own, bodies, &|_, _| None, random)
}

/// A look the old client held to twice its body's size, as ours grows it past that, up to
/// MAX_LOOK_SCALE, its height and reach with it.
fn scaled_past_two(recipe: &Value, mut look: Value) -> Value {
    let (Some(asked), Some(old)) = (recipe["scale"].as_f64(), look["scale"].as_f64()) else {
        return look;
    };
    let now = asked.clamp(0.5, wanderdelve_models::recipe::MAX_LOOK_SCALE);
    if now == old || old <= 0.0 {
        return look;
    }
    for key in ["height", "reach"] {
        if let Some(v) = look[key].as_f64() {
            look[key] = Value::from(v * now / old);
        }
    }
    look["scale"] = Value::from(now);
    look
}

#[test]
fn recipes_resolve_to_the_looks_the_old_client_picks() {
    let bodies = sample_bodies();
    let looks = fixture("character-looks.json");
    for case in looks["looks"].as_array().unwrap() {
        let mut random = lcg(case["seed"].as_u64().unwrap());
        let got = Value::Object(resolve_recipe_value(&case["recipe"], &bodies, &mut random));
        let want = scaled_past_two(&case["recipe"], as_now(&case["look"]));
        assert!(
            close(&got, &want),
            "{}:\n got {got}\nwant {}",
            case["name"],
            case["look"]
        );
    }
}

#[test]
fn numbers_follow_javascripts_rules() {
    assert_eq!(js_round(2.5), 3.0);
    assert_eq!(js_round(-2.5), -2.0);
    assert_eq!(js_round(0.49999999999999994), 0.0);
    assert_eq!(to_int32(4294967296.0 + 5.0), 5);
    assert_eq!(to_int32(2147483648.0), i32::MIN);
    assert_eq!(to_int32(f64::NAN), 0);
    assert_eq!(hypot(&[3.0, 4.0]), 5.0);
    assert_eq!(hypot(&[0.0, 0.0, 0.0]), 0.0);
    // Values the old client's hashAt gives.
    assert_eq!(hash_at(&[0.0, 0.0, 0.0], 0), 0.0);
    assert_eq!(hash_at(&[1.234, -5.6, 7.001], 31), 0.4301459363196045);
    assert_eq!(hash_at(&[3.0, -2.0], 7919 * 3 + 17 + 1), 0.8508731173351407);
    assert_eq!(hypot(&[0.3, -1.7, 2.9]), 3.374907406137241);
    assert_eq!(hypot(&[1e-3, 7.0, 0.1]), 7.000714320696139);
}

#[test]
fn a_person_has_a_body_type() {
    let bodies = sample_bodies();
    let resolve = |recipe: Value| {
        let mut random = lcg(3);
        resolve_recipe_value(&recipe, &bodies, &mut random)
    };
    assert_eq!(resolve(json!({}))["bodyType"], json!("male"));
    assert_eq!(resolve(json!({"bodyType": "andro"}))["bodyType"], json!("andro"));
    assert_eq!(resolve(json!({"bodyType": "tall"}))["bodyType"], json!("male"));
    // A look from before body types, with a bust, is a woman's.
    assert_eq!(resolve(json!({"bust": 0.4}))["bodyType"], json!("female"));
    assert_eq!(
        resolve(json!({"bust": 0.4, "bodyType": "andro"}))["bodyType"],
        json!("andro")
    );
    // A look leaning feminine is a woman's.
    let leaning = resolve(json!({"lean": "feminine", "hair": ["short", "long"]}));
    assert_eq!(leaning["bodyType"], json!("female"));
}

#[test]
fn a_person_has_only_the_hair_their_body_draws() {
    let bodies = sample_bodies();
    let mut random = lcg(3);
    let person = resolve_recipe_value(&json!({"hair": "mohawk"}), &bodies, &mut random);
    assert_eq!(person["hair"], json!("short"));
    let person = resolve_recipe_value(&json!({"hair": "bob"}), &bodies, &mut random);
    assert_eq!(person["hair"], json!("bob"));
}

#[test]
fn an_other_eye_color_is_kept_when_given_and_not_added_otherwise() {
    let bodies = sample_bodies();
    let mut random = lcg(3);
    let mut filled = |v: Value| resolve_recipe_value(&v, &bodies, &mut random)["colors"].clone();
    assert_eq!(
        filled(json!({"colors": {"otherEye": "#6b4a2a"}}))["otherEye"],
        "#6b4a2a"
    );
    assert!(filled(json!({})).get("otherEye").is_none());
}

#[test]
fn trappings_are_kept_as_given_even_ones_no_list_knows_and_youth_only_when_given() {
    let bodies = sample_bodies();
    let mut random = lcg(3);
    let mut resolved = |v: Value| resolve_recipe_value(&v, &bodies, &mut random);
    let troll = resolved(json!({"trappings": ["moss", "flame-robe", "stone-leg", 7], "young": true}));
    assert_eq!(troll["trappings"], json!(["moss", "flame-robe", "stone-leg"]));
    assert_eq!(troll["young"], true);
    let plain = resolved(json!({"young": false}));
    assert!(plain.get("trappings").is_none());
    assert!(plain.get("young").is_none());
}

#[test]
fn a_people_is_kept_only_where_its_named_and_isnt_the_plain_one() {
    let bodies = sample_bodies();
    let mut random = lcg(3);
    let mut resolved = |v: Value| resolve_recipe_value(&v, &bodies, &mut random);
    assert_eq!(resolved(json!({"people": "orc"}))["people"], "orc");
    assert!(resolved(json!({"people": "person"})).get("people").is_none());
    assert!(resolved(json!({})).get("people").is_none());
}

#[test]
fn an_orcs_eyes_and_trappings_are_kept_only_when_given() {
    let bodies = sample_bodies();
    let mut random = lcg(3);
    let mut resolved = |v: Value| resolve_recipe_value(&v, &bodies, &mut random);
    let orc = resolved(json!({"eyeStyle": "solid", "trappings": ["muscle", "bones"]}));
    assert_eq!(orc["eyeStyle"], "solid");
    assert_eq!(orc["trappings"], json!(["muscle", "bones"]));
    assert!(resolved(json!({"eyeStyle": "ring"})).get("eyeStyle").is_none());
    assert!(resolved(json!({"eyeStyle": "starry"})).get("eyeStyle").is_none());
}

#[test]
fn an_ogres_eyes_and_trappings_are_kept() {
    let bodies = sample_bodies();
    let mut random = lcg(3);
    let mut resolved = |v: Value| resolve_recipe_value(&v, &bodies, &mut random);
    let ettin = resolved(json!({"eyeStyle": "one", "trappings": ["ettin", "fat", "log-club"]}));
    assert_eq!(ettin["eyeStyle"], "one");
    assert_eq!(ettin["trappings"], json!(["ettin", "fat", "log-club"]));
    assert_eq!(resolved(json!({"eyeStyle": "beady"}))["eyeStyle"], "beady");
}

#[test]
fn a_cultists_trappings_are_kept() {
    let bodies = sample_bodies();
    let mut random = lcg(3);
    let kept = json!(["habit", "cowl", "sewn-mouth", "tongue-arm", "no-ears"]);
    let cultist = resolve_recipe_value(&json!({"trappings": kept}), &bodies, &mut random);
    assert_eq!(cultist["trappings"], kept);
}

#[test]
fn a_reptiles_eyes_are_kept() {
    let bodies = sample_bodies();
    let mut random = lcg(3);
    let lizard = resolve_recipe_value(&json!({"eyeStyle": "slit"}), &bodies, &mut random);
    assert_eq!(lizard["eyeStyle"], "slit");
}

use serde_json::{Value, json};

use super::bodies::BodyDef;
use super::gltf::Model;
use super::look::Look;
use super::offers::{person_model, unoffered, unoffered_by};

/// A model offering `options`, each `[key, value]`, with `extras` besides.
fn model(options: &[[&str; 2]], extras: Value) -> Model {
    let mut m = Model {
        extras,
        ..Model::default()
    };
    m.extras["options"] = json!(
        options
            .iter()
            .map(|[k, v]| json!({"key": k, "value": v, "parts": [], "hides": []}))
            .collect::<Vec<_>>()
    );
    m
}

#[test]
fn a_look_is_offered_what_the_model_has_and_needs_nothing_for_its_plain_features() {
    let m = model(
        &[["hair", "short"], ["ears", "pointed"], ["trappings", "rope"]],
        json!({"sliders": {"gut": {}}}),
    );
    let look = |v: Value| Look::from_value(&v);
    assert!(unoffered(&m, &look(json!({}))).is_empty());
    assert!(
        unoffered(
            &m,
            &look(json!({"ears": "pointed", "trappings": ["rope", "gut"]}))
        )
        .is_empty()
    );
    assert!(
        unoffered(
            &m,
            &look(json!({"hair": "bald", "tusks": "none", "eyeStyle": ""}))
        )
        .is_empty()
    );
    assert_eq!(
        unoffered(
            &m,
            &look(json!({"ears": "bat", "trappings": ["hook"], "young": true}))
        ),
        ["ears=bat", "trappings=hook", "young"]
    );
}

#[test]
fn a_body_is_checked_against_the_models_its_drawn_from() {
    let person = |o: &[[&str; 2]]| model(o, json!({"presets": {"imp": {"look": {"ears": "pointed"}}}}));
    let broad = person(&[["ears", "pointed"], ["horns", "ram"]]);
    let curved = person(&[["ears", "pointed"]]);
    let wolf = model(&[], json!({"presets": {"wolf": {"look": {"tail": "bushy"}}}}));
    let models = |id: &str| match id {
        "person-broad" => Some(&broad),
        "person-curved" => Some(&curved),
        "wolf" => Some(&wolf),
        _ => None,
    };
    let body = |v: Value| BodyDef::from_value(&v);
    let check = |name: &str, v: Value| unoffered_by(name, &body(v), &models);
    // A creature on a person's skeleton is drawn on each body type's model it may have.
    assert_eq!(
        check(
            "imp",
            json!({"skeleton": "humanoid", "look": {"bodyType": ["male", "female"], "horns": ["ram", "none"]}})
        ),
        ["person-curved doesn't offer horns=ram"]
    );
    // Its preset is found in the person models, its own look over it.
    assert!(check("imp", json!({"skeleton": "humanoid", "preset": "imp"})).is_empty());
    assert_eq!(
        check(
            "imp",
            json!({"skeleton": "humanoid", "preset": "imp", "look": {"ears": "bat"}})
        ),
        ["person-broad doesn't offer ears=bat"]
    );
    // A creature's own model is built from its preset, so only what's set over it is checked.
    assert!(
        check(
            "grey",
            json!({"skeleton": "canine", "model": "wolf", "preset": "wolf"})
        )
        .is_empty()
    );
    assert_eq!(
        check(
            "grey",
            json!({"skeleton": "canine", "model": "wolf", "preset": "wolf", "look": {"tail": "thin"}})
        ),
        ["wolf doesn't offer tail=thin"]
    );
    assert!(check("wolf", json!({"skeleton": "canine", "look": {"tail": "thin"}})).is_empty());
    // A preset or model that isn't there.
    assert_eq!(
        check(
            "grey",
            json!({"skeleton": "canine", "model": "wolf", "preset": "fox"})
        ),
        ["no model it's drawn from has the preset fox"]
    );
    assert_eq!(
        check("grey", json!({"skeleton": "canine", "model": "fox"})),
        ["no package it's played among has the model fox"]
    );
}

#[test]
fn a_look_is_drawn_on_its_peoples_model_for_its_body_type() {
    assert_eq!(person_model("person", "male").as_deref(), Some("person-broad"));
    assert_eq!(
        person_model("orc", "female").as_deref(),
        Some("person-orc-curved")
    );
    assert_eq!(person_model("cult", "andro").as_deref(), Some("person-cult-even"));
    assert_eq!(person_model("orc", "dragon"), None);
}

#[test]
fn a_body_naming_its_people_is_checked_against_that_peoples_models() {
    let plain = model(&[["hair", "bun"]], json!({}));
    let orc = model(
        &[["trappings", "muscle"]],
        json!({"presets": {"brute": {"look": {}}}}),
    );
    let models = |id: &str| match id {
        "person-broad" => Some(&plain),
        "person-orc-broad" => Some(&orc),
        _ => None,
    };
    let check = |v: Value| unoffered_by("grunt", &BodyDef::from_value(&v), &models);
    let orcish = json!({"skeleton": "humanoid", "look": {"people": "orc", "trappings": ["muscle"]}});
    assert!(check(orcish).is_empty());
    // A plain body isn't drawn on the orcs' model, so what only it offers is missing.
    assert_eq!(
        check(json!({"skeleton": "humanoid", "look": {"trappings": ["muscle"]}})),
        ["person-broad doesn't offer trappings=muscle"]
    );
    // Its preset is found in its own people's models.
    let preset = json!({"skeleton": "humanoid", "preset": "brute", "look": {"people": "orc"}});
    assert!(check(preset).is_empty());
    // A people with no models in the packages.
    assert_eq!(
        check(json!({"skeleton": "humanoid", "look": {"people": "ogre"}})),
        ["no package it's played among has the model person-ogre-broad"]
    );
    assert_eq!(
        check(json!({"skeleton": "humanoid", "preset": "brute", "look": {"people": "ogre"}})),
        ["no model it's drawn from has the preset brute"]
    );
}

use serde_json::json;

use super::look::Look;
use super::rules::{body_type_of, eye_style_of, head_slider, is_person};

fn look(v: serde_json::Value) -> Look {
    Look::from_value(&v)
}

/// An orc's look, bald, with `more` set over it.
fn creature(more: serde_json::Value) -> serde_json::Value {
    let mut v = json!({"body": "orc", "hair": "bald"});
    for (k, x) in more.as_object().unwrap() {
        v[k] = x.clone();
    }
    v
}

#[test]
fn people_are_people_and_creatures_are_not() {
    assert!(is_person(&look(json!({}))));
    assert!(is_person(&look(json!({"body": "core:humanoid"}))));
    assert!(!is_person(&look(json!({"body": "orc"}))));
}

#[test]
fn a_creatures_plain_eyes_glare_and_its_head_is_a_persons_with_the_head_slider_past_its_low_end() {
    assert_eq!(eye_style_of(&look(json!({}))), "ring");
    assert_eq!(eye_style_of(&look(creature(json!({})))), "glare");
    assert_eq!(
        eye_style_of(&look(creature(json!({"eyeStyle": "beady"})))),
        "beady"
    );
    assert!((head_slider(&look(json!({"head": 0.3}))) - 0.3).abs() < 1e-6);
    // A creature's head is 0.84 of a person's; the slider's low end gives 0.88.
    let want = 0.5 - 0.16 / 0.12 * 0.5;
    assert!((head_slider(&look(creature(json!({})))) - want).abs() < 1e-4);
    // A young head's twice the size, so it's pulled twice as far.
    let young = 0.5 - 2.0 * 0.16 / 0.12 * 0.5;
    assert!((head_slider(&look(creature(json!({"young": true})))) - young).abs() < 1e-4);
    assert_eq!(head_slider(&look(json!({"young": true}))), 0.5);
    // Even a creature's biggest head, 1.12 of its own, is smaller than a person's plain one.
    let want = 0.5 - (1.0 - 1.12 * 0.84) / 0.12 * 0.5;
    assert!((head_slider(&look(creature(json!({"head": 1.0})))) - want).abs() < 1e-4);
}

#[test]
fn a_creature_with_a_bust_is_built_on_a_womans_body() {
    assert_eq!(body_type_of(&look(creature(json!({"bust": 0.3})))), "female");
    assert_eq!(body_type_of(&look(creature(json!({})))), "male");
    assert_eq!(body_type_of(&look(json!({"bust": 0.3}))), "male");
    assert_eq!(body_type_of(&look(json!({"bodyType": "andro"}))), "andro");
}

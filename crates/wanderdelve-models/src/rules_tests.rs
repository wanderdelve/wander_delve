use serde_json::json;

use super::look::Look;
use super::rules::{eye_style_of, head_size, is_person};

fn look(v: serde_json::Value) -> Look {
    Look::from_value(&v)
}

#[test]
fn people_are_people_and_creatures_are_not() {
    assert!(is_person(&look(json!({}))));
    assert!(is_person(&look(json!({"body": "core:humanoid"}))));
    assert!(!is_person(&look(json!({"body": "orc"}))));
}

#[test]
fn plain_eyes_are_rings_whoever_has_them_and_others_their_own() {
    assert_eq!(eye_style_of(&look(json!({}))), "ring");
    assert_eq!(eye_style_of(&look(json!({"body": "orc"}))), "ring");
    assert_eq!(
        eye_style_of(&look(json!({"body": "orc", "eyeStyle": "glare"}))),
        "glare"
    );
}

#[test]
fn the_head_slider_sizes_a_head_past_its_ends_and_a_young_head_is_a_plain_head_bigger() {
    let size = |v: serde_json::Value| head_size(&look(v));
    let near = |a: f32, b: f32| assert!((a - b).abs() < 1e-5, "{a} {b}");
    near(size(json!({"head": 0.5})), 1.0);
    near(size(json!({"head": 0.0})), 0.88);
    near(size(json!({"head": 1.0})), 1.12);
    // A creature's smaller head, past the low end.
    near(size(json!({"head": -0.1667})), 0.84);
    near(size(json!({"head": 0.5, "young": true})), 2.0);
    near(size(json!({"head": 0.0, "young": true})), 1.88);
}

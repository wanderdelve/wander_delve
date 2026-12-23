use serde_json::json;

use super::body::BodyMesh;
use super::look::Look;
use super::toon::{MAN, WOMAN, is_person, person_mesh, shape_of, skeleton_of};

fn look(v: serde_json::Value) -> Look {
    Look::from_value(&v)
}

/// The highest a mesh's corners reach.
fn top(mesh: &BodyMesh) -> f32 {
    mesh.positions.chunks(3).map(|p| p[1]).fold(f32::MIN, f32::max)
}

/// How far forward the torso's front reaches, near the middle, between two heights.
fn front_between(mesh: &BodyMesh, low: f32, high: f32) -> f32 {
    mesh.positions
        .chunks(3)
        .filter(|p| p[0].abs() < 0.12 && (low..high).contains(&p[1]))
        .map(|p| p[2])
        .fold(f32::MIN, f32::max)
}

#[test]
fn a_person_stands_as_tall_as_their_look() {
    for height in [5.3, 6.0, 6.4] {
        for body_type in ["male", "andro", "female"] {
            let mesh = person_mesh(&look(
                json!({"hair": "bald", "height": height, "bodyType": body_type}),
            ));
            let lowest = mesh.positions.chunks(3).map(|p| p[1]).fold(f32::MAX, f32::min);
            assert!(
                (top(&mesh) - height).abs() < 0.08,
                "{body_type} {height}: {}",
                top(&mesh)
            );
            assert!(lowest.abs() < 0.05, "{body_type}: feet at {lowest}");
        }
    }
}

#[test]
fn a_persons_two_sides_mirror_each_other() {
    let bones = skeleton_of(&shape_of(&look(json!({"bodyType": "female"}))));
    for b in bones.iter().filter(|b| b.name.ends_with("_l")) {
        let right = b.name.replace("_l", "_r");
        let r = bones.iter().find(|o| o.name == right).unwrap();
        assert_eq!([-b.at[0], b.at[1], b.at[2]], r.at, "{}", b.name);
    }
    // Each bone's parent comes before it.
    for (i, b) in bones.iter().enumerate() {
        if let Some(p) = &b.parent {
            assert!(bones[..i].iter().any(|o| &o.name == p), "{}", b.name);
        }
    }
}

#[test]
fn every_corner_is_on_its_bones_in_full() {
    let mesh = person_mesh(&look(json!({"bodyType": "female", "hair": "ponytail"})));
    let n = mesh.positions.len() / 3;
    assert_eq!(mesh.colors.len(), n * 3);
    assert_eq!(mesh.skin_index.len(), n * 4);
    assert_eq!(mesh.parts.len(), n);
    for i in 0..n {
        let sum: f32 = mesh.skin_weight[i * 4..i * 4 + 4].iter().sum();
        assert!((sum - 1.0).abs() < 1e-5);
        assert!(
            mesh.skin_index[i * 4..i * 4 + 4]
                .iter()
                .all(|&b| usize::from(b) < mesh.bones.len())
        );
    }
}

#[test]
fn only_a_womans_chest_swells() {
    let shape = |t: &str| shape_of(&look(json!({"bodyType": t})));
    assert!(shape("female").swell > 0.0);
    assert_eq!(shape("male").swell, 0.0);
    assert_eq!(shape("andro").swell, 0.0);
    // An andro body is halfway between a man's and a woman's, grown to its height.
    let (andro, half) = (shape("andro"), MAN.mix(&WOMAN, 0.5));
    let k = andro.crown / half.crown;
    assert!((andro.shoulder_width - half.shoulder_width * k).abs() < 1e-4);
    assert!((andro.torso[1][0] - half.torso[1][0] * k).abs() < 1e-4);
    // The swell stands out over the upper chest, as far as the collarbone.
    let mesh = |t: &str| person_mesh(&look(json!({"bodyType": t, "height": 5.8})));
    let (woman, andro) = (mesh("female"), mesh("andro"));
    let (low, high) = (3.6, 4.2);
    assert!(front_between(&woman, low, high) > front_between(&andro, low, high) + 0.04);
}

#[test]
fn sliders_move_a_body_from_its_types_shape() {
    let plain = shape_of(&look(json!({})));
    let broad = shape_of(&look(json!({"shoulders": 1.0, "waist": 0.0, "legs": 1.0})));
    assert!(broad.shoulder_width > plain.shoulder_width);
    assert!(broad.torso[1][0] < plain.torso[1][0]);
    // Longer legs leave the body as tall, with the rest shorter for it.
    assert!(broad.thigh / broad.crown > plain.thigh / plain.crown);
    assert_eq!(plain.crown, 6.0);
}

#[test]
fn hair_is_its_own_part_and_bald_has_none() {
    let hair_corners = |style: &str| {
        let mesh = person_mesh(&look(json!({"hair": style})));
        let hair = mesh.part_names.iter().position(|p| p == "hair").unwrap() as u16;
        mesh.parts.iter().filter(|&&p| p == hair).count()
    };
    assert_eq!(hair_corners("bald"), 0);
    let short = hair_corners("short");
    assert!(short > 0);
    for style in ["long", "ponytail", "bun", "bob"] {
        assert!(hair_corners(style) > short, "{style}");
    }
}

#[test]
fn people_are_people_and_creatures_are_not() {
    assert!(is_person(&look(json!({}))));
    assert!(is_person(&look(json!({"body": "core:humanoid"}))));
    assert!(!is_person(&look(json!({"body": "orc"}))));
}

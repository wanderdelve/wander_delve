//! Ladders: where a placed one's ends are, and where it puts you at each.

use serde_json::json;
use wanderdelve_source::placements::Spots;
use wanderdelve_source::{Chunk, Package};

use crate::Ground;
use crate::testworld::{Object, bare, ground_with, own_kind, place};

/// A ladder's kind: a rung each 2 ft up, putting you 2.5 ft in front of its foot and 2 ft behind
/// its top. Or a plain post, which isn't a ladder.
fn kind(ladder: bool) -> serde_json::Value {
    let rung =
        json!({"type": "box", "size": [3, 0.4, 0.4], "at": [0, 1, 0], "turn": [0, 0, 0], "repeat": "each"});
    let mut kind = json!({
        "footprint": {"radius": 1.5},
        "height": 2,
        "step": [0, 2, 0],
        "solid": {"pieces": [rung]},
    });
    if ladder {
        kind["ladder"] = json!({"foot": [0, 0, 2.5], "top": [0, 0, -2]});
    }
    kind
}

/// Flat ground at 10 ft with `objects` on it, of kinds "ladder" and "post".
fn with(objects: &[Object]) -> (tempfile::TempDir, Ground) {
    let mut world: Package = bare();
    world
        .lands
        .get_mut("main")
        .unwrap()
        .ground
        .insert(0, 0, Chunk::flat(40));
    own_kind(&mut world, "ladder", kind(true));
    own_kind(&mut world, "post", kind(false));
    place(&mut world, objects);
    ground_with(&mut world)
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() < 1e-6)
}

#[test]
fn an_upright_ladder_reaches_up_its_segments_and_puts_you_at_its_spots_as_it_faces() {
    let (_d, g) = with(&[
        Object {
            kind: "ladder".into(),
            x: 100.0,
            z: 100.0,
            segments: 5,
            yaw: std::f64::consts::FRAC_PI_2,
            ..Object::default()
        },
        Object {
            kind: "post".into(),
            x: 120.0,
            z: 100.0,
            segments: 5,
            ..Object::default()
        },
    ]);
    let ladders = g.ladders().unwrap();
    assert_eq!(ladders.len(), 1, "a post isn't a ladder");
    let l = &ladders[0];
    assert!(near(l.foot, [100.0, 10.0, 100.0]), "{:?}", l.foot);
    assert!(near(l.top, [100.0, 20.0, 100.0]), "{:?}", l.top);
    assert!(
        near(l.foot_spot, [102.5, 10.0, 100.0]),
        "turned to face east: {:?}",
        l.foot_spot
    );
    assert!(near(l.top_spot, [98.0, 20.0, 100.0]), "{:?}", l.top_spot);
    assert_eq!(
        l.key, "ladder:100.00,10.00,100.00",
        "where it stands, without an id"
    );
    assert!((l.steepness() - 90.0).abs() < 1e-9 && (l.length() - 10.0).abs() < 1e-9);
}

#[test]
fn a_leaning_ladder_s_top_leans_with_it_at_its_scale_and_its_own_spots_go_with_it() {
    let (_d, g) = with(&[Object {
        kind: "ladder".into(),
        x: 100.0,
        z: 100.0,
        segments: 5,
        tilt: -30.0,
        scale: 2.0,
        spots: Some(Spots {
            foot: [0.0, 0.0, 4.0],
            top: [0.0; 3],
        }),
        id: "obj12345".into(),
        settings: "{}".into(),
        ..Object::default()
    }]);
    let l = &g.ladders().unwrap()[0];
    let (rise, back) = (20.0 * 30f64.to_radians().cos(), 20.0 * 30f64.to_radians().sin());
    assert!(near(l.top, [100.0, 10.0 + rise, 100.0 - back]), "{:?}", l.top);
    assert!((l.steepness() - 60.0).abs() < 1e-6 && (l.length() - 20.0).abs() < 1e-6);
    let (up, out) = (8.0 * 30f64.to_radians().sin(), 8.0 * 30f64.to_radians().cos());
    assert!(
        near(l.foot_spot, [100.0, 10.0 + up, 100.0 + out]),
        "its own, scaled, leaning: {:?}",
        l.foot_spot
    );
    assert!(near(l.top_spot, l.top));
    assert_eq!(l.key, "ladder:obj12345");
}

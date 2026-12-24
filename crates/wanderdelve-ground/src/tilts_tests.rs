//! Placed objects tilted and spun: they block, hide and carry you where they lean.

use serde_json::json;
use wanderdelve_source::{Chunk, Package};

use crate::Ground;
use crate::testworld::{Object, bare, ground_with, own_kind, place};

/// Flat ground at 10 ft, with a box `size` [w, h, d] at (100, 100), tilted and spun by degrees.
fn with_box(size: [f64; 3], tilt: f64, spin: f64, solid: bool) -> (tempfile::TempDir, Ground) {
    let mut world: Package = bare();
    world
        .lands
        .get_mut("main")
        .unwrap()
        .ground
        .insert(0, 0, Chunk::flat(40));
    let [w, h, d] = size;
    let mut kind = json!({"footprint": {"rect": [w, d]}, "height": h, "sink": 0});
    if solid {
        kind["solid"] =
            json!({"pieces": [{"type": "box", "size": size, "at": [0, h / 2.0, 0], "turn": [0, 0, 0]}]});
    }
    own_kind(&mut world, "box00001", kind);
    place(
        &mut world,
        &[Object {
            kind: "box00001".into(),
            x: 100.0,
            z: 100.0,
            tilt,
            spin,
            ..Object::default()
        }],
    );
    ground_with(&mut world)
}

/// Whether walking along x past (100, z), on the ground, runs into something.
fn blocked_at(g: &Ground, z: f64) -> bool {
    g.enters([90.0, 10.0, z], [110.0, 10.0, z]).unwrap().is_some()
}

#[test]
fn a_tilted_post_stands_in_the_way_where_it_leans() {
    for solid in [true, false] {
        tilted_post(solid);
    }
}

/// A post with a solid of its own, or with only a footprint, which tilted becomes one.
fn tilted_post(solid: bool) {
    let (_d, upright) = with_box([1.0, 20.0, 1.0], 0.0, 0.0, solid);
    assert!(blocked_at(&upright, 100.0));
    assert!(!blocked_at(&upright, 104.0) && !blocked_at(&upright, 96.0));

    // Leaning 60° forward, toward +z, it's over the ground 4 ft out by a walker's waist.
    let (_d, forward) = with_box([1.0, 20.0, 1.0], 60.0, 0.0, solid);
    assert!(blocked_at(&forward, 104.0), "where it leans");
    assert!(!blocked_at(&forward, 96.0), "not behind");
    let (_d, back) = with_box([1.0, 20.0, 1.0], -60.0, 0.0, solid);
    assert!(blocked_at(&back, 96.0) && !blocked_at(&back, 104.0));
    // A line across where it leans, 2.3 ft up 4 ft out, as sight and the camera go, meets it.
    let across = ([90.0, 12.3, 104.0], [110.0, 12.3, 104.0]);
    assert!(!forward.passes(across.0, across.1).unwrap());
    assert!(upright.passes(across.0, across.1).unwrap());
}

#[test]
fn a_tilted_board_is_stood_on_aslant() {
    let (_d, g) = with_box([10.0, 1.0, 10.0], 10.0, 0.0, true);
    let top = |z: f64| {
        let s = g.at(100.0, z).unwrap();
        s.footholds.iter().copied().fold(f64::NEG_INFINITY, f64::max)
    };
    let (front, back) = (top(103.0), top(97.0));
    assert!(back > 10.0 && front > 10.0, "{back} and {front} are on it");
    assert!(back > front + 0.5, "its front leans down: {back} over {front}");
}

#[test]
fn a_spun_rail_turns_as_its_facing_would() {
    // 10 ft long across x, spun a quarter turn about its own up: it runs along z.
    for solid in [true, false] {
        let (_d, g) = with_box([10.0, 4.0, 1.0], 0.0, 90.0, solid);
        assert!(blocked_at(&g, 104.0), "along z, solid {solid}");
        assert!(
            g.enters([100.0, 10.0, 90.0], [100.0, 10.0, 110.0])
                .unwrap()
                .is_some(),
            "a walk along it starts outside and meets its end, solid {solid}"
        );
        assert!(
            !g.enters([96.0, 10.0, 90.0], [96.0, 10.0, 110.0])
                .unwrap()
                .is_some()
        );
    }
}

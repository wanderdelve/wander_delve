//! Repeating objects: a fence of many panels stands in the way all along it.

use serde_json::json;
use wanderdelve_source::{Chunk, Package};

use crate::testworld::{Object, bare, ground_with, own_kind, place};
use crate::{Ground, KindEntry};

/// A fence's kind: a post where it starts, a panel 4 ft along each segment, an end post past the
/// last. With a solid, or with only its footprint.
fn fence(solid: bool) -> serde_json::Value {
    let post = |x: f64, repeat: Option<&str>| {
        let mut p = json!({"type": "box", "size": [0.5, 4, 0.5], "at": [x, 2, 0], "turn": [0, 0, 0]});
        if let Some(r) = repeat {
            p["repeat"] = json!(r);
        }
        p
    };
    let panel =
        json!({"type": "box", "size": [4, 3, 0.25], "at": [2, 2, 0], "turn": [0, 0, 0], "repeat": "each"});
    let mut kind = json!({
        "footprint": {"outlines": [[[-0.25, -0.25], [4.25, -0.25], [4.25, 0.25], [-0.25, 0.25]]]},
        "height": 4,
        "step": [4, 0, 0],
    });
    if solid {
        kind["solid"] = json!({"pieces": [post(0.0, None), panel, post(4.0, Some("end"))]});
    }
    kind
}

/// Flat ground at 10 ft, with a fence of `segments` at (100, 100), running east.
fn with_fence(segments: u16, solid: bool) -> (tempfile::TempDir, Ground) {
    let mut world: Package = bare();
    world
        .lands
        .get_mut("main")
        .unwrap()
        .ground
        .insert(0, 0, Chunk::flat(40));
    own_kind(&mut world, "fence001", fence(solid));
    place(
        &mut world,
        &[Object {
            kind: "fence001".into(),
            x: 100.0,
            z: 100.0,
            segments,
            ..Object::default()
        }],
    );
    ground_with(&mut world)
}

/// Whether walking north across x, on the ground, runs into something.
fn blocked_at(g: &Ground, x: f64) -> bool {
    g.enters([x, 10.0, 90.0], [x, 10.0, 110.0]).unwrap().is_some()
}

#[test]
fn a_fence_of_five_panels_stands_in_the_way_all_along_it() {
    for solid in [true, false] {
        let (_d, one) = with_fence(1, solid);
        assert!(blocked_at(&one, 102.0), "solid {solid}");
        assert!(!blocked_at(&one, 110.0), "past one panel, solid {solid}");
        let (_d, five) = with_fence(5, solid);
        for x in [102.0, 110.0, 118.0, 119.9] {
            assert!(blocked_at(&five, x), "at {x}, solid {solid}");
        }
        assert!(!blocked_at(&five, 125.0), "past its end post, solid {solid}");
    }
}

#[test]
fn a_kind_s_solid_footprint_and_height_go_with_its_segments() {
    let entry: KindEntry = serde_json::from_value(fence(true)).unwrap();
    assert_eq!(entry.footprint_of(1), entry.footprint);
    assert_eq!(entry.footprint_of(3).outlines.len(), 3);
    assert_eq!(entry.footprint_of(3).outlines[2][1], [12.25, -0.25]);
    assert!(std::sync::Arc::ptr_eq(
        &entry.solid_of(1).unwrap(),
        &entry.solid().unwrap()
    ));
    let three = entry.solid_of(3).unwrap();
    assert!(
        std::sync::Arc::ptr_eq(&three, &entry.solid_of(3).unwrap()),
        "worked out once"
    );
    assert!(three.reach > entry.solid().unwrap().reach + 7.0);
    assert!(
        (three.thinnest - 0.25).abs() < 1e-9,
        "its panels: {}",
        three.thinnest
    );

    let mut ladder = fence(true);
    ladder["step"] = json!([0, 4.5, 0]);
    let ladder: KindEntry = serde_json::from_value(ladder).unwrap();
    assert_eq!((ladder.height_of(1), ladder.height_of(5)), (4.0, 22.0));
    assert_eq!(
        ladder.footprint_of(5).outlines.len(),
        5,
        "each where the one below is"
    );
}

#[test]
fn a_move_across_a_thin_outline_crosses_it_however_far_it_steps() {
    let entry: KindEntry = serde_json::from_value(fence(false)).unwrap();
    let mut thin = entry.footprint_of(3);
    for ring in &mut thin.outlines {
        for p in ring {
            p[1] = p[1].signum() * 0.1;
        }
    }
    let t = crate::Thing {
        x: 100.0,
        z: 100.0,
        footprint: thin,
        height: 4.0,
        ..Default::default()
    };
    assert!(!t.inside(110.0, 100.0), "too thin to be found in");
    assert!(t.crosses(110.0, 99.0, 110.0, 101.0), "across the second panel");
    assert!(!t.crosses(114.0, 99.0, 114.0, 99.9), "short of it");
    assert!(!t.crosses(120.0, 99.0, 120.0, 101.0), "past its end");
    assert!(!t.crosses(110.0, 100.0, 110.0, 102.0), "one in it walks out");
}

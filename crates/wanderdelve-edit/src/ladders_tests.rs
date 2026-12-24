use serde_json::json;
use wanderdelve_source::testing::{self, bare, own_kind};
use wanderdelve_source::{Chunk, Placement};

use crate::Editing;

/// A flat Land at 10 ft, with a 10 ft cube of stone at (100, 120), and `ladders` placed on it: a
/// ladder's kind has a rung each 2 ft up, and puts you 2.5 ft in front of its foot and 2 ft behind
/// its top.
fn with(ladders: &[Placement]) -> (tempfile::TempDir, Editing) {
    let mut world = bare();
    let land = world.lands.get_mut("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    for p in ladders {
        land.placements.add(p.clone()).unwrap();
    }
    let rung =
        json!({"type": "box", "size": [3, 0.4, 0.4], "at": [0, 1, 0], "turn": [0, 0, 0], "repeat": "each"});
    own_kind(
        &mut world,
        "ladder",
        json!({"footprint": {"radius": 1.5}, "height": 2, "step": [0, 2, 0], "solid": {"pieces": [rung]},
            "ladder": {"foot": [0, 0, 2.5], "top": [0, 0, -2]}}),
    );
    let block = json!({"type": "box", "size": [10, 10, 10], "at": [0, 5, 0], "turn": [0, 0, 0]});
    own_kind(
        &mut world,
        "block",
        json!({"footprint": {"outlines": [[[-5, -5], [5, -5], [5, 5], [-5, 5]]]}, "height": 10,
            "solid": {"pieces": [block]}}),
    );
    let mut cube = Placement::new("block", 100.0, 120.0);
    cube.by_hand = true;
    world.lands.get_mut("main").unwrap().placements.add(cube).unwrap();
    let (dir, path, _) = testing::set_with(&mut world);
    let mut e = Editing::open(&path, None).unwrap();
    e.read_biomes(&[testing::folder(), testing::stock_folder()])
        .unwrap();
    (dir, e)
}

/// A ladder of `segments` at (100, z), its front (+z, where you stand) away from the cube, its
/// top leant back toward it by -`tilt`°.
fn ladder(z: f64, segments: u16, tilt: f64) -> Placement {
    let mut p = Placement::new("ladder", 100.0, z);
    (p.segments, p.tilt, p.by_hand) = (segments, tilt, true);
    p
}

/// What's wrong with the ladders, by where each stands and in a word.
fn whys(e: &Editing) -> Vec<(String, String)> {
    let found = e.ladders_not_ready().unwrap();
    found.into_iter().map(|f| (f.id, f.why)).collect()
}

#[test]
fn a_ladder_up_to_a_ledge_with_room_at_each_end_is_ready() {
    // Its top's 10 ft up and 1 ft from the cube's face, leant back to touch it.
    let (_d, e) = with(&[ladder(127.0, 5, -5.7)]);
    assert_eq!(whys(&e), []);
}

#[test]
fn a_ladder_too_long_too_flat_or_with_nowhere_at_its_top_isnt() {
    let (_d, e) = with(&[
        ladder(50.0, 5, 0.0),
        ladder(30.0, 5, -60.0),
        ladder(10.0, 140, 0.0),
    ]);
    let at = |z: f64| format!("ladder:100.00,10.00,{z:.2}");
    let whys = whys(&e);
    let of = |z: f64| -> Vec<&str> {
        whys.iter()
            .filter(|(id, _)| *id == at(z))
            .map(|(_, w)| w.as_str())
            .collect()
    };
    assert_eq!(of(50.0), ["nowhere"], "{whys:?}");
    assert!(of(30.0).contains(&"flat"), "{whys:?}");
    assert!(of(10.0).contains(&"long"), "{whys:?}");
}

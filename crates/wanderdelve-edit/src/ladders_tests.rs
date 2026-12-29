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

#[test]
fn a_ladder_reaching_a_top_leans_toward_it_with_its_front_away_fitting_whole_segments() {
    use crate::ladders::{Reach, reaching};
    let back = reaching(2.0, [0.0, 10.0, 0.0], [0.0, 20.0, -2.0]).unwrap();
    let length = 104f64.sqrt();
    assert_eq!(
        back,
        Reach {
            turn: 0.0,
            tilt: -11.3099,
            segments: 5,
            scale: (length / 10.0 * 100.0).round() / 100.0
        }
    );
    let east = reaching(2.0, [0.0, 10.0, 0.0], [3.0, 20.0, 0.0]).unwrap();
    assert_eq!(
        (east.turn, east.segments),
        (270.0, 5),
        "facing west, away from it"
    );
    assert_eq!(
        reaching(2.0, [0.0; 3], [0.0, 9.0, 0.0]).unwrap().segments,
        5,
        "4.5 rounds up"
    );
    assert!(
        reaching(2.0, [0.0, 10.0, 0.0], [0.0, 5.0, 0.0])
            .unwrap_err()
            .contains("higher")
    );
    assert!(
        reaching(2.0, [0.0; 3], [0.0, 300.0, 0.0])
            .unwrap_err()
            .contains("longer than 256")
    );
}

#[test]
fn a_ladder_placed_to_reach_a_ledge_is_ready_and_keeps_its_own_spots() {
    let (_d, mut e) = with(&[]);
    let mut p = ladder(127.0, 1, 0.0);
    p.spots = Some(e.ladder_spots(&p, Some([0.0, 0.0, 3.0]), None).unwrap());
    let placed = e.place_ladder(p, [100.0, 20.0, 126.0]).unwrap();
    assert_eq!((placed.segments, placed.turn), (5, 0.0));
    assert!(placed.tilt < -5.0 && placed.tilt > -6.5, "{}", placed.tilt);
    assert_eq!(placed.spots.unwrap().foot, [0.0, 0.0, 3.0]);
    assert_eq!(placed.spots.unwrap().top, [0.0, 0.0, -2.0], "its kind's");
    assert_eq!(whys(&e), []);
    let post = Placement::new("block", 0.0, 0.0);
    assert!(
        e.place_ladder(post, [0.0, 20.0, 0.0])
            .unwrap_err()
            .contains("isn't a ladder")
    );
}

#[cfg(unix)]
#[test]
fn delvedit_places_a_ladder_to_reach_a_ledge_and_changes_its_spots() {
    use crate::cli_tests::{delvedit, test_packages};
    let (d, _) = with(&[]);
    let packages = test_packages(d.path());
    let (land, packages) = (d.path().join("bare"), packages.to_str().unwrap().to_string());
    let land = land.to_str().unwrap();
    let placed = delvedit(&[
        "object",
        "place",
        land,
        "--kind",
        "ladder",
        "--at",
        "100,127",
        "--reach",
        "100,20,126",
        "--top",
        "0,0,-2.5",
        "--packages",
        &packages,
    ])
    .unwrap();
    assert_eq!(placed["segments"], 5, "{placed}");
    assert_eq!(
        placed["spots"],
        json!({"foot": [0.0, 0.0, 2.5], "top": [0.0, 0.0, -2.5]})
    );
    let change = r#"{"spots": "as-kind"}"#;
    let changed = delvedit(&[
        "object",
        "change",
        land,
        "--pick",
        "100,127",
        change,
        "--packages",
        &packages,
    ])
    .unwrap();
    assert_eq!(changed[0].get("spots"), None, "{changed}");
    let why = delvedit(&[
        "object", "place", land, "--kind", "ladder", "--at", "0,0", "--top", "1,2",
    ])
    .unwrap_err();
    assert!(why.to_string().contains("X,Y,Z"), "{why}");
}

#[test]
fn a_ladder_s_ends_are_where_the_ground_stands_it_and_a_spot_dragged_there_puts_climbers_there() {
    let mut p = ladder(127.0, 5, -5.7);
    (p.turn, p.spin, p.scale) = (45.0, 10.0, 1.2);
    let (_d, mut e) = with(&[p.clone()]);
    let ends = e.ladder_ends(&p).unwrap();
    let (ground, _) = e.ground_as_edited().unwrap();
    let l = &ground.ladders().unwrap()[0];
    for (ours, its) in [
        (ends.foot, l.foot),
        (ends.top, l.top),
        (ends.foot_spot, l.foot_spot),
        (ends.top_spot, l.top_spot),
    ] {
        assert!(
            (0..3).all(|k| (ours[k] - its[k]).abs() < 1e-9),
            "{ours:?} {its:?}"
        );
    }
    let at = [ends.top[0] + 1.0, ends.top[1] + 0.5, ends.top[2] - 2.0];
    let spot = e.ladder_spot_for(&p, true, at).unwrap();
    p.spots = Some(e.ladder_spots(&p, None, Some(spot)).unwrap());
    let moved = e.ladder_ends(&p).unwrap().top_spot;
    assert!(
        (0..3).all(|k| (moved[k] - at[k]).abs() < 0.02),
        "{moved:?} {at:?}"
    );
    assert!(e.is_ladder("ladder") && !e.is_ladder("block") && !e.is_ladder("nothing"));
}

#[test]
fn a_ladder_reaching_a_top_is_shown_without_being_placed() {
    let (_d, mut e) = with(&[]);
    let shown = e
        .ladder_reaching(ladder(127.0, 1, 0.0), [100.0, 20.0, 126.0])
        .unwrap();
    assert_eq!(shown.segments, 5);
    assert_eq!(whys(&e), []);
    assert!(e.objects_near([100.0, 127.0], 2.0).is_empty(), "nothing's placed");
}

/// A loft over a 20 ft square room at (200, 200) to (220, 220), its floor 12 ft up with a clear
/// hole 4 ft square at (208, 208), and a ladder up through it from the room's floor.
fn up_through_a_loft(walkable: bool) -> (tempfile::TempDir, Editing, Placement) {
    let (d, mut e) = with(&[]);
    let room = json!([[0, 0], [20, 0], [20, 20], [0, 20]]);
    let well = json!([[8, 8], [12, 8], [12, 12], [8, 12]]);
    let loft = match walkable {
        true => json!({"id": "u", "y": 12, "height": 10, "areas": [room], "clear": [well]}),
        false => json!({"id": "u", "y": 12, "height": 10, "areas": [room]}),
    };
    let loft =
        json!({"theme": "brick", "floors": [{"id": "g", "y": 0, "height": 12, "areas": [room]}, loft]});
    let fields = crate::testing::fields(loft);
    e.package.records.insert("structures", "loft", fields).unwrap();
    e.place_structure("loft", &[200.0, 200.0], 0.0).unwrap();
    let mut foot = Placement::new("ladder", 210.0, 211.0);
    foot.by_hand = true;
    foot.at = vec![210.0, 10.0, 211.0];
    let ladder = e.place_ladder(foot, [210.0, 22.0, 209.0]).unwrap();
    (d, e, ladder)
}

#[test]
fn a_ladder_up_through_a_loft_s_clear_floor_pokes_into_nothing_and_can_be_climbed() {
    let (_d, mut e, ladder) = up_through_a_loft(true);
    let loft = e.structures_near([210.0, 210.0], 30.0).remove(0);
    assert_eq!(e.objects_inside(&loft).unwrap(), []);
    assert_eq!(whys(&e), [], "somewhere to stand at each end");
    let (_d, mut e, _) = up_through_a_loft(false);
    let loft = e.structures_near([210.0, 210.0], 30.0).remove(0);
    assert_eq!(
        e.objects_inside(&loft).unwrap().len(),
        1,
        "through a solid floor it pokes into it"
    );
    assert!(ladder.segments >= 5);
}

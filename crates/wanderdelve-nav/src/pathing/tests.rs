//! Ported from the Go server's pathing_test.go and pathing_bench_test.go. Its tests of mobs walking
//! and chasing (cm.walk) and of their minds giving up on detours are wanderdelve-combat's walk_tests.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use wanderdelve_ground::{Ground, MOB_GAP_FT};

use super::*;
use crate::ground::{KeptGround, StrideGround};
use crate::moves::stopping_at;
use crate::testing::*;

fn stride<G: NavGround>(ground: G, stride: f64, radius: f64, mob: bool) -> StrideGround<G> {
    StrideGround {
        ground,
        stride,
        radius,
        mob,
    }
}

#[test]
fn a_path_goes_through_the_gap() {
    let g = gapped();
    let (from, to) = ([80.0, 50.0, 0.0], [130.0, 50.0, 0.0]);
    let path = find_path(&g, from, to, 0.0, PATH_FAR_FT).unwrap();
    assert!(path.len() >= 2 && *path.last().unwrap() == to, "got {path:?}");
    walkable(&g, from, &path);
    assert!(
        path.iter().any(|p| p[2] >= 36.0 && p[2] <= 60.0),
        "it didn't go through the gap: {path:?}"
    );
}

#[test]
fn a_path_climbs_the_ramp() {
    let g = ramped();
    let (from, to) = ([80.0, 50.0, 60.0], [120.0, 80.0, 60.0]);
    let path = find_path(&g, from, to, 0.0, PATH_FAR_FT).expect("no path");
    walkable(&g, from, &path);
    assert_eq!(*path.last().unwrap(), to);
}

#[test]
fn a_straight_walk_is_one_place() {
    let to = [90.0, 50.0, 30.0];
    assert_eq!(
        find_path(&gapped(), [80.0, 50.0, 0.0], to, 0.0, PATH_FAR_FT),
        Some(vec![to])
    );
}

#[test]
fn there_is_no_path_through_a_wall() {
    let path = find_path(&sealed(), [80.0, 50.0, 0.0], [130.0, 50.0, 0.0], 0.0, 60.0);
    assert_eq!(path, None);
}

#[test]
fn a_path_goes_through_a_doorway() {
    let (from, to) = ([280.0, 50.0, 0.0], [320.0, 50.0, 0.0]);
    let path = find_path(&SlabGap, from, to, 0.0, PATH_FAR_FT).expect("no path");
    walkable(&SlabGap, from, &path);
}

#[test]
#[ignore = "a benchmark: how long a lost search takes"]
fn a_lost_search() {
    let start = Instant::now();
    for _ in 0..10 {
        find_path(&sealed(), [80.0, 50.0, 0.0], [130.0, 50.0, 0.0], 0.0, PATH_FAR_FT);
    }
    println!("{:?} a search", start.elapsed() / 10);
}

#[test]
fn a_path_goes_up_and_down_the_stairs() {
    let (under, over) = ([150.0, 50.0, -10.0], [120.0, 66.0, -10.0]);
    for (from, to) in [(under, over), (over, under)] {
        let path = find_path(&Storied, from, to, 0.0, PATH_FAR_FT)
            .unwrap_or_else(|| panic!("no path from {from:?}"));
        walkable(&Storied, from, &path);
        assert_eq!(*path.last().unwrap(), to, "from {from:?}");
        assert!(
            path.iter().any(|p| p[0] > 100.0 && p[0] < 148.0 && p[2] >= 8.0),
            "from {from:?}, it didn't take the stairs: {path:?}"
        );
    }
}

#[test]
fn a_big_mob_steps_across_a_ditch_a_small_one_cant() {
    let (from, to) = ([90.0, 50.0, 0.0], [110.0, 50.0, 0.0]);
    let small = find_path(&stride(ditched(), 2.0, 0.0, false), from, to, 0.0, 40.0);
    assert_eq!(small, None, "a small mob crossed the ditch");
    let big = stride(ditched(), 10.0, 0.0, false);
    let path = find_path(&big, from, to, 0.0, 40.0);
    assert_eq!(path, Some(vec![to]), "a big mob went {path:?}");
    walkable(&big, from, &path.unwrap());
    assert_eq!(
        stopping_at(&big, from, to, false),
        to,
        "walking it, the big mob stopped short"
    );
}

#[test]
fn a_stride_doesnt_climb_a_sheer_step() {
    let g = stride(stepped(), 10.0, 0.0, false);
    assert_eq!(
        find_path(&g, [90.0, 50.0, 0.0], [110.0, 54.0, 0.0], 0.0, 40.0),
        None
    );
}

/// Inside a structure, a walker takes the way through it, found for its body's radius, or where
/// there's none looks for one out and round, as it would outside; it goes straight where it can.
#[test]
fn a_path_inside_a_structure_goes_through_it() {
    let (from, to) = ([80.0, 50.0, 0.0], [130.0, 50.0, 0.0]);
    let asked = Arc::new(Mutex::new(-1.0));
    let through = vec![[90.0, 50.0, 60.0], to];
    let inside = |way: Option<Vec<[f64; 3]>>, inside: bool| InsideOf {
        ground: gapped(),
        way,
        inside,
        asked: asked.clone(),
    };
    let g = stride(
        KeptGround {
            ground: inside(Some(through.clone()), true),
            aquatic: false,
        },
        3.0,
        1.5,
        false,
    );
    let path = find_path(&g, from, to, 0.0, PATH_FAR_FT).unwrap();
    assert!(
        path.len() == 2 && path[0] == through[0] && *asked.lock().unwrap() == 1.5,
        "got {path:?}, asked for a radius of {:?}",
        asked.lock().unwrap()
    );
    let path = find_path(
        &stride(inside(None, true), 3.0, 1.5, false),
        from,
        to,
        0.0,
        PATH_FAR_FT,
    );
    assert!(path.is_some_and(|p| p.len() >= 2), "with no way inside");
    let path = find_path(
        &stride(inside(None, false), 3.0, 1.5, false),
        from,
        to,
        0.0,
        PATH_FAR_FT,
    );
    assert!(path.is_some_and(|p| p.len() >= 2), "outside");
    *asked.lock().unwrap() = -1.0;
    let path = find_path(&inside(None, true), from, [90.0, 50.0, 0.0], 0.0, PATH_FAR_FT);
    assert!(
        path.is_some_and(|p| p.len() == 1) && *asked.lock().unwrap() == -1.0,
        "a straight way went inside"
    );
}

/// A walker doesn't get into a room by a doorway a crate fills, and still gets into the others.
#[test]
fn a_path_doesnt_go_through_a_filled_doorway() {
    let crate_ = Object {
        y: Some(18.25),
        ..Object::new("built:crate001", 440.0, 448.0)
    };
    let kind = r#"{"footprint":{"rect":[2,5]},"height":3,"sink":0}"#.to_string();
    let g = stride(
        hall_world_with(&[("built:crate001", kind)], &[crate_]),
        3.0,
        1.5,
        false,
    );
    let outside = ground_at(&g, 500.0, 452.0);
    let (west, east) = ([450.0, 18.25, 450.0], [470.0, 18.25, 450.0]);
    let way = find_path(&g, outside, west, 0.0, PATH_FAR_FT);
    assert_eq!(way, None, "into the west half past the crate");
    let way = find_path(&g, outside, east, 0.0, PATH_FAR_FT);
    assert!(
        way.as_ref().is_some_and(|w| *w.last().unwrap() == east),
        "into the east half by {way:?}"
    );
    let way = find_path(&g, west, outside, 0.0, PATH_FAR_FT);
    assert_eq!(way, None, "out of the west half past the crate");
}

/// A walker goes into a structure by the entrance that leads where it's going, round the outside to
/// it if it must, and out of one by the entrance that leads out, the radius it is.
#[test]
fn a_path_goes_in_by_the_entrance_that_leads_there() {
    let g = stride(hall_world(), 3.0, 1.5, false);
    let outside = ground_at(&g, 500.0, 452.0);
    let (west, east) = ([450.0, 18.25, 450.0], [470.0, 18.25, 450.0]);
    let start = Instant::now();
    let way = find_path(&g, outside, west, 0.0, PATH_FAR_FT).unwrap_or_default();
    let took = start.elapsed();
    assert!(
        way.len() >= 3 && *way.last().unwrap() == west && west_of(&way, 440.0),
        "into the west half by {way:?}"
    );
    println!("round to the west door in {took:?}: {way:?}");
    let way = find_path(&g, outside, east, 0.0, PATH_FAR_FT).unwrap_or_default();
    assert!(
        way.last() == Some(&east) && !west_of(&way, 460.0),
        "into the east half by {way:?}"
    );
    let way = find_path(&g, west, outside, 0.0, PATH_FAR_FT).unwrap_or_default();
    assert!(
        way.last() == Some(&outside) && west_of(&way, 440.0),
        "out of the west half by {way:?}"
    );
    let way = find_path(&g, east, west, 0.0, PATH_FAR_FT).unwrap_or_default();
    assert!(west_of(&way, 440.0), "from half to half by {way:?}");
    let wide = stride(&g.ground, 3.0, 2.5, false);
    let way = find_path(&wide, outside, west, 0.0, PATH_FAR_FT);
    assert_eq!(way, None, "a walker too wide for the doors gets in");
}

/// Mobs climb what characters can't: a step 3.5 ft up and ground at 66° (too steep for a character
/// even slantwise), and stride a ditch 3 ft wide whatever their size, so a character can't climb out
/// of a mob's reach.
#[test]
fn mobs_climb_steps_and_slopes_characters_cant() {
    let rise = 4.0 * (66f64).to_radians().tan();
    for (name, ground, from, to) in [
        ("a step", riser(), [90.0, 50.0, 0.0], [110.0, 53.5, 0.0]),
        ("a slope", steep(), [90.0, 50.0, 0.0], [110.0, 50.0 + rise, 0.0]),
    ] {
        let character = stride(&ground, 3.0, 0.0, false);
        assert_eq!(
            find_path(&character, from, to, 0.0, 40.0),
            None,
            "{name}: a character went"
        );
        let mob = stride(&ground, 3.0, 0.0, true);
        let path = find_path(&mob, from, to, 0.0, 40.0).unwrap_or_default();
        assert_eq!(path.last(), Some(&to), "{name}: a mob went {path:?}");
        walkable(&mob, from, &path);
    }
    let path = find_path(
        &stride(ditched(), MOB_GAP_FT, 0.0, true),
        [90.0, 50.0, 0.0],
        [110.0, 50.0, 0.0],
        0.0,
        40.0,
    );
    assert!(
        path.is_some_and(|p| p.len() == 1),
        "a mob striding {MOB_GAP_FT} ft didn't cross the ditch"
    );
    let path = find_path(
        &stride(stepped(), 3.0, 0.0, true),
        [90.0, 50.0, 0.0],
        [110.0, 54.0, 0.0],
        0.0,
        40.0,
    );
    assert!(path.is_some_and(|p| !p.is_empty()), "a mob didn't step up 4 ft");
}

/// On open ground a mob stands on an object it steps up onto, by the object's solid: a block 3 ft
/// tall, higher than a character steps, and no higher than a mob does.
#[test]
fn a_mob_steps_onto_an_objects_top() {
    let block = Object::new("built:block001", 500.0, 480.0);
    let w = hall_world_with(&[("built:block001", block_kind(3.0))], &[block]);
    let from = ground_at(&w, 490.0, 480.0);
    let to = [500.0, from[1], 480.0];
    let s = NavGround::at(&w, 500.0, 480.0).unwrap().unwrap();
    assert!(
        s.footholds.len() == 1 && s.footholds[0] >= s.ground + crate::moves::RISER_FT,
        "no foothold on the block's top: {s:?}"
    );
    let top = s.footholds[0];
    let end = stopping_at(&stride(&w, 3.0, 0.0, false), from, to, false);
    assert!(
        horizontal(end, to) >= 1.0,
        "a character got onto the block, to {end:?}"
    );
    let end = stopping_at(&stride(&w, 3.0, 0.0, true), from, to, false);
    assert!(
        horizontal(end, to) <= 1e-6 && (end[1] - top).abs() <= 1e-6,
        "a mob got to {end:?}, not onto the block's top at {top}"
    );
}

/// A mob walks up a slab's face too steep for a character, onto the deck at its top.
#[test]
fn a_mob_walks_up_a_face_too_steep_for_a_character() {
    let (from, to) = ([90.0, 50.0, 0.0], [108.0, steep_ramp_top(), 0.0]);
    let end = stopping_at(&stride(SteepRamp, 3.0, 0.0, false), from, to, false);
    assert!(end[1] <= 51.0, "a character climbed the ramp to {end:?}");
    let end = stopping_at(&stride(SteepRamp, 3.0, 0.0, true), from, to, false);
    assert_eq!(end, to, "a mob got to {end:?}, not the deck");
}

/// The hall world with three blocks 4 ft across: one 3 ft tall at (500, 480), one 6 ft tall against
/// its east side, at (504, 480), and another 6 ft tall on its own at (530, 480).
fn blocks_world() -> TestWorld {
    hall_world_with(
        &[
            ("built:low00001", block_kind(3.0)),
            ("built:high0001", block_kind(6.0)),
        ],
        &[
            Object::new("built:low00001", 500.0, 480.0),
            Object::new("built:high0001", 504.0, 480.0),
            Object::new("built:high0001", 530.0, 480.0),
        ],
    )
}

/// A mob gets onto a block too high to step up onto from the ground by the lower one beside it, over
/// the high one's top in the plate's mesh; a character, which steps up neither, doesn't. The block on
/// its own, which nothing gets onto, isn't in the mesh.
#[test]
fn a_mob_climbs_blocks_by_the_mesh() {
    let g = blocks_world();
    let top = |x: f64| top_at(&g, x, 480.0)[1];
    let (high, lone) = ([505.0, top(505.0), 480.0], [530.0, top(530.0), 480.0]);
    assert!(
        g.ground.mesh_at(high[0], high[1], high[2]).unwrap().is_some(),
        "the high block's top isn't in the mesh"
    );
    assert_eq!(
        g.ground.mesh_at(lone[0], lone[1], lone[2]).unwrap(),
        None,
        "the lone block's top"
    );
    assert_eq!(
        g.ground.mesh_at(500.0, top(500.0), 480.0).unwrap(),
        None,
        "the low block's top"
    );
    let from = ground_at(&g, 490.0, 480.0);
    let mob = stride(&g, 3.0, 1.5, true);
    let path = find_path(&mob, from, high, 0.0, PATH_FAR_FT).unwrap_or_default();
    assert_eq!(path.last(), Some(&high), "a mob went {path:?}");
    walkable(&mob, from, &path);
    let path = find_path(&stride(&g, 3.0, 1.5, false), from, high, 0.0, PATH_FAR_FT);
    assert_eq!(path, None, "a character went");
}

/// The hall world with a block 3 ft tall at (500, 480) and one 6 ft tall `gap` ft east of it, both 4
/// ft across.
fn gap_world(gap: f64) -> TestWorld {
    hall_world_with(
        &[
            ("built:low00001", block_kind(3.0)),
            ("built:high0001", block_kind(6.0)),
        ],
        &[
            Object::new("built:low00001", 500.0, 480.0),
            Object::new("built:high0001", 504.0 + gap, 480.0),
        ],
    )
}

/// A walker strides from one block's top across the gap to a higher one's, the far top more than it
/// looks up from the bottom of the gap, when the gap is within its stride, however narrow; and one
/// with a shorter stride doesn't.
#[test]
fn a_walk_strides_a_gap_between_objects() {
    for gap in [0.5, 1.0, 2.0] {
        let g = gap_world(gap);
        let (from, to) = (top_at(&g, 500.0, 480.0), top_at(&g, 506.0 + gap, 480.0));
        let end = stopping_at(&stride(&g, 3.0, 0.0, true), from, to, false);
        assert_eq!(end, to, "a {gap} ft gap: a mob got to {end:?}");
        let path = find_path(&stride(&g, 3.0, 1.5, true), from, to, 0.0, PATH_FAR_FT).unwrap_or_default();
        assert_eq!(
            path.last(),
            Some(&to),
            "a {gap} ft gap: a mob's search went {path:?}"
        );
    }
    let g = gap_world(2.0);
    let (from, to) = (top_at(&g, 500.0, 480.0), top_at(&g, 508.0, 480.0));
    let end = stopping_at(&stride(&g, 1.5, 0.0, true), from, to, false);
    assert!(
        !(end[0] > 503.0 && end[1] > from[1]),
        "a short stride crossed a 2 ft gap, to {end:?}"
    );
}

/// A walker strides across a 3 ft gap between two decks 6 ft over the ground, walking and searching,
/// when its stride's 4 ft, and one whose stride's 2 ft goes down and round, or not at all.
#[test]
fn a_walk_strides_a_gap_between_decks() {
    let (g, top) = decks_world(3.0);
    let (from, to) = ([345.0, top, 472.0], [360.0, top, 472.0]);
    let end = stopping_at(&stride(&g, 4.0, 0.0, true), from, to, false);
    assert_eq!(end, to, "a 4 ft stride got to {end:?}");
    let path = find_path(&stride(&g, 4.0, 1.5, true), from, to, 0.0, PATH_FAR_FT);
    assert!(
        path.as_ref().is_some_and(|p| p.len() == 1),
        "a 4 ft stride's search went {path:?}"
    );
    let end = stopping_at(&stride(&g, 2.0, 0.0, true), from, to, false);
    assert_ne!(end, to, "a 2 ft stride crossed the gap");
}

/// A way to the end of a dock goes along the dock, dry, rather than swimming, where it's not much
/// longer: the way a mob chasing onto it walks, in the Go server's test of its chase.
#[test]
fn a_path_goes_along_a_dock_rather_than_swimming() {
    let g = stride(Docked, 3.0, 1.5, true);
    let (from, to) = ([250.0, 50.0, 60.0], [370.0, 51.0, 5.0]);
    let path = find_path(&g, from, to, 0.0, PATH_FAR_FT).unwrap_or_default();
    assert_eq!(path.last(), Some(&to), "got {path:?}");
    walkable(&g, from, &path);
    let mut at = from;
    for &next in &path {
        let (_, _, wet) = crate::moves::wading(&g, at, next, false, PATH_LOOK_FT, PATH_BLOCK_FT);
        assert_eq!(wet, 0.0, "it swims from {at:?} to {next:?}, in {path:?}");
        at = next;
    }
}

/// The world in testdata/world as a person-sized walker walks it, for the benchmarks.
fn plate_ground() -> StrideGround<TestWorld> {
    stride(plate_world_with(|_| {}), 3.0, 1.5, false)
}

/// Runs a search n times and says how long each took.
fn time(name: &str, n: u32, mut search: impl FnMut()) {
    let start = Instant::now();
    for _ in 0..n {
        search();
    }
    println!("{name}: {:?} a search", start.elapsed() / n);
}

/// The same lost search again, with the steps the first one walked kept.
#[test]
#[ignore = "a benchmark"]
fn a_lost_search_again() {
    let g = plate_ground();
    let (from, to) = (ground_at(&g, 256.0, 256.0), ground_at(&g, -10.0, 256.0));
    find_path(&g, from, to, 0.0, PATH_FAR_FT);
    time("a lost search again", 10, || {
        find_path(&g, from, to, 0.0, PATH_FAR_FT);
    });
}

/// A search for somewhere further off than a walker looks, which looks at all it can before it gives
/// up, each on fresh ground, with no steps kept.
#[test]
#[ignore = "a benchmark"]
fn a_lost_search_on_the_ground() {
    let g = plate_ground();
    let (from, to) = (ground_at(&g, 256.0, 256.0), ground_at(&g, -10.0, 256.0));
    assert_eq!(find_path(&g, from, to, 0.0, PATH_FAR_FT), None, "found a way");
    time("a lost search on the ground", 3, || {
        let set = wanderdelve_source::testing::fixture_set();
        let source =
            wanderdelve_world::source::Source::package(set, wanderdelve_source::testing::FIXTURE).unwrap();
        let fresh = Ground::of(Arc::new(source), "main");
        find_path(&stride(&fresh, 3.0, 1.5, false), from, to, 0.0, PATH_FAR_FT);
    });
}

/// A search round a structure, from outside one end to outside the other.
#[test]
#[ignore = "a benchmark"]
fn a_search_round_a_structure() {
    let g = stride(hall_world(), 3.0, 1.5, false);
    let (from, to) = (ground_at(&g, 430.0, 450.0), ground_at(&g, 492.0, 452.0));
    assert!(find_path(&g, from, to, 0.0, PATH_FAR_FT).is_some(), "no way");
    time("a search round a structure", 10, || {
        find_path(&g, from, to, 0.0, PATH_FAR_FT);
    });
}

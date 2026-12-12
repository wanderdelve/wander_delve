use std::collections::BTreeMap;

use wanderdelve_source::edit::Corner;
use wanderdelve_source::land::{Chunk, Ground};

use crate::ops::Op;
use crate::ridge::{Peak, jag};

/// One chunk of ground, flat at `feet`.
fn ground(feet: i32) -> Ground {
    let mut ground = Ground::default();
    ground.insert(0, 0, Chunk::flat(feet * 4));
    ground
}

/// A ridge along z 1000 from its ends at x 400 and 2000, 110 ft high from x 800 to 1600.
fn ridge(roughness: f64, seed: u64) -> Op {
    Op::Ridge {
        points: vec![
            Peak::end([400.0, 1000.0]),
            Peak::new([800.0, 1000.0], 110.0),
            Peak::new([1600.0, 1000.0], 110.0),
            Peak::end([2000.0, 1000.0]),
        ],
        roughness,
        seed,
    }
}

/// What `op` does to `ground`, run on it: the ground's new heights in feet, by corner.
fn run(op: &Op, ground: &mut Ground) -> BTreeMap<Corner, f64> {
    let out: BTreeMap<Corner, f64> = op
        .heights(ground)
        .unwrap()
        .into_iter()
        .map(|(c, h)| (c, f64::from(h) / 4.0))
        .collect();
    for (&(gx, gz), &h) in &out {
        ground.set_height(gx, gz, (h * 4.0) as i32);
    }
    out
}

fn at(ground: &Ground, x: f64, z: f64) -> f64 {
    f64::from(ground.height((x / 8.0) as i64, (z / 8.0) as i64).unwrap()) / 4.0
}

#[test]
fn a_ridge_falls_at_its_angle_each_side_until_it_meets_the_ground() {
    let mut g = ground(10);
    run(&ridge(0.0, 0), &mut g);
    assert_eq!(at(&g, 1200.0, 1000.0), 110.0, "the crest");
    assert_eq!(at(&g, 800.0, 1000.0), 110.0, "a point");
    // 40 ft out at 60°: 110 - 40 tan 60° = 40.7.
    assert_eq!(at(&g, 1200.0, 960.0), 40.75);
    assert_eq!(at(&g, 1200.0, 1040.0), 40.75);
    assert_eq!(at(&g, 1800.0, 1000.0), 60.0, "halfway down to an end");
    assert!(at(&g, 2000.0, 1000.0) <= 11.0, "an end, on the ground");
    assert_eq!(at(&g, 2040.0, 1000.0), 10.0, "past it");
    assert_eq!(
        at(&g, 1200.0, 1080.0),
        10.0,
        "past the foot, 58 ft out, the ground is left"
    );
}

#[test]
fn each_side_falls_at_its_own_angle() {
    let mut g = ground(10);
    let Op::Ridge { mut points, .. } = ridge(0.0, 0) else {
        unreachable!()
    };
    for p in points.iter_mut().skip(1) {
        p.sides = Some([30.0, 60.0]);
        p.from_sides = Some([30.0, 60.0]);
    }
    run(
        &Op::Ridge {
            points,
            roughness: 0.0,
            seed: 0,
        },
        &mut g,
    );
    // Looking east, the left is north: 110 - 40 tan 30° = 86.9.
    assert_eq!(at(&g, 1200.0, 960.0), 87.0);
    assert_eq!(at(&g, 1200.0, 1040.0), 40.75);
}

#[test]
fn a_crests_sides_turn_from_the_angles_at_one_end_to_those_at_the_other() {
    let Op::Ridge { mut points, .. } = ridge(0.0, 0) else {
        unreachable!()
    };
    points[2].from_sides = Some([30.0, 60.0]);
    let mut g = ground(10);
    run(&along(points), &mut g);
    // A quarter of the way along, 37.5°: 110 - 40 tan 37.5° = 79.3.
    assert_eq!(at(&g, 1000.0, 960.0), 79.25);
    // Three quarters, 52.5°: 110 - 40 tan 52.5° = 57.9.
    assert_eq!(at(&g, 1400.0, 960.0), 57.75);
    assert_eq!(at(&g, 1200.0, 1040.0), 40.75, "the right side at 60° all along");
}

#[test]
fn higher_ground_wins_so_crossing_ridges_merge() {
    // A hill 200 ft high beside the crest, 30 ft off it, isn't cut down.
    let mut g = ground(10);
    for gz in 128..=140 {
        for gx in 140..=160 {
            g.set_height(gx, gz, 800);
        }
    }
    run(&ridge(0.0, 0), &mut g);
    assert_eq!(at(&g, 1200.0, 1040.0), 200.0);

    let mut g = ground(10);
    run(&ridge(0.0, 0), &mut g);
    run(
        &Op::Ridge {
            points: vec![
                Peak::end([1200.0, 400.0]),
                Peak::new([1200.0, 600.0], 110.0),
                Peak::new([1200.0, 1400.0], 110.0),
                Peak::end([1200.0, 1600.0]),
            ],
            roughness: 0.0,
            seed: 0,
        },
        &mut g,
    );
    assert!(
        at(&g, 1200.0, 1000.0) <= 111.0,
        "where they cross, no higher but for rounding"
    );
    assert!(at(&g, 1200.0, 960.0) >= 110.0, "along the other's crest");
}

#[test]
fn on_a_hillside_the_uphill_foot_comes_in_closer() {
    let mut g = ground(10);
    // The ground rises to the north, 4 ft for each 8 ft, from 10 ft at the crest's line.
    for gz in 0..=512 {
        for gx in 100..=200 {
            g.set_height(gx, gz, (10 + (125 - gz as i32) * 4) * 4);
        }
    }
    run(&ridge(0.0, 0), &mut g);
    let foot = |z: i64, step: i64| {
        (1..60)
            .map(|k| z + k * step)
            .find(|&gz| (g.height(150, gz).unwrap() - g.height(150, gz + step).unwrap()).abs() <= 17)
            .map(|gz| (gz - z).abs())
            .unwrap()
    };
    assert!(
        foot(125, -1) < foot(125, 1),
        "uphill {} vs downhill {}",
        foot(125, -1),
        foot(125, 1)
    );
}

#[test]
fn roughness_makes_the_crest_jagged_between_points_and_never_at_them() {
    let mut smooth = ground(10);
    run(&ridge(0.0, 0), &mut smooth);
    let mut rough = ground(10);
    run(&ridge(10.0, 7), &mut rough);
    assert_eq!(at(&rough, 800.0, 1000.0), 110.0);
    assert_eq!(at(&rough, 1600.0, 1000.0), 110.0);
    let dips: Vec<f64> = (1..100)
        .map(|k| 800.0 + k as f64 * 8.0)
        .map(|x| at(&smooth, x, 1000.0) - at(&rough, x, 1000.0))
        .collect();
    assert!(dips.iter().all(|&d| (0.0..=10.0).contains(&d)), "{dips:?}");
    assert!(dips.iter().any(|&d| d > 2.0), "{dips:?}");
    // 800 ft in sections of 200, so joints at x 1000, 1200 and 1400, straight between.
    let dip = |x: f64| at(&smooth, x, 1000.0) - at(&rough, x, 1000.0);
    assert!((dip(1100.0) - (dip(1000.0) + dip(1200.0)) / 2.0).abs() <= 0.5);

    let mut other = ground(10);
    run(&ridge(10.0, 8), &mut other);
    assert_ne!(rough, other, "another seed, another pattern");
}

#[test]
fn a_jag_is_nothing_at_the_ends_and_straight_between_random_joints() {
    assert_eq!(jag(3, 0, 4, 0.0), 0.0);
    assert_eq!(jag(3, 0, 4, 1.0), 0.0);
    assert_eq!(jag(3, 0, 1, 0.5), 0.0, "one section has no joints");
    let joints: Vec<f64> = [0.25, 0.5, 0.75].iter().map(|&t| jag(3, 0, 4, t)).collect();
    assert!(joints.iter().all(|j| (0.0..1.0).contains(j)), "{joints:?}");
    assert!((jag(3, 0, 4, 0.375) - (joints[0] + joints[1]) / 2.0).abs() < 1e-9);
    assert_ne!(jag(3, 1, 4, 0.25), joints[0], "each crest its own");
    assert_ne!(jag(4, 0, 4, 0.25), joints[0], "each seed its own");
}

#[test]
fn a_ridge_branches_where_a_point_joins_an_earlier_one() {
    let mut branch = Peak::end([1200.0, 1800.0]);
    branch.joins = Some(2);
    let mut g = ground(10);
    run(
        &along(vec![
            Peak::end([400.0, 1000.0]),
            Peak::new([1200.0, 1000.0], 110.0),
            Peak::end([2000.0, 1000.0]),
            branch,
        ]),
        &mut g,
    );
    assert_eq!(at(&g, 1200.0, 1000.0), 110.0);
    assert_eq!(at(&g, 800.0, 1000.0), 60.0, "along the line");
    assert_eq!(at(&g, 1200.0, 1400.0), 60.0, "along the branch");

    let mut fourth = Peak::end([1200.0, 200.0]);
    fourth.joins = Some(2);
    let mut both = branch;
    both.joins = Some(2);
    let four = along(vec![
        Peak::end([400.0, 1000.0]),
        Peak::new([1200.0, 1000.0], 110.0),
        Peak::end([2000.0, 1000.0]),
        both,
        fourth,
    ]);
    assert!(
        four.check()
            .unwrap_err()
            .contains("4 crests meet at point 2: 3 at most")
    );
    let mut later = Peak::end([0.0, 0.0]);
    later.joins = Some(5);
    let ahead = along(vec![
        Peak::end([400.0, 1000.0]),
        Peak::new([800.0, 1000.0], 50.0),
        later,
    ]);
    assert!(ahead.check().unwrap_err().contains("joins a point before it"));
}

/// A ridge along `points` with no roughness.
fn along(points: Vec<Peak>) -> Op {
    Op::Ridge {
        points,
        roughness: 0.0,
        seed: 0,
    }
}

#[test]
fn a_ridge_needs_ends_on_the_ground_peaks_above_it_and_sensible_angles() {
    let (e, p) = (Peak::end, Peak::new);
    let two = along(vec![e([0.0, 0.0]), e([100.0, 0.0])]);
    assert!(two.check().unwrap_err().contains("three points"));
    let raised = along(vec![p([0.0, 0.0], 50.0), p([100.0, 0.0], 50.0), e([200.0, 0.0])]);
    assert!(
        raised
            .check()
            .unwrap_err()
            .contains("point 1 is an end, on the ground")
    );
    let flat = along(vec![e([0.0, 0.0]), e([100.0, 0.0]), e([200.0, 0.0])]);
    assert!(flat.check().unwrap_err().contains("give point 2 a height"));
    let far = along(vec![e([0.0, 0.0]), p([6000.0, 0.0], 50.0), e([6100.0, 0.0])]);
    assert!(far.check().unwrap_err().contains("a mile"));
    let mut steep = p([100.0, 0.0], 50.0);
    steep.from_sides = Some([60.0, 90.0]);
    let sheer = along(vec![e([0.0, 0.0]), steep, e([200.0, 0.0])]);
    assert!(sheer.check().unwrap_err().contains("85°"));
    let mut first = e([0.0, 0.0]);
    first.sides = Some([40.0, 40.0]);
    let sided = along(vec![first, p([100.0, 0.0], 50.0), e([200.0, 0.0])]);
    assert!(sided.check().unwrap_err().contains("no crest of its own"));
    assert!(ridge(11.0, 0).check().unwrap_err().contains("roughness"));

    let low = along(vec![
        e([400.0, 400.0]),
        p([800.0, 400.0], 5.0),
        e([1200.0, 400.0]),
    ]);
    let said = low.heights(&ground(10)).unwrap_err();
    assert!(
        said.contains("point 2 is below the ground there, 10 ft"),
        "{said}"
    );
    let off = along(vec![
        e([-400.0, 400.0]),
        p([800.0, 400.0], 50.0),
        e([1200.0, 400.0]),
    ]);
    assert!(off.heights(&ground(10)).unwrap_err().contains("point 1 is off"));
}

#[test]
fn a_ridge_reads_from_json_with_its_sides_at_60_unless_given() {
    let op: Op = serde_json::from_str(
        r#"{"op": "ridge", "points": [{"at": [0, 0]}, {"at": [100, 0], "height": 60, "sides": [40, 45], "from_sides": [50, 55]}, {"at": [200, 0]}]}"#,
    )
    .unwrap();
    let mut b = Peak::new([100.0, 0.0], 60.0);
    b.sides = Some([40.0, 45.0]);
    b.from_sides = Some([50.0, 55.0]);
    assert_eq!(op, along(vec![Peak::end([0.0, 0.0]), b, Peak::end([200.0, 0.0])]));
}

#[test]
fn the_foot_is_rounded_into_the_ground_never_below_it() {
    let mut g = ground(10);
    let changed = run(&ridge(0.0, 0), &mut g);
    assert!(changed.values().all(|&h| h > 10.0), "{changed:?}");
}

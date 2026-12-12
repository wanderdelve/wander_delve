use std::collections::BTreeMap;

use wanderdelve_source::edit::Corner;
use wanderdelve_source::land::{Chunk, Ground};

use crate::ops::Op;
use crate::ridge::{Peak, noise};

/// One chunk of ground, flat at `feet`.
fn ground(feet: i32) -> Ground {
    let mut ground = Ground::default();
    ground.insert(0, 0, Chunk::flat(feet * 4));
    ground
}

/// A ridge from x 800 to 1600 along z 1000, 110 ft high.
fn ridge(roughness: f64, seed: u64) -> Op {
    Op::Ridge {
        points: vec![
            Peak::new([800.0, 1000.0], 110.0),
            Peak::new([1600.0, 1000.0], 110.0),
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
    assert_eq!(at(&g, 1640.0, 1000.0), 40.75, "the end falls away as a cone");
    assert_eq!(
        at(&g, 1200.0, 1080.0),
        10.0,
        "past the foot, 58 ft out, the ground is left"
    );
}

#[test]
fn each_side_falls_at_its_own_angle() {
    let mut g = ground(10);
    let mut a = Peak::new([800.0, 1000.0], 110.0);
    a.left = 30.0;
    let mut b = a;
    b.at = [1600.0, 1000.0];
    run(
        &Op::Ridge {
            points: vec![a, b],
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
fn higher_ground_wins_so_crossing_ridges_merge() {
    let g = ground(200);
    assert!(
        ridge(0.0, 0).heights(&g).unwrap().is_empty(),
        "below the ground, it's buried"
    );

    let mut g = ground(10);
    run(&ridge(0.0, 0), &mut g);
    run(
        &Op::Ridge {
            points: vec![
                Peak::new([1200.0, 600.0], 110.0),
                Peak::new([1200.0, 1400.0], 110.0),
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
fn roughness_dips_the_crest_between_points_and_never_at_them() {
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

    let mut other = ground(10);
    run(&ridge(10.0, 8), &mut other);
    assert_ne!(rough, other, "another seed, another pattern");
}

#[test]
fn noise_runs_smoothly_from_0_to_1() {
    let values: Vec<f64> = (0..2000).map(|s| noise(3, f64::from(s))).collect();
    assert!(values.iter().all(|v| (0.0..=1.0).contains(v)));
    assert!(values.windows(2).all(|w| (w[0] - w[1]).abs() < 0.05));
    assert_eq!(noise(3, 123.0), noise(3, 123.0));
}

#[test]
fn a_ridge_needs_two_points_sensibly_apart_and_sensible_angles() {
    let one = Op::Ridge {
        points: vec![Peak::new([0.0, 0.0], 10.0)],
        roughness: 0.0,
        seed: 0,
    };
    assert!(one.check().unwrap_err().contains("two points"));
    let far = Op::Ridge {
        points: vec![Peak::new([0.0, 0.0], 10.0), Peak::new([6000.0, 0.0], 10.0)],
        roughness: 0.0,
        seed: 0,
    };
    assert!(far.check().unwrap_err().contains("a mile"));
    let mut steep = Peak::new([0.0, 0.0], 10.0);
    steep.right = 90.0;
    let sheer = Op::Ridge {
        points: vec![steep, Peak::new([100.0, 0.0], 10.0)],
        roughness: 0.0,
        seed: 0,
    };
    assert!(sheer.check().unwrap_err().contains("85°"));
    assert!(ridge(11.0, 0).check().unwrap_err().contains("roughness"));
}

#[test]
fn a_ridge_reads_from_json_with_its_sides_at_60_unless_given() {
    let op: Op = serde_json::from_str(
        r#"{"op": "ridge", "points": [{"at": [0, 0], "height": 50}, {"at": [100, 0], "height": 60, "left": 40, "right": 45}]}"#,
    )
    .unwrap();
    let mut b = Peak::new([100.0, 0.0], 60.0);
    b.left = 40.0;
    b.right = 45.0;
    assert_eq!(
        op,
        Op::Ridge {
            points: vec![Peak::new([0.0, 0.0], 50.0), b],
            roughness: 0.0,
            seed: 0,
        }
    );
}

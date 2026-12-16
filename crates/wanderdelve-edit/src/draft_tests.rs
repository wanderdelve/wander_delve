use wanderdelve_source::grid::Water;
use wanderdelve_source::land::{Chunk, Ground};

use crate::draft::{Draft, SEA};
use crate::ops::Op;

/// A chunk of ground flat at 10 ft, but for its western 8 squares at -20 ft under the sea, and a
/// dry hollow at -10 ft over the cells from (80, 80) to (87, 87), in one square.
fn coast() -> Ground {
    let mut ground = Ground::default();
    ground.insert(0, 0, Chunk::flat(40));
    for gz in 0..=512 {
        for gx in 0..=64 {
            ground.set_height(gx, gz, -80);
        }
    }
    for gz in 80..=88 {
        for gx in 80..=88 {
            ground.set_height(gx, gz, -40);
        }
    }
    let sea = Water {
        kind: SEA,
        level: 0,
        wet: u64::MAX,
    };
    for sz in 0..64 {
        for sx in 0..8 {
            ground.set_water(sx, sz, sea);
        }
    }
    ground
}

fn run(ground: &mut Ground, op: &Op) {
    let changes = op.changes(ground).unwrap();
    changes.make(ground, &mut Default::default());
}

fn kind_at(ground: &Ground, gx: i64, gz: i64) -> u8 {
    let d = Draft::new(ground);
    d.wet((gx, gz)).map_or(0, |w| w.kind)
}

#[test]
fn ground_lowered_by_the_sea_floods_and_runs_on_into_a_hollow_it_opens() {
    let mut g = coast();
    let inland = Op::Lower {
        at: [1600.0, 1600.0],
        radius: 80.0,
        height: 40.0,
    };
    run(&mut g, &inland);
    assert_eq!(kind_at(&g, 200, 200), 0, "closed off from the sea, it stays dry");

    // A cut from the shore to the hollow.
    run(
        &mut g,
        &Op::Ramp {
            from: [504.0, 672.0],
            to: [680.0, 672.0],
            width: 32.0,
            from_height: Some(-10.0),
            to_height: Some(-10.0),
        },
    );
    assert_eq!(kind_at(&g, 70, 83), SEA, "the cut");
    assert_eq!(kind_at(&g, 83, 83), SEA, "the hollow it opens");
    assert_eq!(kind_at(&g, 86, 86), SEA, "all of it");
    assert_eq!(kind_at(&g, 70, 100), 0);
}

#[test]
fn ground_raised_out_of_the_sea_dries() {
    let mut g = coast();
    let island = Op::Flatten {
        at: [240.0, 240.0],
        radius: 80.0,
        to: 8.0,
    };
    run(&mut g, &island);
    assert_eq!(kind_at(&g, 30, 30), 0);
    assert_eq!(kind_at(&g, 5, 30), SEA);
    assert_eq!(g.water(3, 3).unwrap().level, 0);
}

#[test]
fn the_sea_stays_out_of_a_square_with_other_water_and_comes_in_at_the_lands_edge() {
    let mut g = coast();
    let pond = Water {
        kind: 3,
        level: 20,
        wet: 1,
    };
    g.set_water(8, 2, pond);
    let cut = |x: f64, z: f64| Op::Flatten {
        at: [x, z],
        radius: 80.0,
        to: -12.0,
    };
    run(&mut g, &cut(544.0, 160.0));
    assert_eq!(g.water(8, 2), Some(pond));
    assert_eq!(kind_at(&g, 66, 25), SEA, "the square past it");

    // The far edge has no sea by it but what's all round the Land.
    run(&mut g, &cut(4096.0, 2048.0));
    assert_eq!(kind_at(&g, 511, 256), SEA);
}

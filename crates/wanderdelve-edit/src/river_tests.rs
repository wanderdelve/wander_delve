use wanderdelve_ground::plate::code_flow;
use wanderdelve_source::grid::Water;
use wanderdelve_source::land::{Chunk, Ground};

use crate::draft::{Draft, SEA, cell_at};
use crate::ops::Op;
use crate::river::{RIVER, River};

/// A chunk flat at 30 ft with a channel 64 ft wide down to 20 ft along z = 1056 (cells 128 to 135),
/// a lake at 30 ft to x = 512 and ground at 10 ft under a pond at 14 ft from x = 2048.
fn valley() -> Ground {
    let mut g = Ground::default();
    g.insert(0, 0, Chunk::flat(120));
    for gz in 128..=136 {
        for gx in 0..=256 {
            g.set_height(gx, gz, if gx <= 64 { 60 } else { 80 });
        }
    }
    for gz in 0..=512 {
        for gx in 257..=512 {
            g.set_height(gx, gz, 40);
        }
    }
    for sz in 0..64 {
        for sx in 33..64 {
            let pond = Water {
                kind: 3,
                level: 56,
                wet: u64::MAX,
            };
            g.set_water(sx, sz, pond);
        }
    }
    for sx in 0..8 {
        let lake = Water {
            kind: 2,
            level: 104,
            wet: u64::MAX,
        };
        g.set_water(sx, 16, lake);
    }
    g
}

fn river() -> River {
    serde_json::from_value(serde_json::json!({"points": [[500.0, 1056.0], [2100.0, 1056.0]]})).unwrap()
}

fn run(ground: &mut Ground, op: &Op) {
    let changes = op.changes(ground).unwrap();
    changes.make(ground, &mut Default::default());
}

fn wet(g: &Ground, x: f64, z: f64) -> Option<Water> {
    Draft::new(g).wet(cell_at([x, z]))
}

fn flow(g: &Ground, x: f64, z: f64) -> (f32, f32) {
    let (gx, gz) = cell_at([x, z]);
    let runs = g.flows(gx.div_euclid(8), gz.div_euclid(8)).unwrap_or([0; 64]);
    code_flow(i64::from(
        runs[(gz.rem_euclid(8) * 8 + gx.rem_euclid(8)) as usize],
    ))
}

#[test]
fn a_river_fills_its_channel_runs_downstream_and_stops_at_other_water() {
    let mut g = valley();
    let r = River {
        level: Some(24.0),
        ..river()
    };
    let m = r.measure(&mut Draft::new(&g)).unwrap();
    assert_eq!((m.level, m.narrowest, m.widest), (24.0, Some(80.0), Some(80.0)));
    let head = m.head.unwrap();
    assert_eq!((head.kind, head.level), ("lake", 26.0));
    let foot = m.foot.unwrap();
    assert_eq!((foot.kind, foot.level, m.drop), ("pond", 14.0, Some(10.0)));
    let fall = m.fall.unwrap();
    assert!(
        fall.at[0] > 2112.0 && fall.at[0] < 2130.0,
        "lands in the pond: {fall:?}"
    );
    assert_eq!((fall.at[1], fall.turn, fall.drop), (1056.0, 90.0, 10.0));

    run(&mut g, &Op::River(r.clone()));
    let w = wet(&g, 1000.0, 1056.0).unwrap();
    assert_eq!((w.kind, w.level), (RIVER, 96));
    assert_eq!(wet(&g, 1000.0, 1100.0), None, "the bank");
    assert_eq!(wet(&g, 480.0, 1056.0).unwrap().kind, 2, "the lake");
    assert_eq!(wet(&g, 2120.0, 1056.0).unwrap().kind, 3, "the pond");
    let (middle, side) = (flow(&g, 1000.0, 1052.0), flow(&g, 1000.0, 1028.0));
    assert!((middle.0 - 4.0).abs() < 0.3 && middle.1.abs() < 0.2, "{middle:?}");
    assert!(side.0 > 0.5 && side.0 < middle.0, "slower by the bank: {side:?}");

    // Measuring it again once it's there says the same of its foot, and not that it ends in itself.
    let again = r.measure(&mut Draft::new(&g)).unwrap();
    assert_eq!((again.foot, again.head), (m.foot, m.head));

    run(&mut g, &Op::River(River { dry: true, ..river() }));
    assert_eq!(wet(&g, 1000.0, 1056.0), None);
    assert_eq!(g.flows(15, 16), None);
    assert_eq!(wet(&g, 480.0, 1056.0).unwrap().kind, 2, "only the river");
}

#[test]
fn a_rivers_level_starts_over_its_lowest_ground_and_its_bed_cuts_through_rises() {
    let mut g = valley();
    // A bar across the channel.
    for gz in 120..=144 {
        for gx in 120..=124 {
            g.set_height(gx, gz, 120);
        }
    }
    let r = River {
        points: vec![[600.0, 1056.0], [1800.0, 1056.0]],
        ..river()
    };
    let m = r.measure(&mut Draft::new(&g)).unwrap();
    assert_eq!(m.level, 24.0, "4 ft over the lowest");
    assert!(m.dry > 700.0, "the bar holds its water up: {m:?}");
    assert_eq!((m.foot, m.cut, m.fall), (None, None, None));

    let dug = River { bed: Some(4.0), ..r };
    let m = dug.measure(&mut Draft::new(&g)).unwrap();
    assert_eq!((m.dry, m.cut), (0.0, Some(10.0)));
    run(&mut g, &Op::River(dug.clone()));
    assert!(wet(&g, 976.0, 1056.0).is_some());
    assert_eq!(g.height(122, 132), Some(80));

    let deep = River {
        level: Some(-20.0),
        ..dug
    };
    let refused = Op::River(deep).changes(&g).unwrap_err();
    assert!(refused.contains("under the ground"), "{refused}");
}

#[test]
fn a_river_keeps_the_sea_out_of_the_bed_it_digs_to_it() {
    let mut g = Ground::default();
    g.insert(0, 0, Chunk::flat(16));
    for gz in 0..=512 {
        for gx in 0..=64 {
            g.set_height(gx, gz, -80);
        }
    }
    let sea = Water {
        kind: SEA,
        level: 0,
        wet: u64::MAX,
    };
    for sz in 0..64 {
        for sx in 0..8 {
            g.set_water(sx, sz, sea);
        }
    }
    let r = River {
        points: vec![[1600.0, 1056.0], [400.0, 1056.0]],
        level: Some(1.0),
        bed: Some(5.0),
        ..river()
    };
    run(&mut g, &Op::River(r));
    assert_eq!(wet(&g, 1000.0, 1056.0).unwrap().kind, RIVER);
    assert_eq!(wet(&g, 540.0, 1056.0).unwrap().kind, RIVER);
    assert_eq!(wet(&g, 480.0, 1056.0).unwrap().kind, SEA);
}

#[test]
fn a_channel_follows_the_ground_down_and_never_climbs() {
    let mut g = Ground::default();
    g.insert(0, 0, Chunk::flat(0));
    for gz in 0..=512 {
        for gx in 0..=512 {
            let bump = if (150..=160).contains(&gx) { 24 } else { 0 };
            g.set_height(gx, gz, 400 - gx as i32 / 4 + bump);
        }
    }
    let dig = |max_depth: f64| Op::Dig {
        points: vec![[800.0, 1600.0], [2000.0, 1600.0]],
        width: 16.0,
        depth: 3.0,
        max_depth,
    };
    assert!(dig(5.0).changes(&g).unwrap_err().contains("past 5 ft"));
    let before = g.height(120, 260).unwrap();
    run(&mut g, &dig(20.0));
    let floor: Vec<i32> = (102..248).map(|gx| g.height(gx, 200).unwrap()).collect();
    assert!(floor.windows(2).all(|w| w[1] <= w[0]), "{floor:?}");
    assert_eq!(g.height(120, 200), Some(400 - 30 - 12));
    assert_eq!(g.height(120, 260), Some(before), "off it");
    let bank = g.height(155, 202).unwrap() - g.height(155, 200).unwrap();
    assert!(
        (bank - 32).abs() <= 4,
        "8 ft out from the floor's edge, 8 ft up: {bank}"
    );
}

#[test]
fn what_cant_be_a_river_is_refused() {
    let no = |r: River, says: &str| {
        let e = Op::River(r).check().unwrap_err();
        assert!(e.contains(says), "{e}");
    };
    no(
        River {
            reach: 4.0,
            ..river()
        },
        "reach",
    );
    no(
        River {
            speed: 16.0,
            ..river()
        },
        "speed",
    );
    no(
        River {
            speed: 0.0,
            ..river()
        },
        "speed",
    );
    no(
        River {
            bed: Some(21.0),
            ..river()
        },
        "bed",
    );
    no(
        River {
            dry: true,
            bed: Some(2.0),
            ..river()
        },
        "dry",
    );
    no(
        River {
            level: Some(f64::NAN),
            ..river()
        },
        "level",
    );
    no(
        River {
            points: vec![[0.0, 0.0]],
            ..river()
        },
        "2 points",
    );
    no(
        River {
            points: vec![[0.0, 0.0]; 2],
            ..river()
        },
        "apart",
    );
    no(
        River {
            points: vec![[0.0, 0.0], [1e7, 1e7]],
            ..river()
        },
        "too big",
    );
    let dry = River { dry: true, ..river() };
    assert!(dry.measure(&mut Draft::new(&valley())).is_err());
    let high = River {
        level: Some(5.0),
        ..river()
    };
    assert!(
        Op::River(high)
            .changes(&valley())
            .unwrap_err()
            .contains("lower than the water's level")
    );
    let op = serde_json::json!({"op": "river", "points": [[0, 0], [100, 0]], "depth": 3});
    assert!(
        serde_json::from_value::<Op>(op).is_err(),
        "a field it doesn't know"
    );
}

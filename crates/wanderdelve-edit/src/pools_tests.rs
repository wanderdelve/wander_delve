use std::collections::BTreeSet;

use wanderdelve_source::grid::Water;
use wanderdelve_source::land::{Chunk, Ground};

use crate::draft::Draft;
use crate::ops::{Changes, Op};
use crate::water::Kind;

fn flat() -> Ground {
    let mut g = Ground::default();
    g.insert(0, 0, Chunk::flat(80));
    g
}

fn scatter(count: u32, seed: u32) -> Op {
    Op::Pools {
        at: [2000.0, 2000.0],
        radius: 600.0,
        count,
        size: 80.0,
        seed,
        kind: Some(Kind::Swamp),
    }
}

fn wet_cells(c: &Changes) -> u32 {
    c.water.iter().map(|(_, w)| w.wet.count_ones()).sum()
}

#[test]
fn pools_are_dug_in_the_circle_and_hold_water_a_foot_under_their_rims() {
    let mut g = flat();
    let c = scatter(8, 1).changes(&g).unwrap();
    assert_eq!(c, scatter(8, 1).changes(&g).unwrap(), "the same for a seed");
    assert_ne!(c, scatter(8, 2).changes(&g).unwrap());
    assert!(wet_cells(&c) > 150, "{}", wet_cells(&c));
    assert!(
        c.heights.iter().all(|&(_, h)| (62..80).contains(&h)),
        "only dug, and not deep"
    );
    for &((gx, gz), _) in &c.heights {
        let d = (gx as f64 * 8.0 - 2000.0).hypot(gz as f64 * 8.0 - 2000.0);
        assert!(d < 640.0, "{gx},{gz}");
    }
    for (_, w) in &c.water {
        assert_eq!((w.kind, w.level), (4, 76));
    }
    c.make(&mut g, &mut Default::default());

    // More keep off those there.
    let more = scatter(8, 1).changes(&g).unwrap();
    let before: BTreeSet<_> = c.heights.iter().map(|h| h.0).collect();
    let both = more.heights.iter().filter(|h| before.contains(&h.0)).count();
    assert!(both * 10 < before.len(), "{both}");
}

#[test]
fn a_pool_beside_other_water_takes_its_level_or_stays_dry() {
    let beside = |level: i32| {
        let mut g = flat();
        // A puddle in the corner of every square.
        for sz in 0..64 {
            for sx in 0..64 {
                let pond = Water {
                    kind: 3,
                    level,
                    wet: 1,
                };
                g.set_water(sx, sz, pond);
            }
        }
        let c = scatter(40, 3).changes(&g).unwrap();
        assert!(!c.heights.is_empty());
        for (_, w) in &c.water {
            assert_eq!((w.kind, w.level), (3, level));
        }
        wet_cells(&c) as usize - c.water.len()
    };
    assert!(beside(74) > 0, "lower water's level");
    assert_eq!(beside(90), 0, "higher water");
}

#[test]
fn pools_keep_off_steep_ground_and_the_lands_edge() {
    let mut g = flat();
    for gz in 0..=512 {
        for gx in 0..=512 {
            g.set_height(gx, gz, 16 * gx as i32);
        }
    }
    assert_eq!(scatter(8, 1).changes(&g).unwrap(), Changes::default());
    let off = Op::Pools {
        at: [-3000.0, 0.0],
        radius: 300.0,
        count: 8,
        size: 48.0,
        seed: 1,
        kind: None,
    };
    assert_eq!(off.changes(&flat()).unwrap(), Changes::default());
}

#[test]
fn what_cant_be_pools_is_refused() {
    let no = |says: &str, value: serde_json::Value| {
        let mut op = serde_json::json!({"op": "pools", "at": [0, 0], "radius": 100});
        op.as_object_mut()
            .unwrap()
            .extend(value.as_object().unwrap().clone());
        let op: Op = serde_json::from_value(op).unwrap();
        let e = op.check().unwrap_err();
        assert!(e.contains(says), "{e}");
    };
    no("radius", serde_json::json!({"radius": 0}));
    no("count", serde_json::json!({"count": 0}));
    no("size", serde_json::json!({"size": 20}));
}

#[test]
fn pools_that_dont_say_are_ponds_where_no_biome_is_known() {
    assert!(Draft::new(&flat()).wet((0, 0)).is_none());
    let op: Op =
        serde_json::from_value(serde_json::json!({"op": "pools", "at": [2000, 2000], "radius": 400}))
            .unwrap();
    let c = op.changes(&flat()).unwrap();
    assert!(!c.water.is_empty() && c.water.iter().all(|(_, w)| w.kind == 3));
}

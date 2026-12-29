use std::sync::Arc;

use wanderdelve_ground::{Placement, Structure};

use crate::ground::holes::{HOLES_FT, HolesWorker, Mask, mask_round};
use crate::ground::loader::Shared;
use crate::ground::tiles::TileSource;

fn square(x0: f64, z0: f64, side: f64) -> Vec<[f64; 2]> {
    vec![[x0, z0], [x0 + side, z0], [x0 + side, z0 + side], [x0, z0 + side]]
}

#[test]
fn a_mask_leaves_out_its_footprints_but_for_their_holes() {
    let mask = Mask::of(
        &[square(100.0, 100.0, 30.0)],
        &[square(110.0, 110.0, 10.0)],
        [100.0, 100.0],
    );
    assert_eq!(mask.corner, [100.0 - HOLES_FT / 2.0, 100.0 - HOLES_FT / 2.0]);
    assert!(mask.at(101.0, 101.0) && mask.at(129.0, 120.0));
    assert!(!mask.at(115.0, 115.0), "the courtyard's ground is drawn");
    assert!(!mask.at(99.0, 101.0) && !mask.at(131.0, 101.0));
    // Far outside the mask, nothing's left out.
    assert!(!mask.at(5000.0, 5000.0));
}

#[test]
fn with_no_footprints_a_mask_is_empty() {
    let mask = Mask::of(&[], &[], [0.0, 0.0]);
    assert!(mask.data.is_empty());
    assert!(!mask.at(0.0, 0.0));
}

/// A source with one 20 ft square structure anchored at (200, 0, 300), turned a quarter, till its
/// version's 1.
#[derive(Default)]
struct Placed(std::sync::atomic::AtomicU64);

impl TileSource for Placed {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        None
    }

    fn structures_version(&self) -> u64 {
        self.0.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn plate_structures(&self, px: i64, pz: i64) -> Vec<(Placement, Arc<Structure>)> {
        if (px, pz) != (0, 0) || self.structures_version() > 0 {
            return Vec::new();
        }
        let plan: Structure = serde_json::from_value(serde_json::json!({
            "floors": [{"id": "g", "y": 0, "height": 10, "areas": [[[0, 0], [20, 0], [20, 10], [0, 10]]]}]
        }))
        .unwrap();
        let placement = Placement {
            at: [200.0, 0.0, 300.0],
            turn: 90.0,
            ..Default::default()
        };
        vec![(placement, Arc::new(plan))]
    }
}

#[test]
fn a_placed_structures_footprint_is_turned_with_it() {
    let source: Shared = Arc::new(Placed::default());
    let mask = mask_round(&source, [200.0, 300.0]);
    // Turned a quarter, x toward z: its 20 ft runs south, its 10 ft west.
    assert!(mask.at(195.0, 315.0));
    assert!(!mask.at(215.0, 305.0));
}

#[test]
fn the_worker_makes_a_mask_round_where_the_camera_is_and_again_once_its_moved() {
    let source: Shared = Arc::new(Placed::default());
    let mut worker = HolesWorker::new(source);
    worker.follow(200.0, 300.0);
    assert!(worker.busy());
    let mask = loop {
        if let Some(mask) = worker.take() {
            break mask;
        }
        std::thread::yield_now();
    };
    assert!(!worker.busy() && mask.at(195.0, 315.0));
    // A little way off, it keeps the one it has.
    worker.follow(250.0, 300.0);
    assert!(!worker.busy());
    worker.follow(400.0, 300.0);
    assert!(worker.busy());
}

#[test]
fn the_worker_makes_its_mask_again_once_the_structures_have_changed() {
    let source = Arc::new(Placed::default());
    let mut worker = HolesWorker::new(source.clone());
    let mut mask = || {
        worker.follow(200.0, 300.0);
        let mut last = None;
        while worker.busy() {
            last = worker.take().or(last);
            std::thread::yield_now();
        }
        last
    };
    assert!(mask().unwrap().at(195.0, 315.0));
    assert!(mask().is_none(), "nothing's changed");
    source.0.store(1, std::sync::atomic::Ordering::Relaxed);
    assert!(!mask().unwrap().at(195.0, 315.0), "it's been taken away");
}

/// Placed's structure, with the ground 30 ft over its anchor, as in a cavern under a hill.
struct Buried(Placed);

impl TileSource for Buried {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        None
    }

    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(30.0)
    }

    fn plate_structures(&self, px: i64, pz: i64) -> Vec<(Placement, Arc<Structure>)> {
        self.0.plate_structures(px, pz)
    }
}

#[test]
fn a_structure_buried_in_a_cave_leaves_the_ground_drawn_over_it() {
    let source: Shared = Arc::new(Buried(Placed::default()));
    let mask = mask_round(&source, [200.0, 300.0]);
    assert!(!mask.at(195.0, 315.0));
}

/// A join's block standing bare of the ground from (300, 400) to (320, 410).
struct Bare;

impl TileSource for Bare {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        None
    }

    fn bare_joins(&self) -> Vec<Vec<[f64; 2]>> {
        vec![vec![
            [300.0, 400.0],
            [320.0, 400.0],
            [320.0, 410.0],
            [300.0, 410.0],
        ]]
    }
}

#[test]
fn the_ground_gives_way_where_a_join_stands_bare_of_it() {
    let source: Shared = Arc::new(Bare);
    let mask = mask_round(&source, [300.0, 400.0]);
    assert!(mask.at(310.0, 405.0));
    assert!(!mask.at(330.0, 405.0));
}

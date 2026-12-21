//! The ground of the fixture World (testdata/packages/fixture-world, made from the Go server's
//! fixture world, which the old client's own code wrote): moves into slabs, objects,
//! trees and cave rock, and standing on objects.

use std::sync::Arc;

use wanderdelve_ground::{Blocking, Ground, Thing};

fn ground() -> Ground {
    let set = wanderdelve_source::testing::fixture_set();
    let source =
        wanderdelve_world::source::Source::package(set, wanderdelve_source::testing::FIXTURE).unwrap();
    Ground::of(Arc::new(source), "main")
}

/// The fixture World's ground's height, as the old client's script that made it had it.
fn height_at_fixture(x: f64, z: f64) -> f64 {
    let mut h = 20.0 + 15.0 * (x / 180.0).sin() + 10.0 * (z / 140.0).cos();
    if x > 600.0 {
        h += ((x - 600.0) * 3.0).min(60.0);
    }
    let d = (x - 300.0).hypot(z - 300.0);
    if d < 110.0 {
        h -= 25.0 * (1.0 - d / 110.0);
    }
    (h * 4.0 + 0.5).floor() / 4.0 // as JavaScript rounds
}

#[test]
fn stops_moves_into_slabs() {
    let g = ground();
    let floor = height_at_fixture(100.0, 500.0) + 1.0;
    for (name, from, to, want) in [
        (
            "through the wall",
            [104.0, floor, 502.0],
            [104.0, floor, 496.0],
            Some("a slab"),
        ),
        (
            "through the doorway",
            [112.0, floor, 502.0],
            [112.0, floor, 496.0],
            None,
        ),
        (
            "across the floor",
            [102.0, floor, 502.0],
            [108.0, floor, 508.0],
            None,
        ),
        (
            "out of a wall it's in",
            [104.0, floor, 499.5],
            [104.0, floor, 502.0],
            None,
        ),
    ] {
        assert_eq!(g.enters(from, to).unwrap().as_deref(), want, "{name}");
    }
}

#[test]
fn ground_is_the_same_each_time_and_from_many_threads() {
    let g = Arc::new(ground());
    let first = g.at(300.0, 300.0).unwrap();
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let g = g.clone();
            std::thread::spawn(move || g.at(300.0, 300.0).unwrap())
        })
        .collect();
    for h in handles {
        assert_eq!(h.join().unwrap().ground, first.ground);
    }
}

#[test]
fn stands_on_objects() {
    let g = ground();
    let shed = g.height_at(200.0, 600.0).unwrap().unwrap();
    let s = g.at(200.0, 600.0).unwrap();
    assert!(
        s.footholds.iter().any(|y| (y - (shed + 3.0)).abs() < 0.5),
        "footholds over the shed at {shed}: {:?}",
        s.footholds
    );
    let at = s.stand(shed + 3.5, 2.5).expect("stands").at;
    assert!((at - (shed + 3.0)).abs() <= 0.5, "stands at {at}");
}

/// A tree in the fixture away from other things.
fn first_tree(g: &Ground) -> Thing {
    for tz in 0..=2 {
        for tx in 0..=2 {
            let things = g.things_in_tile(tx, tz).unwrap();
            let alone = |th: &Thing| {
                !things.iter().any(|o| {
                    (o.x != th.x || o.z != th.z) && (o.x - th.x).abs() < 14.0 && (o.z - th.z).abs() < 14.0
                })
            };
            if let Some(th) = things
                .iter()
                .find(|th| th.kind == "stock-objects:b09i95cn" && alone(th))
            {
                return th.clone();
            }
        }
    }
    panic!("no tree on its own")
}

#[test]
fn stops_moves_into_things() {
    let g = ground();
    let tree = first_tree(&g);
    let y = g.height_at(tree.x, tree.z).unwrap().unwrap();
    let away = tree.footprint.circle + 4.0;
    let shed = g.height_at(200.0, 600.0).unwrap().unwrap();
    let side = tree.z + tree.footprint.circle + 1.0;
    let over = y + tree.height + 1.0;
    for (name, from, to, want) in [
        (
            "through a tree",
            [tree.x - away, y, tree.z],
            [tree.x + away, y, tree.z],
            Some(format!("a {}", tree.kind)),
        ),
        (
            "past a tree",
            [tree.x - away, y, side],
            [tree.x + away, y, side],
            None,
        ),
        (
            "over a tree, on a bridge above its top",
            [tree.x - away, over, tree.z],
            [tree.x + away, over, tree.z],
            None,
        ),
        (
            "through a shed",
            [196.0, shed, 600.0],
            [204.0, shed, 600.0],
            Some("a shed0001".into()),
        ),
        (
            "over a shed",
            [196.0, shed + 10.0, 600.0],
            [204.0, shed + 10.0, 600.0],
            None,
        ),
    ] {
        assert_eq!(g.enters(from, to).unwrap(), want, "{name}");
    }
}

/// A tree's low-blocking: its trunk stands in the way only within 6 ft of the ground under it.
#[test]
fn low_blocking_trees() {
    let g = ground();
    let tree = first_tree(&g);
    assert!(
        tree.blocking == Blocking::Low && tree.seated && tree.ceiling >= tree.bottom + 6.0,
        "tree: {:?}, seated {}, ceiling {} over bottom {}",
        tree.blocking,
        tree.seated,
        tree.ceiling,
        tree.bottom
    );
    let across = |y: f64| {
        g.enters([tree.x - 4.0, y, tree.z], [tree.x + 4.0, y, tree.z])
            .unwrap()
    };
    assert_eq!(
        across(tree.bottom),
        Some(format!("a {}", tree.kind)),
        "at its foot"
    );
    assert_eq!(across(tree.ceiling + 1.0), None, "over its ceiling");
}

#[test]
fn stops_moves_into_cave_rock() {
    let g = ground();
    let rock = Some(wanderdelve_ground::CAVE_ROCK.to_string());
    for (name, from, to, want) in [
        (
            "across the domed cave",
            [545.0, -20.0, 425.0],
            [555.0, -20.0, 435.0],
            None,
        ),
        (
            "out through its wall",
            [550.0, -20.0, 450.0],
            [550.0, -20.0, 470.0],
            rock.clone(),
        ),
        ("down the tunnel", [535.0, 4.7, 325.0], [540.0, -3.8, 350.0], None),
        (
            "in through the mouth",
            [530.0, 17.5, 296.0],
            [531.3, 12.1, 301.7],
            None,
        ),
        (
            "out of rock it's in",
            [550.0, -20.0, 470.0],
            [550.0, -20.0, 450.0],
            None,
        ),
        (
            "over the ground",
            [520.0, 14.0, 460.0],
            [530.0, 14.0, 470.0],
            None,
        ),
        (
            "over a rise the straight line cuts under",
            [132.0, 18.25, 530.0],
            [144.0, 22.75, 530.0],
            None,
        ),
        (
            "down into the ground",
            [520.0, 14.0, 460.0],
            [530.0, 0.0, 470.0],
            rock.clone(),
        ),
    ] {
        assert_eq!(g.enters(from, to).unwrap(), want, "{name}");
    }
}

/// A tree whose footprint reaches past the world's edge stands on the ground there is, not on the
/// nothing past it.
#[test]
fn trees_on_the_worlds_edge_stand_on_its_ground() {
    let g = ground();
    let tree = g
        .things_in_tile(0, 0)
        .unwrap()
        .into_iter()
        .find(|t| (t.x - 312.5).abs() < 0.1 && (t.z - 4.5).abs() < 0.1)
        .expect("the fixture's tree by the edge");
    let under = g.height_at(tree.x, tree.z).unwrap().unwrap();
    assert!(
        (tree.bottom - under).abs() < 1.0,
        "stands at {} on ground at {under}",
        tree.bottom
    );
}

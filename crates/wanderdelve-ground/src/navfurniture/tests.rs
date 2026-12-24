//! The Go server's navfurniture_test.go.

use super::*;
use crate::navsearch::tests::{FixtureThing, NAV_HALL, nav_hall_world_with};
use crate::testworld::{Object, height_at_fixture};

/// A crate w by d ft and 3 tall standing at continent (x, z) on the hall's floor.
fn nav_crate(x: f64, z: f64, w: f64, d: f64) -> FixtureThing {
    FixtureThing {
        object: Object {
            kind: format!("crate{w}x{d}").replace('.', "p"),
            x,
            z,
            y: Some(height_at_fixture(460.0, 450.0)),
            scale: 1.0,
            ..Default::default()
        },
        footprint: format!(r#"{{"rect":[{w},{d}]}}"#),
        height: 3.0,
    }
}

/// Checks each leg of a way, from `from`, is clear of the things standing near it.
fn nav_clear(g: &Ground, from: [f64; 3], way: &[[f64; 3]], radius: f64) {
    let mut at = from;
    for &p in way {
        let things = g
            .things_near(
                (at[0] + p[0]) / 2.0,
                (at[2] + p[2]) / 2.0,
                horizontal3(at, p) / 2.0 + radius,
                at[1],
            )
            .unwrap();
        assert!(
            !nav_blocked(&things, at, p, radius),
            "the way {way:?} runs into something from {at:?} to {p:?}"
        );
        at = p;
    }
}

/// How long a way is, from `from`, along the ground.
fn nav_long(from: [f64; 3], way: &[[f64; 3]]) -> f64 {
    let (mut total, mut at) = (0.0, from);
    for &p in way {
        total += horizontal3(at, p);
        at = p;
    }
    total
}

/// A way through a room goes round a crate standing in its way, and no further.
#[test]
fn goes_round_furniture() {
    let (_dir, g) = nav_hall_world_with(NAV_HALL, &[nav_crate(450.0, 450.0, 4.0, 4.0)]);
    let floor = height_at_fixture(460.0, 450.0);
    let (from, to) = ([443.0, floor, 450.0], [457.0, floor, 450.0]);
    let (way, inside) = g.way_inside(from, to, 1.0).unwrap();
    assert!(inside, "not inside");
    let way = way.expect("no way round");
    assert!(
        way.len() >= 2 && *way.last().unwrap() == to,
        "goes straight through it: {way:?}"
    );
    nav_clear(&g, from, &way, 1.0);
    let length = nav_long(from, &way);
    assert!(length <= 20.0, "the way round is {length:.1} ft long: {way:?}");
    let (way, _) = g.way_inside(from, [443.0, floor, 455.0], 1.0).unwrap();
    assert_eq!(
        way.as_ref().map(Vec::len),
        Some(1),
        "a way the crate's not in turns: {way:?}"
    );
    let (way, _) = g.way_inside(from, [447.5, floor, 450.0], 1.0).unwrap();
    assert_eq!(
        way.as_ref().map(Vec::len),
        Some(1),
        "a way to stand against the crate turns: {way:?}"
    );
}

/// A hall split down the middle by a wall with two doors in it, one from z 3 to 7 and one from 13
/// to 17.
const NAV_TWO_DOORS: &str = r#"{"id": "stru0001", "floors": [{"id": "g", "height": 10,
    "areas": [[[0, 0], [40, 0], [40, 20], [0, 20]]],
    "walls": [
        {"from": [0, 0], "to": [40, 0]}, {"from": [40, 0], "to": [40, 20]},
        {"from": [40, 20], "to": [0, 20]}, {"from": [0, 20], "to": [0, 0]},
        {"from": [20, 0], "to": [20, 20], "openings": [
            {"kind": "door", "along": 3, "width": 4, "height": 8},
            {"kind": "door", "along": 13, "width": 4, "height": 8}]}]}]}"#;

/// A doorway a crate blocks outright is closed to walkers that wide, and the way goes by the other.
#[test]
fn shuts_a_blocked_doorway() {
    let (_dir, g) = nav_hall_world_with(NAV_TWO_DOORS, &[nav_crate(460.0, 455.0, 3.0, 5.0)]);
    let floor = height_at_fixture(460.0, 450.0);
    // clear of the fixture's tree at (467.5, 454.5)
    let (from, to) = ([450.0, floor, 456.0], [475.0, floor, 450.0]);
    let (way, inside) = g.way_inside(from, to, 1.0).unwrap();
    assert!(inside, "not inside");
    let way = way.expect("no way by the other door");
    nav_clear(&g, from, &way, 1.0);
    assert!(
        way.iter().any(|p| p[2] < 448.0),
        "doesn't go by the other door: {way:?}"
    );
    let shut: Vec<_> = g.shut.by.lock().unwrap().clone().into_iter().collect();
    assert_eq!(shut.len(), 1, "closed {shut:?}");
    for ((placement, room), narrowest) in &shut {
        assert!(
            g.shut.shut(placement, *room, 1.0) && !g.shut.shut(placement, *room, 0.5) && *narrowest == 1.0,
            "closed {placement} {room} to {narrowest}"
        );
    }
    let (again, _) = g.way_inside(from, to, 1.0).unwrap();
    assert_eq!(
        again.as_ref().map(Vec::len),
        Some(way.len()),
        "goes another way once it's closed: {way:?}, then {again:?}"
    );
}

/// A walker boxed in by furniture finds no way, and closes none of the doorways it'd go through,
/// since there's room in them.
#[test]
fn blocked_in_a_room() {
    let (_dir, g) = nav_hall_world_with(NAV_TWO_DOORS, &[nav_crate(445.0, 450.0, 1.0, 20.5)]);
    let floor = height_at_fixture(460.0, 450.0);
    for to in [[450.0, floor, 450.0], [475.0, floor, 450.0]] {
        let (way, inside) = g.way_inside([442.0, floor, 450.0], to, 1.0).unwrap();
        assert!(
            inside && way.is_none(),
            "got past a crate wall to wall to {to:?}: {way:?}"
        );
    }
    let shut = g.shut.by.lock().unwrap().clone();
    assert!(shut.is_empty(), "closed {shut:?}");
}

/// A corridor 240 ft long and 24 wide, open at neither end.
const NAV_CORRIDOR: &str = r#"{"id": "stru0001", "floors": [{"id": "g", "height": 10,
    "areas": [[[0, 0], [240, 0], [240, 24], [0, 24]]],
    "walls": [
        {"from": [0, 0], "to": [240, 0]}, {"from": [240, 0], "to": [240, 24]},
        {"from": [240, 24], "to": [0, 24]}, {"from": [0, 24], "to": [0, 0]}]}]}"#;

/// A way the length of a long corridor finds its way past a crate nearly across it at the far
/// end, however much of the corridor the search round it has to look over.
#[test]
fn goes_round_furniture_at_the_end_of_a_long_corridor() {
    let (_dir, g) = nav_hall_world_with(NAV_CORRIDOR, &[nav_crate(670.0, 452.0, 3.0, 16.0)]);
    let floor = height_at_fixture(460.0, 450.0);
    // past the fixture's tree at (467.5, 454.5)
    let (from, to) = ([480.0, floor, 452.0], [678.0, floor, 452.0]);
    let (way, inside) = g.way_inside(from, to, 1.0).unwrap();
    assert!(inside, "not inside");
    let way = way.expect("no way round");
    assert_eq!(*way.last().unwrap(), to);
    assert!(way.len() > 1, "goes straight through it: {way:?}");
}

/// A way ending near a long crate, but not against it, never cuts the crate's corner.
#[test]
fn a_way_ending_near_a_long_crate_goes_round_its_corner() {
    let (_dir, g) = nav_hall_world_with(NAV_HALL, &[nav_crate(450.0, 450.0, 3.0, 10.0)]);
    let floor = height_at_fixture(460.0, 450.0);
    let from = [440.0, floor, 450.0];
    for (x, z) in [
        (453.0, 450.0),
        (454.0, 452.0),
        (455.0, 456.0),
        (453.5, 446.0),
        (458.0, 452.0),
    ] {
        let to = [x, floor, z];
        let (way, _) = g.way_inside(from, to, 1.0).unwrap();
        let way = way.unwrap_or_else(|| panic!("a way round to {to:?}"));
        nav_clear(&g, from, &way, 1.0);
    }
}

//! The Go server's navsearch_test.go: pulling ways taut, and ways, entrances and footprints on the
//! ground. Its searches over a structure's navmesh alone are in structures/navmesh/tests.rs.

use serde_json::{Map, Value, json};
use tempfile::TempDir;
use wanderdelve_source::Package;

use super::*;
use crate::testworld::{Object, bare, fixture, ground_with, height_at_fixture, near, own_kind, place};

/// A way pulled taut across a stretch it has to bend round turns once, the radius in from its end,
/// at the height of the floor along it, and goes straight across one it doesn't.
#[test]
fn pulls_taut() {
    let gap = [[10.0, 1.0, 0.0], [10.0, 3.0, 2.0]]; // going east, from its south end to its north
    let (from, to) = ([0.0, 0.0, 10.0], [20.0, 0.0, 10.0]);
    let way = pull_taut(from, &[gap], to, 0.5);
    assert!(
        way.len() == 2
            && way[1] == to
            && near(way[0][0], 10.0)
            && near(way[0][2], 1.5)
            && near(way[0][1], 2.5),
        "want a corner at (10, 2.5, 1.5) and the end, got {way:?}"
    );
    let wide = [[10.0, 0.0, 0.0], [10.0, 0.0, 20.0]];
    let way = pull_taut(from, &[wide], to, 0.5);
    assert!(way.len() == 1 && way[0] == to, "a straight way turns: {way:?}");
}

fn map(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => panic!("not an object"),
    }
}

/// Gives World `world` structure stru0001, `structure`, placed at `at`, unturned, in its main Land.
fn stand(world: &mut Package, structure: &str, at: [f64; 3], turn: f64) {
    let structure: Value = serde_json::from_str(structure).unwrap();
    world
        .records
        .insert("structures", "stru0001", map(structure))
        .unwrap();
    let placed = json!({"id": "strc0001", "structure": "stru0001", "at": at, "turn": turn});
    let land = world.lands.get_mut("main").unwrap();
    land.records
        .insert("placed-structures", "strc0001", map(placed))
        .unwrap();
}

/// A ground finds the way through the structure two places stand in, in continent feet, and says
/// when they don't.
#[test]
fn ground_way_inside() {
    let mut world = bare();
    stand(
        &mut world,
        r#"{"id": "stru0001", "floors": [{"id": "g", "height": 10,
        "areas": [[[0, 0], [30, 0], [30, 10], [10, 10], [10, 30], [0, 30]]]}]}"#,
        [100.0, 10.0, 100.0],
        90.0,
    );
    let (_dir, g) = ground_with(&mut world);
    // Turned a quarter, its (x, z) is at (100 - z, 100 + x).
    let (from, to) = ([95.0, 10.0, 125.0], [75.0, 10.0, 105.0]);
    let (way, inside) = g.way_inside(from, to, 1.0).unwrap();
    assert!(inside, "not inside");
    let way = way.unwrap();
    assert!(
        way.len() == 2 && way[1] == to,
        "want a corner and the end, got {way:?}"
    );
    let gap = (way[0][0] - 90.0).hypot(way[0][2] - 110.0);
    assert!(
        (gap - 1.0).abs() <= 0.01 && way[0][1] == 10.0,
        "turns {gap:.2} ft off the corner, at {:?}",
        way[0]
    );
    let (_, inside) = g.way_inside(from, [60.0, 10.0, 125.0], 1.0).unwrap();
    assert!(!inside, "inside with one end out of it");
    let (way, inside) = g.way_inside(from, to, 6.0).unwrap();
    assert!(
        inside && way.is_none(),
        "a walker too wide for it gets round: {way:?}"
    );
}

/// A hall split down the middle by a wall, each half with a door out, x 0 to 40 and z 0 to 20 in
/// its own feet, as stru0001 placed at (440, 440) on the fixture's ground, as nav_hall_world_with
/// has it.
pub(crate) const NAV_HALL: &str = r#"{"id": "stru0001", "floors": [{"id": "g", "height": 10,
    "areas": [[[0, 0], [40, 0], [40, 20], [0, 20]]],
    "walls": [
        {"from": [0, 0], "to": [40, 0]},
        {"from": [40, 20], "to": [0, 20]},
        {"from": [0, 20], "to": [0, 0], "openings": [{"kind": "door", "along": 10, "width": 4, "height": 8}]},
        {"from": [40, 0], "to": [40, 20], "openings": [{"kind": "door", "along": 10, "width": 4, "height": 8}]},
        {"from": [20, 0], "to": [20, 20]}]}]}"#;

/// An object to place by hand in the fixture's plate 0,0, of a built kind of its own, footprint and
/// height, which the world's objects/kinds.json gives.
pub(crate) struct FixtureThing {
    pub(crate) object: Object,
    pub(crate) footprint: String,
    pub(crate) height: f64,
}

/// Places `things` by hand in World `world`, with their kinds its own.
fn place_things(world: &mut Package, things: &[FixtureThing]) {
    for th in things {
        let id = th.object.kind.as_str();
        let footprint: Value = serde_json::from_str(&th.footprint).unwrap();
        own_kind(
            world,
            id,
            json!({"footprint": footprint, "height": th.height, "sink": 0}),
        );
    }
    let objects: Vec<Object> = things.iter().map(|t| t.object.clone()).collect();
    place(world, &objects);
}

/// The fixture's world with a structure, stru0001, placed at (440, 440) on its ground, and objects
/// put round it.
pub(crate) fn nav_hall_world_with(structure: &str, things: &[FixtureThing]) -> (TempDir, Ground) {
    let mut world = fixture();
    stand(
        &mut world,
        structure,
        [440.0, height_at_fixture(460.0, 450.0), 440.0],
        0.0,
    );
    place_things(&mut world, things);
    ground_with(&mut world)
}

/// The fixture's world with NAV_HALL placed at (440, 440), on its ground.
fn nav_hall_world() -> (TempDir, Ground) {
    nav_hall_world_with(NAV_HALL, &[])
}

/// A structure's entrances are its doorways out onto the ground, a step or less off it, each
/// stepping from the ground outside it onto its floor, and they lead into what they open onto.
#[test]
fn ground_finds_entrances() {
    let (_dir, g) = nav_hall_world();
    let mut got = g.entrances_near(430.0, 450.0, 20.0).unwrap();
    assert_eq!(got.len(), 2, "got {got:?}");
    if got[0].outside[0] > got[1].outside[0] {
        got.swap(0, 1);
    }
    let floor = height_at_fixture(460.0, 450.0);
    for (k, e) in got.iter().enumerate() {
        let side = [[439.0, 448.0], [481.0, 452.0]][k]; // a door runs from `along` on, the way its wall goes
        assert!(
            e.structure == "strc0001"
                && e.width == 4.0
                && (e.outside[0] - side[0]).abs() <= 0.01
                && (e.outside[2] - side[1]).abs() <= 0.01,
            "entrance {k} is {e:?}"
        );
        let ground = g.height_at(e.outside[0], e.outside[2]).unwrap().unwrap();
        assert!(
            e.outside[1] == ground && (e.inside[1] - floor).abs() <= 1e-9,
            "entrance {k} stands at {} and {}",
            e.outside[1],
            e.inside[1]
        );
    }
    let (west, east) = (&got[0], &got[1]);
    let (way, inside) = g.way_inside(west.inside, [450.0, floor, 450.0], 1.0).unwrap();
    assert!(
        inside && way.is_some(),
        "the west door doesn't lead into the west half"
    );
    let (way, inside) = g.way_inside(west.inside, east.inside, 1.0).unwrap();
    assert!(
        inside && way.is_none(),
        "the west door leads through the wall: {way:?}"
    );
    let far = g.entrances_near(900.0, 100.0, 20.0).unwrap();
    assert!(far.is_empty(), "entrances far off: {far:?}");
}

/// A place is in a structure where it's in the footprint of one placed there.
#[test]
fn ground_in_structure() {
    let (_dir, g) = nav_hall_world();
    for (x, z, want) in [
        (450.0, 450.0, true),
        (479.0, 459.0, true),
        (439.0, 448.0, false),
        (470.0, 462.0, false),
        (100.0, 100.0, false),
    ] {
        assert_eq!(g.in_structure(x, z).unwrap(), want, "({x}, {z}) in a structure");
    }
}

/// A structure raised off the ground has an entrance where a deck meets its doorway, stepping from
/// the deck onto its floor, and none where its doorway opens onto the air over the ground.
#[test]
fn ground_finds_entrances_onto_decks() {
    let mut world = fixture();
    let top = height_at_fixture(460.0, 450.0) + 6.0;
    stand(&mut world, NAV_HALL, [440.0, top, 440.0], 0.0);
    let slab = json!({"id": "slab0101", "at": [480.0, top, 445.0], "turn": [0, 0, 0],
        "outline": [[0, 0], [10, 0], [10, 15], [0, 15]], "thickness": 1, "surface": "floorboards"});
    let land = world.lands.get_mut("main").unwrap();
    land.records.insert("slabs", "slab0101", map(slab)).unwrap();
    let (_dir, g) = ground_with(&mut world);
    let got = g.entrances_near(430.0, 450.0, 60.0).unwrap();
    assert_eq!(got.len(), 1, "got {got:?}");
    let e = &got[0];
    assert!(
        (e.outside[0] - 481.0).abs() <= 0.01 && e.outside[1] == top && (e.inside[1] - top).abs() <= 1e-9,
        "got {e:?}"
    );
}

/// Under the ground, a structure or a slab may be a basement, so a point there isn't in rock.
#[test]
fn a_point_under_the_ground_isnt_in_rock_where_something_is_built() {
    let (_dir, g) = nav_hall_world();
    let under = |x: f64, z: f64| g.height_at(x, z).unwrap().unwrap() - 6.0;
    assert!(
        !g.in_rock(450.0, under(450.0, 450.0), 450.0).unwrap(),
        "in the hall's footprint"
    );
    assert!(
        g.in_rock(100.0, under(100.0, 100.0), 100.0).unwrap(),
        "nothing built"
    );
    let mut world = fixture();
    let deep = height_at_fixture(150.0, 150.0) - 20.0;
    let slab = json!({"id": "slab0101", "at": [150.0, deep, 150.0], "turn": [0, 0, 0],
        "outline": [[0, 0], [20, 0], [20, 20], [0, 20]], "thickness": 1, "surface": "floorboards"});
    let land = world.lands.get_mut("main").unwrap();
    land.records.insert("slabs", "slab0101", map(slab)).unwrap();
    let (_dir, g) = ground_with(&mut world);
    assert!(
        !g.in_rock(160.0, deep + 6.0, 160.0).unwrap(),
        "over a buried floor"
    );
    assert!(
        g.in_rock(100.0, under(100.0, 100.0), 100.0).unwrap(),
        "far from it"
    );
}

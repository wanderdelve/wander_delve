//! The Go server's navsearch_test.go: pulling ways taut, and ways, entrances and footprints on the
//! ground. Its searches over a structure's navmesh alone are in structures/navmesh/tests.rs.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use tempfile::TempDir;

use super::*;
use crate::testworld::{Object, ground_of, height_at_fixture, near, place_into, world_files};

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

fn text(files: &mut BTreeMap<String, Vec<u8>>, name: &str, body: impl Into<String>) {
    files.insert(name.to_string(), body.into().into_bytes());
}

/// A ground finds the way through the structure two places stand in, in continent feet, and says
/// when they don't.
#[test]
fn ground_way_inside() {
    let mut files = BTreeMap::new();
    text(
        &mut files,
        "world.json",
        r#"{"version":2,"continents":[{"key":"main"}]}"#,
    );
    text(
        &mut files,
        "structures/stru0001.json",
        r#"{"id": "stru0001", "floors": [{"id": "g", "height": 10,
        "areas": [[[0, 0], [30, 0], [30, 10], [10, 10], [10, 30], [0, 30]]]}]}"#,
    );
    text(
        &mut files,
        NAV_PLACED,
        r#"{"version":2,"objects":[],"slabs":[],"structures":[{"id":"strc0001","structure":"stru0001","at":[100,10,100],"turn":90,"tiles":[[0,0]]}]}"#,
    );
    let (_dir, g) = ground_of(&files);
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

pub(crate) const NAV_PLACED: &str = "places/continents/main/placed/0_0.json";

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

/// Places `things` by hand in the fixture's `files`, in plate 0,0's tiles, with their kinds in
/// objects/kinds.json.
fn place_in_fixture(files: &mut BTreeMap<String, Vec<u8>>, things: &[FixtureThing]) {
    if things.is_empty() {
        return;
    }
    let mut kinds: Value = serde_json::from_slice(&files[crate::kinds::KINDS_PATH]).unwrap();
    for th in things {
        kinds["kinds"][&th.object.kind] = serde_json::from_str(&format!(
            r#"{{"footprint":{},"height":{},"sink":0}}"#,
            th.footprint, th.height
        ))
        .unwrap();
    }
    text(files, crate::kinds::KINDS_PATH, kinds.to_string());
    const PLATE: &str = "places/continents/main/plates/0_0.plate";
    let objects: Vec<Object> = things.iter().map(|t| t.object.clone()).collect();
    let plate = place_into(std::str::from_utf8(&files[PLATE]).unwrap(), &objects);
    text(files, PLATE, plate);
}

/// The fixture's world with a structure, stru0001, placed at (440, 440) on its ground, and objects
/// put round it.
pub(crate) fn nav_hall_world_with(structure: &str, things: &[FixtureThing]) -> (TempDir, Ground) {
    let mut files = world_files("world");
    let mut placed: Value = serde_json::from_slice(&files[NAV_PLACED]).unwrap();
    placed["structures"] = json!([{"id": "strc0001", "structure": "stru0001",
        "at": [440.0, height_at_fixture(460.0, 450.0), 440.0], "turn": 0, "tiles": [[0, 0]]}]);
    text(&mut files, NAV_PLACED, placed.to_string());
    place_in_fixture(&mut files, things);
    text(&mut files, "structures/stru0001.json", structure);
    ground_of(&files)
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
    let mut files = world_files("world");
    let mut placed: Value = serde_json::from_slice(&files[NAV_PLACED]).unwrap();
    let top = height_at_fixture(460.0, 450.0) + 6.0;
    placed["structures"] = json!([{"id": "strc0001", "structure": "stru0001",
        "at": [440.0, top, 440.0], "turn": 0, "tiles": [[0, 0]]}]);
    placed["slabs"].as_array_mut().unwrap().push(json!({"id": "slab0101", "at": [480.0, top, 445.0],
        "turn": [0, 0, 0], "outline": [[0, 0], [10, 0], [10, 15], [0, 15]], "thickness": 1, "surface": "floorboards"}));
    text(&mut files, NAV_PLACED, placed.to_string());
    text(&mut files, "structures/stru0001.json", NAV_HALL);
    let (_dir, g) = ground_of(&files);
    let got = g.entrances_near(430.0, 450.0, 60.0).unwrap();
    assert_eq!(got.len(), 1, "got {got:?}");
    let e = &got[0];
    assert!(
        (e.outside[0] - 481.0).abs() <= 0.01 && e.outside[1] == top && (e.inside[1] - top).abs() <= 1e-9,
        "got {e:?}"
    );
}

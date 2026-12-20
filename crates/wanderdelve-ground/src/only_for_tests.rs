//! Placed objects there only for some characters, by their flags.

use std::collections::BTreeSet;

use serde_json::json;
use wanderdelve_source::{Chunk, Package};

use crate::Ground;
use crate::testworld::{Object, bare, ground_with, own_kind, place};

/// Flat ground at 10 ft.
fn lawn() -> Package {
    let mut world = bare();
    world
        .lands
        .get_mut("main")
        .unwrap()
        .ground
        .insert(0, 0, Chunk::flat(40));
    world
}

/// The lawn with a box `size` at (100, 100), with `present` as it's given.
fn with_box(size: [f64; 3], present: serde_json::Value) -> (tempfile::TempDir, Ground) {
    let mut world = lawn();
    let [w, h, d] = size;
    own_kind(
        &mut world,
        "box00001",
        json!({"footprint": {"rect": [w, d]}, "height": h, "sink": 0,
            "solid": {"pieces": [{"type": "box", "size": size, "at": [0, h / 2.0, 0], "turn": [0, 0, 0]}]}}),
    );
    place(
        &mut world,
        &[Object {
            kind: "box00001".into(),
            x: 100.0,
            z: 100.0,
            id: "objbox01".into(),
            settings: json!({ "present": present }).to_string(),
            ..Object::default()
        }],
    );
    ground_with(&mut world)
}

fn flags(of: &[&str]) -> BTreeSet<String> {
    of.iter().map(|f| f.to_string()).collect()
}

const NORTH: [f64; 3] = [100.0, 10.0, 97.0];
const SOUTH: [f64; 3] = [100.0, 10.0, 103.0];

#[test]
fn a_door_stops_and_hides_only_for_those_its_there_for() {
    let (_dir, g) = with_box([10.0, 10.0, 1.0], json!({"unless": ["cellar"]}));
    let (shut, open) = (flags(&[]), flags(&["cellar"]));
    let into = g.enters_for(NORTH, SOUTH, &shut).unwrap();
    assert_eq!(into.as_deref(), Some("a box00001"));
    assert!(!g.sees_for(NORTH, SOUTH, &shut).unwrap());
    assert_eq!(g.enters_for(NORTH, SOUTH, &open).unwrap(), None);
    assert!(g.sees_for(NORTH, SOUTH, &open).unwrap());
    // Creatures and paths go by neither.
    assert_eq!(g.enters(NORTH, SOUTH).unwrap(), None);
    assert!(g.sees(NORTH, SOUTH).unwrap());

    let has = |id: &str, flags| g.has_for(id, [100.0, 100.0], flags).unwrap();
    assert!(has("objbox01", &shut) && !has("objbox01", &open));
    assert!(
        has("objother", &open),
        "one that says nothing is there for everyone"
    );
    let drawn = g.things_in_tile(0, 0).unwrap();
    assert!(drawn[0].only_for.is_some(), "it's still placed, to draw for some");
}

#[test]
fn you_stand_only_on_whats_there_for_you() {
    let (_dir, g) = with_box([8.0, 3.0, 8.0], json!({"if": ["raised"]}));
    let top = |s: crate::Sample| s.footholds.contains(&13.0);
    assert!(top(g.at_for(100.0, 100.0, &flags(&["raised"])).unwrap()));
    assert!(!top(g.at_for(100.0, 100.0, &flags(&[])).unwrap()));
    assert!(!top(g.at(100.0, 100.0).unwrap()));
}

#[test]
fn a_tall_box_for_some_has_no_top_for_creatures() {
    let find = |present| {
        let (_dir, g) = with_box([8.0, 6.0, 8.0], present);
        g.enters([90.0, 10.0, 100.0], [100.0, 10.0, 100.0]).unwrap()
    };
    assert_eq!(find(json!({"if": ["raised"]})), None);
    assert!(find(json!(null)).is_some(), "one for everyone is in the way");
}

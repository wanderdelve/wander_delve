//! A continent's ground read from a World package: its grid chunks' tiles, its slabs and placed
//! structures from its records, and its trees and objects from its placements.

use std::path::Path;
use std::sync::Arc;

use serde_json::{Map, Value, json};
use wanderdelve_ground::{EMPTY_FT, Ground};
use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::{Kind, Manifest, Package, PackageSet, Placement};
use wanderdelve_world::source::Source;

fn map(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => panic!("not an object"),
    }
}

fn cottage() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/structures.json");
    let file: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    file["structures"]["cottage"].clone()
}

/// A package whose Land `main` has chunks (0, 0) and (1, 0) at 10 ft, the cottage standing across
/// their edge, a slab and a placed crate with an id.
fn package(dir: &Path) -> Ground {
    let mut p = Package::new(Manifest::new("small", Kind::World, "Small"));
    p.records
        .insert("world", "settings", map(json!({"name": "Small"})))
        .unwrap();
    p.records
        .insert("structures", "stru0001", map(cottage()))
        .unwrap();
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    land.ground.insert(1, 0, Chunk::flat(40));
    let placed = json!({"id": "strc0001", "structure": "stru0001", "at": [4088, 10, 100], "turn": 0});
    land.records
        .insert("placed-structures", "strc0001", map(placed))
        .unwrap();
    let slab = json!({"id": "slab0001", "at": [200, 14, 200], "turn": [0, 0, 0],
        "outline": [[0, 0], [10, 0], [10, 10], [0, 10]], "thickness": 1});
    land.records.insert("slabs", "slab0001", map(slab)).unwrap();
    let road = json!({"id": "road0001", "kind": "trail", "points": [[0, 40, 6], [900, 40, 6]], "bed": [10]});
    land.records.insert("roads", "road0001", map(road)).unwrap();
    let mut crate_ = Placement::new("crate", 300.0, 300.0);
    crate_.id = Some("objx0001".into());
    crate_.settings = Some(map(json!({"id": "objx0001", "label": "Crate"})));
    land.placements.add(crate_).unwrap();
    land.placements.add(Placement::new("oak", 310.0, 300.0)).unwrap();
    p.lands.insert("main".into(), land);
    let path = dir.join("small");
    p.write(&path).unwrap();
    let set = Arc::new(PackageSet::open(&[path]).unwrap());
    Ground::of(Arc::new(Source::package(set, "small").unwrap()), "main")
}

#[test]
fn a_package_land_is_walked_as_plates_were() {
    let dir = tempfile::tempdir().unwrap();
    let g = package(dir.path());
    assert_eq!(g.at(50.0, 50.0).unwrap().ground, 10.0);
    assert_eq!(
        g.at(-50.0, 50.0).unwrap().ground,
        EMPTY_FT,
        "off its chunks is the sea"
    );
    // The cottage's floor, from either plate it reaches.
    assert_eq!(g.at(4108.0, 112.0).unwrap().footholds[0], 10.0);
    assert_eq!(
        g.plate_structures(0, 0).unwrap().len(),
        1,
        "it's anchored in plate 0, 0"
    );
    assert!(g.plate_structures(1, 0).unwrap().is_empty());
    assert_eq!(g.at(205.0, 205.0).unwrap().footholds, [14.0]);
    assert_eq!(g.plate_slabs(0, 0).unwrap().len(), 1);
    let objects = g.tile_objects();
    assert_eq!(objects.len(), 1);
    assert_eq!(objects[0].id, "objx0001");
    let tile = g.drawn_tile(0, 0).unwrap().unwrap();
    let road = tile.road.expect("road cells");
    assert_eq!(
        (road[5 * 64 + 30], road[20 * 64 + 30]),
        (2, 0),
        "the trail's cells"
    );
    assert!(g.drawn_tile(1, 0).unwrap().unwrap().road.is_some());
    assert!(g.drawn_tile(3, 3).unwrap().unwrap().road.is_none());
    assert!(g.platter(0, 0).unwrap().is_none() && g.platters().unwrap().is_empty());
    assert!(g.source().files().is_none());
}

//! Structures placed on a continent, as the ground walks them: their floors and roofs to stand on,
//! their walls and the objects and doors they bring in the way. Ported from the Go server's
//! structures_test.go, on its testdata/structures.json cottage.

use std::sync::Arc;

use serde_json::{Map, Value, json};
use tempfile::TempDir;
use wanderdelve_ground::Ground;
use wanderdelve_source::testing;

fn cottage() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/structures.json");
    let file: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    file["structures"]["cottage"].clone()
}

fn map(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => panic!("not an object"),
    }
}

/// A Ground over a World holding only structure stru0001, `structure`, and `placements` of it, its
/// folder in the dir that comes with it.
fn ground_with(structure: Value, placements: &[Value]) -> (TempDir, Ground) {
    let mut world = testing::bare();
    world
        .records
        .insert("structures", "stru0001", map(structure))
        .unwrap();
    let land = world.lands.get_mut("main").unwrap();
    for p in placements {
        let id = p["id"].as_str().unwrap().to_string();
        land.records
            .insert("placed-structures", &id, map(p.clone()))
            .unwrap();
    }
    let (dir, _, set) = testing::set_with(&mut world);
    let source = wanderdelve_world::source::Source::package(set, "bare").unwrap();
    (dir, Ground::of(Arc::new(source), "main"))
}

#[test]
fn walks_placed_structures() {
    // The cottage stands just west of plate 1,0's edge, at x 4,096, reaching tiles 7,0 and 8,0.
    let placement = json!({"id": "strc0001", "structure": "stru0001", "at": [4088, 10, 100], "turn": 0});
    let (_dir, g) = ground_with(cottage(), &[placement]);
    let s = g.at(4108.0, 112.0).unwrap();
    // Its floor, and its gable roof's ridge over it.
    let ridge = 10.0 + 13.0 + 12.0 * (40f64 * std::f64::consts::PI / 180.0).tan() + 1.0;
    assert!(
        s.footholds.len() == 2 && s.footholds[0] == 10.0 && (s.footholds[1] - ridge).abs() < 1e-6,
        "footholds {:?}, want [10 {ridge}]",
        s.footholds
    );
    // Walking east into the wall at x 4120, and out through the doorway at z 124.
    assert_eq!(
        g.enters([4116.0, 10.0, 112.0], [4124.0, 10.0, 112.0])
            .unwrap()
            .as_deref(),
        Some("a structure")
    );
    assert_eq!(
        g.enters([4104.0, 10.0, 120.0], [4104.0, 10.0, 128.0]).unwrap(),
        None
    );
}

#[test]
fn gives_each_placed_structure_with_its_plan_from_its_anchors_plate() {
    let placement = json!({"id": "strc0001", "structure": "stru0001", "at": [4088, 10, 100], "turn": 0});
    let lost = json!({"id": "strc0002", "structure": "nothere1", "at": [4000, 10, 100], "turn": 0});
    let (_dir, g) = ground_with(cottage(), &[placement, lost]);
    let found = g.plate_structures(0, 0).unwrap();
    assert_eq!(found.len(), 1, "the one the World hasn't got is left out");
    assert_eq!(found[0].0.id, "strc0001");
    assert_eq!(found[0].1.floors.len(), 2);
    assert!(
        g.plate_structures(1, 0).unwrap().is_empty(),
        "its anchor's in plate 0,0"
    );
    assert!(g.plate_structures(5, 5).unwrap().is_empty());
}

/// The cottage with `key` on its ground floor set to `objects`, placed at (100, 10, 100) turned
/// `turn` degrees.
fn cottage_with(key: &str, objects: Value, turn: f64) -> (TempDir, Ground) {
    let mut c = cottage();
    c["floors"][0][key] = objects;
    let placement = json!({"id": "strc0001", "structure": "stru0001", "at": [100, 10, 100], "turn": turn});
    ground_with(c, &[placement])
}

/// A placed structure's own objects stand in the world's way as placed ones do, turned and moved
/// with it, in the plate they stand in.
#[test]
fn stands_structures_objects() {
    let altar = json!([{"type": "altar", "at": [8, 12], "yaw": 0, "scale": 1, "footprint": {"rect": [4, 4]}, "height": 4}]);
    // Turned a quarter, the cottage's x runs south: the altar 8 ft along it is 8 ft south.
    let (_dir, g) = cottage_with("objects", altar, 90.0);
    assert!(
        g.enters([82.0, 10.5, 104.0], [94.0, 10.5, 112.0])
            .unwrap()
            .is_some(),
        "walked through the altar"
    );
    assert_eq!(
        g.enters([82.0, 10.5, 117.0], [94.0, 10.5, 117.0]).unwrap(),
        None,
        "stopped clear of the altar"
    );
}

#[test]
fn stands_structures_doors() {
    // A leaf 4 ft wide swung square into the room, as the builder writes one out.
    let door = json!([{"type": "door", "at": [8, 12], "up": 0, "yaw": 1.571, "scale": 1, "footprint": {"rect": [4, 0.2]}, "height": 8, "opening": [0, 0]}]);
    let (_dir, g) = cottage_with("doors", door, 0.0);
    assert!(
        g.enters([104.0, 10.5, 112.0], [112.0, 10.5, 112.0])
            .unwrap()
            .is_some(),
        "walked through the door"
    );
    assert_eq!(
        g.enters([104.0, 10.5, 112.0], [107.5, 10.5, 112.0]).unwrap(),
        None,
        "stopped short of the door"
    );
}

#[test]
fn arrivals_in_a_structure_stand_on_its_floor_not_its_roof() {
    let placement = json!({"id": "strc0001", "structure": "stru0001", "at": [4088, 10, 100], "turn": 0});
    let (_dir, g) = ground_with(cottage(), &[placement]);
    // In its east half, which has no loft over it, only the roof 13 ft up.
    let at = [4114.0, 10.0, 112.0];
    let mut n: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut draw = move || {
        n ^= n << 13;
        n ^= n >> 7;
        n ^= n << 17;
        (n >> 11) as f64 / (1u64 << 53) as f64
    };
    for _ in 0..40 {
        let p = g.arrival(at, 12.0, &mut draw).unwrap();
        if p[0] > 4104.0 {
            assert!((10.0..13.0).contains(&p[1]), "{p:?} isn't on the floor");
        }
    }
}

#[test]
fn walls_stand_between_a_camera_and_someone_inside_but_doorways_and_windows_dont() {
    let placement = json!({"id": "strc0001", "structure": "stru0001", "at": [4088, 10, 100], "turn": 0});
    let (_dir, g) = ground_with(cottage(), &[placement]);
    // From outside the east wall, and out through the doorway at z 124.
    assert!(
        g.walled_between([4124.0, 15.5, 112.0], [4110.0, 15.5, 112.0])
            .unwrap()
    );
    assert!(
        !g.walled_between([4104.0, 15.5, 134.0], [4104.0, 15.5, 118.0])
            .unwrap()
    );
    // In through a window's glass.
    assert!(
        !g.walled_between([4102.0, 16.0, 90.0], [4102.0, 16.0, 103.0])
            .unwrap()
    );
}

#[test]
fn a_camera_passes_out_through_a_doorway_but_not_a_wall_or_glass() {
    let placement = json!({"id": "strc0001", "structure": "stru0001", "at": [4088, 10, 100], "turn": 0});
    let (_dir, g) = ground_with(cottage(), &[placement]);
    // Points at head height: out through the east wall, and out through the doorway at z 124.
    assert!(!g.passes([4116.0, 15.5, 112.0], [4124.0, 15.5, 112.0]).unwrap());
    assert!(g.passes([4104.0, 15.5, 120.0], [4104.0, 15.5, 128.0]).unwrap());
    // Out through a window's glass, which sight goes through.
    let (a, b) = ([4102.0, 16.0, 97.0], [4102.0, 16.0, 103.0]);
    assert!(!g.passes(a, b).unwrap(), "through glass");
    assert!(!g.passes(b, a).unwrap(), "in through glass");
    // Under the ground, away from caves, it's left to the camera to rise over.
    let ground = g.at(4000.0, 50.0).unwrap().ground;
    assert!(
        g.passes([4000.0, ground - 3.0, 50.0], [4010.0, ground - 3.0, 50.0])
            .unwrap()
    );
}

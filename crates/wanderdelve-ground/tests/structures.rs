//! Structures placed on a continent, as the ground walks them: their floors and roofs to stand on,
//! their walls and the objects and doors they bring in the way. Ported from the Go server's
//! structures_test.go, on its testdata/structures.json cottage.

use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};
use wanderdelve_ground::Ground;
use wanderdelve_world::files::Files;

fn cottage() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/structures.json");
    let file: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    file["structures"]["cottage"].clone()
}

/// A Ground over a world holding only `files`, by name, kept in `dir`.
fn ground_with(dir: &Path, files: &[(&str, String)]) -> Ground {
    for (name, body) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
    }
    Ground::new(Arc::new(Files::open(dir).unwrap()), "main")
}

fn placed(placement: &Value) -> String {
    json!({"version": 2, "objects": [], "slabs": [], "structures": [placement]}).to_string()
}

#[test]
fn walks_placed_structures() {
    // The cottage stands just west of plate 1,0's edge, at x 4,096, reaching tiles 7,0 and 8,0.
    let placement = json!({"id": "strc0001", "structure": "stru0001", "at": [4088, 10, 100], "turn": 0, "tiles": [[7, 0], [8, 0]]});
    let dir = tempfile::tempdir().unwrap();
    let g = ground_with(
        dir.path(),
        &[
            (
                "world.json",
                r#"{"version":2,"continents":[{"key":"main"}]}"#.into(),
            ),
            ("structures/stru0001.json", cottage().to_string()),
            ("places/continents/main/placed/0_0.json", placed(&placement)),
            ("places/continents/main/placed/1_0.json", placed(&placement)),
        ],
    );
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
    let placement = json!({"id": "strc0001", "structure": "stru0001", "at": [4088, 10, 100], "turn": 0, "tiles": [[7, 0], [8, 0]]});
    let lost = json!({"id": "strc0002", "structure": "nothere1", "at": [4000, 10, 100], "turn": 0, "tiles": [[7, 0]]});
    let dir = tempfile::tempdir().unwrap();
    let g = ground_with(
        dir.path(),
        &[
            (
                "world.json",
                r#"{"version":2,"continents":[{"key":"main"}]}"#.into(),
            ),
            ("structures/stru0001.json", cottage().to_string()),
            (
                "places/continents/main/placed/0_0.json",
                json!({"version": 2, "structures": [placement, lost]}).to_string(),
            ),
            ("places/continents/main/placed/1_0.json", placed(&placement)),
        ],
    );
    let found = g.plate_structures(0, 0).unwrap();
    assert_eq!(found.len(), 1, "the one the world hasn't got is left out");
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
fn cottage_with(dir: &Path, key: &str, objects: Value, turn: f64) -> Ground {
    let mut c = cottage();
    c["floors"][0][key] = objects;
    let placement = json!({"id": "strc0001", "structure": "stru0001", "at": [100, 10, 100], "turn": turn, "tiles": [[0, 0]]});
    ground_with(
        dir,
        &[
            (
                "world.json",
                r#"{"version":2,"continents":[{"key":"main"}]}"#.into(),
            ),
            ("structures/stru0001.json", c.to_string()),
            ("places/continents/main/placed/0_0.json", placed(&placement)),
        ],
    )
}

/// A placed structure's own objects stand in the world's way as placed ones do, turned and moved
/// with it, in the plate they stand in.
#[test]
fn stands_structures_objects() {
    let dir = tempfile::tempdir().unwrap();
    let altar = json!([{"type": "built:altar", "at": [8, 12], "yaw": 0, "scale": 1, "footprint": {"rect": [4, 4]}, "height": 4}]);
    // Turned a quarter, the cottage's x runs south: the altar 8 ft along it is 8 ft south.
    let g = cottage_with(dir.path(), "objects", altar, 90.0);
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
    let dir = tempfile::tempdir().unwrap();
    // A leaf 4 ft wide swung square into the room, as the builder writes one out.
    let door = json!([{"type": "door", "at": [8, 12], "up": 0, "yaw": 1.571, "scale": 1, "footprint": {"rect": [4, 0.2]}, "height": 8, "opening": [0, 0]}]);
    let g = cottage_with(dir.path(), "doors", door, 0.0);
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

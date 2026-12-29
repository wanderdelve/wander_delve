use serde_json::json;

use crate::cave_stamps_tests::{den, spans};

/// The den, with a hall 16 ft by 12 placed past its passage's east end, (1000, 8, 790), in the rock
/// past it.
fn hall() -> (tempfile::TempDir, crate::Editing) {
    let (dir, mut e) = den();
    let plan = json!({"id": "hall", "version": 1, "name": "Hall", "ground": "g",
        "floors": [{"id": "g", "y": 0, "height": 12, "areas": [[[0, 0], [16, 0], [16, 12], [0, 12]]]}]});
    e.package
        .records
        .insert("structures", "hall", plan.as_object().unwrap().clone())
        .unwrap();
    let placed = json!({"id": "sunk", "structure": "hall", "at": [1000, 8, 790], "turn": 0});
    e.package
        .lands
        .get_mut("main")
        .unwrap()
        .records
        .insert("placed-structures", "sunk", placed.as_object().unwrap().clone())
        .unwrap();
    (dir, e)
}

#[test]
fn sinking_a_structure_opens_its_space_in_the_rock() {
    let (_dir, mut e) = hall();
    assert!(spans(&e, 1008.0, 796.0).is_empty(), "rock where it stands");
    let done = e
        .cave_op(&json!({"op": "caveSink", "net": "den", "structure": "sunk"}))
        .unwrap();
    assert!(done["columns"].as_u64().unwrap() > 12, "{done}");
    let air = spans(&e, 1008.0, 796.0);
    assert!(
        air.iter().any(|[floor, roof]| *floor <= 8.0 && *roof >= 20.0),
        "from under its floor to over its top: {air:?}"
    );
    assert!(spans(&e, 1050.0, 796.0).is_empty(), "the rock past it stays");
    let again = e.cave_op(&json!({"op": "caveSink", "net": "den", "structure": "sunk"}));
    assert!(again.unwrap_err().contains("open in den already"));
}

#[test]
fn sinking_is_refused_without_a_network_or_a_placed_structure() {
    let (_dir, mut e) = hall();
    let refused = |e: &mut crate::Editing, op| e.cave_op(&op).unwrap_err();
    assert!(
        refused(
            &mut e,
            json!({"op": "caveSink", "net": "nope", "structure": "sunk"})
        )
        .contains("no cave nope")
    );
    assert!(
        refused(
            &mut e,
            json!({"op": "caveSink", "net": "den", "structure": "nope"})
        )
        .contains("no placed structure")
    );
    assert!(refused(&mut e, json!({"op": "caveSink", "net": "den"})).contains("give structure"));
}

use serde_json::json;
use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::{Manifest, Package};

use crate::Editing;
use crate::zones::{Beyond, KIND, ZoneChange, size_text};

fn open() -> (tempfile::TempDir, Editing) {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    for (kind, id, record) in [
        (
            "hubs",
            "hub1",
            json!({"id": "hub1", "type": "town", "at": [500, 500], "levels": [3, 5]}),
        ),
        (
            "hubs",
            "hub2",
            json!({"id": "hub2", "type": "outpost", "at": [1500, 500]}),
        ),
        ("camps", "camp1", json!({"id": "camp1", "at": [900, 900]})),
        (
            "spawns",
            "npc1",
            json!({"id": "npc1", "npc": "keeper", "at": [1900, 1, 900]}),
        ),
        (
            "spawns",
            "mob1",
            json!({"id": "mob1", "creature": "rat", "at": [3000, 1, 3000]}),
        ),
    ] {
        let Ok(serde_json::Value::Object(r)) = serde_json::to_value(record) else {
            unreachable!()
        };
        land.records.insert(kind, id, r).unwrap();
    }
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    let editing = Editing::open(dir.path(), None).unwrap();
    (dir, editing)
}

fn square(x: f64, z: f64, side: f64) -> Vec<[f64; 2]> {
    vec![[x, z], [x + side, z], [x + side, z + side], [x, z + side]]
}

#[test]
fn zones_are_drawn_fitted_among_their_neighbours_and_kept() {
    let (dir, mut editing) = open();
    let west = editing.add_zone("Glen", &square(0.0, 0.0, 1000.0)).unwrap();
    assert_eq!(west.zone.name, "Glen");
    assert!(west.left_out.is_empty());
    // Drawn over the Glen, and a little short of its edge: cut back and snapped onto it.
    let east = editing
        .add_zone(
            "Moor",
            &[[800.0, 2.0], [2000.0, 0.0], [2000.0, 1000.0], [802.0, 1000.0]],
        )
        .unwrap();
    assert!(
        east.zone.points.iter().all(|p| p[0] >= 1000.0 - 1e-6),
        "{:?}",
        east.zone.points
    );
    assert_eq!(
        editing.zone_overlapping(&east.zone.points, Some(&east.zone.id)),
        None
    );
    let along = editing.zone_neighbours(&east.zone.id).unwrap();
    assert_eq!(along[0].zone, west.zone.id);
    assert!(
        editing
            .add_zone("Inside", &square(100.0, 100.0, 50.0))
            .unwrap_err()
            .contains("cover it all")
    );
    assert!(editing.add_zone("Line", &[[0.0, 0.0], [1.0, 1.0]]).is_err());
    editing.end_stroke();
    editing.save().unwrap();
    let saved = Package::read(dir.path()).unwrap();
    assert_eq!(
        saved.lands["main"].records.get(KIND, &west.zone.id).unwrap()["name"],
        "Glen"
    );
}

#[test]
fn changing_a_zone_moves_nothing_and_says_what_it_left_outside() {
    let (_dir, mut editing) = open();
    let glen = editing.add_zone("Glen", &square(0.0, 0.0, 2000.0)).unwrap();
    let strays = editing.strays();
    assert_eq!(strays.len(), 0, "the rat's a mob, not an NPC: {strays:?}");
    let done = editing
        .change_zone(
            &glen.zone.id,
            &ZoneChange {
                points: Some(square(0.0, 0.0, 1000.0)),
                levels: Some(Some([4, 8])),
                group_size: Some(Some(2)),
                beyond: Some(vec![Beyond {
                    from: [0.0, 0.0],
                    to: [1000.0, 0.0],
                    label: "the Saltmarsh".into(),
                    ..Beyond::default()
                }]),
                ..ZoneChange::default()
            },
        )
        .unwrap();
    let left: Vec<&str> = done.left_out.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(left, vec!["hub2", "npc1"]);
    assert_eq!(editing.zone(&glen.zone.id).unwrap().levels, Some([4, 8]));
    assert_eq!(editing.strays().len(), 2, "still where they were");
    let bad = ZoneChange {
        levels: Some(Some([8, 4])),
        ..ZoneChange::default()
    };
    assert!(editing.change_zone(&glen.zone.id, &bad).is_err());
    let gone = editing.remove_zones(std::slice::from_ref(&glen.zone.id)).unwrap();
    assert!(gone.is_empty(), "with no zones, nothing's out of one");
    assert!(editing.remove_zones(&[]).is_err());
}

#[test]
fn a_zone_is_judged_against_the_guidance_for_its_size() {
    let (_dir, mut editing) = open();
    // 6,600 ft square is 1,000 acres: medium.
    let glen = editing.add_zone("Glen", &square(0.0, 0.0, 6600.0)).unwrap();
    let g = editing.zone_guidance(&glen.zone.id).unwrap();
    assert_eq!(g.word, "medium");
    assert_eq!(g.text, "medium, 1.6 sq mi");
    let number = |label: &str| g.numbers.iter().find(|m| m.label == label).unwrap();
    assert_eq!(number("land").value, Some(1000.0));
    assert!(!number("land").outside);
    assert_eq!(number("hubs").value, Some(2.0));
    assert!(number("hubs").outside, "a medium zone wants 3 or 4");
    assert_eq!(number("widest hub gap").value, Some(1000.0));
    assert_eq!(size_text(30_000.0), "enormous, 47 sq mi");
}

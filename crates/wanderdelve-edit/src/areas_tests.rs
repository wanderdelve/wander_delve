use serde_json::{Map, Value, json};
use wanderdelve_source::land::Land;
use wanderdelve_source::{Manifest, Package};

use crate::Editing;

const SQUARE: [[f64; 2]; 4] = [[0.0, 0.0], [100.04, 0.0], [100.0, 100.0], [0.0, 100.0]];

fn record(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

/// A package with Lands `main` and `isle`, whose records name areas of main's.
fn open() -> (tempfile::TempDir, Editing) {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut main = Land::new("main").unwrap();
    let mut put = |kind: &str, id: &str, v: Value| main.records.insert(kind, id, record(v)).unwrap();
    for id in ["inn", "den", "pier", "pool", "gate", "field", "spare"] {
        put(
            "regions",
            id,
            json!({"id": id, "points": SQUARE, "color": "#ffffff"}),
        );
    }
    put(
        "quests",
        "bats",
        json!({"id": "bats", "objectives": [
            {"id": "a", "kill": "bat", "area": "den", "drops": [{"area": "pool"}]},
            {"id": "b", "reach": "pier", "mapAreas": ["pier", "pool:spots", [[0, 0], [1, 0], [1, 1]]]},
        ]}),
    );
    put(
        "spawns",
        "keeper",
        json!({"id": "keeper", "npc": "keeper", "restArea": "inn"}),
    );
    put(
        "spawn-areas",
        "rats",
        json!({"id": "rats", "area": "field", "spawns": []}),
    );
    let mut isle = Land::new("isle").unwrap();
    isle.records
        .insert(
            "quests",
            "ferry",
            record(json!({"id": "ferry", "objectives": [
                {"id": "a", "reach": "main/pier"}, {"id": "b", "reach": "spare"},
            ]})),
        )
        .unwrap();
    package.lands.insert("main".into(), main);
    package.lands.insert("isle".into(), isle);
    package
        .records
        .insert(
            "factions",
            "wardens0",
            record(json!({"id": "wardens0", "closes": [
                {"continent": "main", "area": "gate", "below": "friendly"},
                {"continent": "isle", "area": "spare", "below": "friendly"},
            ]})),
        )
        .unwrap();
    package.write(dir.path()).unwrap();
    let editing = Editing::open(dir.path(), Some("main")).unwrap();
    (dir, editing)
}

#[test]
fn areas_say_what_names_them_on_every_land() {
    let (_dir, editing) = open();
    let uses = editing.area_uses();
    let by = |id: &str| -> Vec<&str> { uses.get(id).into_iter().flatten().map(String::as_str).collect() };
    assert_eq!(by("den"), ["quests/bats"]);
    assert_eq!(by("pool"), ["quests/bats"], "a drop's");
    assert_eq!(by("pier"), ["isle/quests/ferry", "quests/bats"]);
    assert_eq!(by("inn"), ["spawns/keeper"]);
    assert_eq!(by("field"), ["spawn-areas/rats"]);
    assert_eq!(by("gate"), ["factions/wardens0"]);
    assert_eq!(by("spare"), [""; 0], "those name the isle's own");
}

#[test]
fn an_area_something_names_stays_unless_anyway() {
    let (_dir, mut editing) = open();
    let why = editing.remove_area("pier", false).unwrap_err();
    assert_eq!(why, "area pier is named by isle/quests/ferry, quests/bats");
    editing.remove_area("pier", true).unwrap();
    editing.remove_area("spare", false).unwrap();
    assert_eq!(editing.areas().len(), 5);
    assert_eq!(
        editing.remove_area("spare", true).unwrap_err(),
        "there's no area spare"
    );
}

#[test]
fn areas_are_drawn_changed_saved_and_undone() {
    let (dir, mut editing) = open();
    let a = editing.add_area(&SQUARE, Some("The yard.")).unwrap();
    assert_eq!(a.points[1], [100.0, 0.0], "to a tenth of a foot");
    assert!(a.id.len() == 8 && a.id.bytes().all(|b| b.is_ascii_alphanumeric()));
    let twin = editing.add_area(&SQUARE, None).unwrap();
    assert_ne!(a.id, twin.id, "they may overlap");

    let mut inn = editing.area("inn").unwrap();
    inn.points.truncate(3);
    inn.notes = Some(" ".into());
    assert_eq!(editing.put_area(&inn).unwrap().notes, None);

    let bow = [[0.0, 0.0], [100.0, 100.0], [100.0, 0.0], [0.0, 100.0]];
    let flat = [[0.0, 0.0], [50.0, 0.0], [100.0, 0.0]];
    for wrong in [&bow[..], &flat, &SQUARE[..2]] {
        let why = editing.add_area(wrong, None).unwrap_err();
        assert!(why.contains("3 corners or more"), "{why}");
    }
    assert!(
        editing
            .add_area(&[[f64::NAN, 0.0], [1.0, 0.0], [1.0, 1.0]], None)
            .is_err()
    );

    editing.end_stroke();
    editing.save().unwrap();
    let saved = Package::read(dir.path()).unwrap();
    let regions = &saved.lands["main"].records;
    assert_eq!(regions.get("regions", &a.id).unwrap()["notes"], "The yard.");
    assert_eq!(regions.get("regions", "inn").unwrap()["color"], "#ffffff");
    editing.undo();
    assert!(editing.area(&a.id).is_err());
    assert_eq!(editing.area("inn").unwrap().points.len(), 4);
}

#[test]
fn an_area_is_called_by_what_its_for_and_how_big_it_is() {
    let mut a: crate::areas::Area =
        serde_json::from_value(json!({"id": "pier", "points": [[0, 0], [30, 0], [30, 80]]})).unwrap();
    assert_eq!(a.label(), "Area pier (80 ft across)");
    a.notes = Some("The old pier\nwhere the boats land".into());
    assert_eq!(a.label(), "The old pier (80 ft across)");
}

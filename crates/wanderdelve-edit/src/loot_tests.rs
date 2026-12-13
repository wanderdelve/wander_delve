use serde_json::{Map, Value, json};
use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::placements::Placement;
use wanderdelve_source::{Manifest, Package};

use crate::Editing;
use crate::placing::Change;

fn map(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => panic!("not an object"),
    }
}

/// A flat Land whose package has loot tables box and sack and items food/bread and food/broth.
fn open() -> (tempfile::TempDir, Editing) {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let r = &mut package.records;
    r.insert("loot-tables", "box", map(json!({"id": "box", "name": "Box"})))
        .unwrap();
    r.insert("loot-tables", "sack", map(json!({"id": "sack", "name": "Sack"})))
        .unwrap();
    r.insert(
        "items",
        "food/bread",
        map(json!({"id": "bread", "name": "Bread"})),
    )
    .unwrap();
    r.insert(
        "items",
        "food/broth",
        map(json!({"id": "broth", "name": "Bean Broth"})),
    )
    .unwrap();
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    let editing = Editing::open(dir.path(), None).unwrap();
    (dir, editing)
}

#[test]
fn it_lists_the_tables_and_suggests_items_by_id_or_name() {
    let (_dir, mut editing) = open();
    let tables: Vec<(String, String)> = editing
        .loot_tables()
        .into_iter()
        .map(|n| (n.id, n.name))
        .collect();
    assert_eq!(
        tables,
        [("box".into(), "Box".into()), ("sack".into(), "Sack".into())]
    );
    let ids = |found: Vec<crate::loot::Named>| found.into_iter().map(|n| n.id).collect::<Vec<_>>();
    assert_eq!(ids(editing.items_like("bro")), ["food/broth"]);
    assert_eq!(ids(editing.items_like("BEAN")), ["food/broth"]);
    assert_eq!(
        ids(editing.items_like("b")),
        ["food/broth", "food/bread"],
        "by name"
    );
    assert_eq!(
        ids(editing.items_like("ea")),
        ["food/broth", "food/bread"],
        "none start with it"
    );
    assert!(editing.items_like("stew").is_empty());
}

#[test]
fn loot_naming_what_isnt_there_is_refused() {
    let (_dir, mut editing) = open();
    let check = |e: &mut Editing, v: Value| e.loot_problem(&map(v));
    assert_eq!(
        check(
            &mut editing,
            json!({"table": "box", "items": [{"item": "bread"}, {"item": "food/broth"}]})
        ),
        None
    );
    assert!(
        check(&mut editing, json!({"table": "chest"}))
            .unwrap()
            .contains("no loot table chest")
    );
    assert!(
        check(&mut editing, json!({"items": [{"item": "food/stew"}]}))
            .unwrap()
            .contains("food/stew")
    );
    let own =
        json!({"table": {"bands": [{"from": 1, "pools": [{"chance": 1, "items": ["bread", "gold-bar"]}]}]}});
    assert!(check(&mut editing, own).unwrap().contains("gold-bar"));
    assert_eq!(
        check(&mut editing, json!({"table": "stock-items:chest"})),
        None,
        "a package not read passes"
    );

    let chest = |loot: Value| {
        let mut p = Placement::new("stock-objects:chest", 100.0, 100.0);
        p.settings = Some(map(json!({ "loot": loot })));
        p
    };
    assert!(editing.place_object(chest(json!({"table": "chest"}))).is_err());
    let placed = editing.place_object(chest(json!({"table": "box"}))).unwrap();
    let change = |loot: Value| Change {
        settings: Some(map(json!({ "loot": loot }))),
        ..Change::default()
    };
    let why = editing
        .change_objects(
            std::slice::from_ref(&placed),
            &change(json!({"items": [{"item": "stew"}]})),
        )
        .unwrap_err();
    assert!(why.contains("stew"), "{why}");
    editing
        .change_objects(&[placed], &change(json!({"table": "sack"})))
        .unwrap();
}

use serde_json::{Map, Value, json};
use wanderdelve_source::Manifest;

use crate::Editing;
use crate::growing::{Shelf, Tile};

fn map(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => panic!("not an object"),
    }
}

fn tile(name: &str, kinds: &[&str]) -> Tile {
    Tile {
        name: name.into(),
        kinds: kinds.iter().map(|k| k.to_string()).collect(),
    }
}

/// The Land's own package with a farm collection of a barn and two cottages in a variant set, an
/// older version of the barn, and a well in no collection; and package bio with a tower.
fn open() -> (tempfile::TempDir, Editing) {
    let (dir, installed) = crate::surface_tests::package();
    let tower = installed.join("bio/records/structures");
    std::fs::create_dir_all(&tower).unwrap();
    std::fs::write(
        tower.join("towr0001.json"),
        json!({"id": "towr0001", "name": "Tower"}).to_string(),
    )
    .unwrap();
    let mut editing = Editing::open(&dir.path().join("hills"), None).unwrap();
    editing.read_biomes(&[installed]).unwrap();
    let records = &mut editing.package.records;
    records
        .insert(
            "structure-collections",
            "farm0000",
            map(json!({"id": "farm0000", "name": "farm"})),
        )
        .unwrap();
    for (id, more) in [
        ("barn0002", json!({"name": "Barn", "collection": "farm0000"})),
        (
            "barn0001",
            json!({"name": "Barn", "collection": "farm0000", "revisionOf": "barn0002"}),
        ),
        (
            "cott0002",
            json!({"name": "Cottage B", "collection": "farm0000", "variantSet": "cottage"}),
        ),
        (
            "cott0001",
            json!({"name": "Cottage A", "collection": "farm0000", "variantSet": "cottage"}),
        ),
        ("well0001", json!({"name": "Well"})),
    ] {
        let mut r = more;
        r["id"] = json!(id);
        records.insert("structures", id, map(r)).unwrap();
    }
    (dir, editing)
}

#[test]
fn the_library_lists_the_latest_structures_by_collection_a_variant_set_one_tile() {
    let (_dir, mut editing) = open();
    let shelves = editing.structure_library().unwrap();
    let shelf = |name: &str, package: &str, tiles: Vec<Tile>| Shelf {
        name: name.into(),
        package: package.into(),
        tiles,
    };
    assert_eq!(
        shelves,
        [
            shelf(
                "farm",
                "hills",
                vec![
                    tile("Barn", &["barn0002"]),
                    tile("cottage", &["cott0001", "cott0002"])
                ]
            ),
            shelf("other", "hills", vec![tile("Well", &["well0001"])]),
            shelf("other", "bio", vec![tile("Tower", &["bio:towr0001"])]),
        ]
    );
}

#[test]
fn what_the_library_lists_can_be_placed() {
    let (_dir, mut editing) = open();
    for shelf in editing.structure_library().unwrap() {
        for kind in shelf.tiles.iter().flat_map(|t| &t.kinds) {
            assert!(editing.plan(kind).is_ok(), "{kind}");
        }
    }
}

#[test]
fn a_package_with_no_structures_has_an_empty_library() {
    let dir = tempfile::tempdir().unwrap();
    let mut package = wanderdelve_source::Package::new(Manifest::new("bare", "Bare"));
    package.lands.insert(
        "main".into(),
        wanderdelve_source::land::Land::new("main").unwrap(),
    );
    package.write(dir.path()).unwrap();
    let mut editing = Editing::open(dir.path(), None).unwrap();
    assert!(editing.structure_library().unwrap().is_empty());
}

use super::collections::Collection;
use super::kit::*;
use super::rebuild::rebuild;
use serde_json::{Value, json};
use std::path::Path;

fn package() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let objects = dir.path().join("assets/objects");
    std::fs::create_dir_all(&objects).unwrap();
    for (id, collection, name) in [
        ("b1", "yard", "crate"),
        ("b2", "yard", "barrel"),
        ("b3", "lane", "crate"),
    ] {
        let meta = json!({"name": name, "tags": ["old"], "collection": collection, "file": format!("{id}.object.json")});
        std::fs::write(objects.join(format!("{id}.json")), meta.to_string()).unwrap();
        std::fs::write(objects.join(format!("{id}.object.json")), "{\"old\": true}\n").unwrap();
    }
    let meadow = objects.join("meadow");
    std::fs::create_dir_all(&meadow).unwrap();
    let meta = json!({"name": "crate", "collection": "meadow", "file": "m1.object.json"});
    std::fs::write(meadow.join("m1.json"), meta.to_string()).unwrap();
    std::fs::write(meadow.join("m1.object.json"), "{\"old\": true}\n").unwrap();
    dir
}

fn read(dir: &Path, file: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(dir.join("assets/objects").join(file)).unwrap()).unwrap()
}

fn yard() -> Vec<Made> {
    vec![made(
        "crate",
        vec![cuboid([2.6, 2.6, 2.6], [0., 1.3, 0.], Paint::Wood)],
    )]
}

fn yard_with_a_stranger() -> Vec<Made> {
    let mut all = yard();
    all.push(made(
        "anvil",
        vec![cuboid([1., 1., 1.], [0., 0.5, 0.], Paint::Steel)],
    ));
    all
}

const YARD: Collection = Collection {
    name: "yard",
    build: yard,
};

#[test]
fn a_collection_replaces_its_objects_by_name_keeping_their_ids_and_metadata() {
    let dir = package();
    let report = rebuild(dir.path(), &[YARD], &[], false).unwrap();
    assert_eq!(report, json!({"yard": {"built": 1, "left": ["barrel"]}}));
    let crate_ = read(dir.path(), "b1.object.json");
    assert_eq!(crate_["height"], json!(2.6));
    assert!(crate_.get("footprint").is_some() && crate_.get("solid").is_some());
    assert_eq!(read(dir.path(), "b1.json")["tags"], json!(["old"]));
    // Another collection's crate, and what has no recipe yet, are left as they were.
    assert_eq!(read(dir.path(), "b3.object.json"), json!({"old": true}));
    assert_eq!(read(dir.path(), "b2.object.json"), json!({"old": true}));
}

#[test]
fn nothing_is_written_when_an_object_has_nothing_to_replace() {
    let dir = package();
    let stranger = Collection {
        name: "yard",
        build: yard_with_a_stranger,
    };
    let said = rebuild(dir.path(), &[stranger], &[], false)
        .unwrap_err()
        .to_string();
    assert!(said.contains("no anvil"), "{said}");
    assert_eq!(read(dir.path(), "b1.object.json"), json!({"old": true}));
}

#[test]
fn only_the_collections_named_are_built_and_one_with_no_recipes_is_refused() {
    let dir = package();
    let lane = Collection {
        name: "lane",
        build: yard,
    };
    let report = rebuild(dir.path(), &[YARD, lane], &["lane".into()], false).unwrap();
    assert_eq!(report, json!({"lane": {"built": 1, "left": []}}));
    assert_eq!(read(dir.path(), "b1.object.json"), json!({"old": true}));
    let said = rebuild(dir.path(), &[YARD], &["mill".into()], false)
        .unwrap_err()
        .to_string();
    assert!(said.contains("no recipes for collection mill"), "{said}");
}

#[test]
fn objects_in_a_folder_are_replaced_in_that_folder() {
    let dir = package();
    let meadow = Collection {
        name: "meadow",
        build: yard,
    };
    let report = rebuild(dir.path(), &[meadow], &[], false).unwrap();
    assert_eq!(report, json!({"meadow": {"built": 1, "left": []}}));
    assert_eq!(read(dir.path(), "meadow/m1.object.json")["height"], json!(2.6));
    assert!(!dir.path().join("assets/objects/m1.object.json").exists());
}

#[test]
fn an_object_whose_shapes_are_kept_keeps_its_baked_geometry() {
    let dir = package();
    let mut old = yard()[0].definition().unwrap();
    old.insert("height".into(), json!(9.0));
    old.insert("footprint".into(), json!({"kept": true}));
    old.insert("solid".into(), json!({"kept": true}));
    let file = dir.path().join("assets/objects/b1.object.json");
    std::fs::write(&file, Value::Object(old.clone()).to_string()).unwrap();
    fn kept() -> Vec<Made> {
        let mut old = yard()[0].definition().unwrap();
        old.insert("height".into(), json!(9.0));
        old.insert("footprint".into(), json!({"kept": true}));
        old.insert("solid".into(), json!({"kept": true}));
        let mut m = made("crate", vec![]);
        for (k, v) in old {
            m = m.with(&k, v);
        }
        vec![m]
    }
    let keeper = Collection {
        name: "yard",
        build: kept,
    };
    rebuild(dir.path(), &[keeper], &[], false).unwrap();
    let now = read(dir.path(), "b1.object.json");
    assert_eq!(
        (now["height"].clone(), now["solid"].clone()),
        (json!(9.0), json!({"kept": true}))
    );
    // A recipe that changes its shapes has them worked out again.
    rebuild(dir.path(), &[YARD], &[], false).unwrap();
    assert_eq!(read(dir.path(), "b1.object.json")["height"], json!(2.6));
}

fn yard_with_new_lamps() -> Vec<Made> {
    let mut all = yard();
    all.extend(
        set("yard", "lamp", 2, |_, _| {
            vec![post(0.5, 6., [0., 3., 0.], Paint::Iron)]
        })
        .into_iter()
        .map(|m| m.tagged(&["lamp", "light"])),
    );
    all
}

#[test]
fn added_objects_get_new_ids_and_metadata_the_same_each_time() {
    let dir = package();
    const LAMPS: Collection = Collection {
        name: "yard",
        build: yard_with_new_lamps,
    };
    let report = rebuild(dir.path(), &[LAMPS], &[], true).unwrap();
    assert_eq!(report["yard"]["added"], json!(2));
    let metas: Vec<Value> = std::fs::read_dir(dir.path().join("assets/objects"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_file() && !p.to_string_lossy().ends_with(".object.json"))
        .map(|p| serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap())
        .filter(|m: &Value| m["set"] == json!("lamp"))
        .collect();
    assert_eq!(metas.len(), 2);
    let lamp = metas.iter().find(|m| m["name"] == json!("lamp 1")).unwrap();
    assert_eq!(
        (lamp["tags"].clone(), lamp["collection"].clone()),
        (json!(["lamp", "light"]), json!("yard"))
    );
    let file = lamp["file"].as_str().unwrap();
    assert_eq!(file.len(), "12345678.object.json".len());
    assert_eq!(read(dir.path(), file)["height"], json!(6.0));
    // Built again, they're found by name and replaced, not added twice.
    let again = rebuild(dir.path(), &[LAMPS], &[], true).unwrap();
    assert_eq!(again["yard"]["added"], json!(0));
    // The old crate was replaced as before, keeping its id.
    assert_eq!(read(dir.path(), "b1.object.json")["height"], json!(2.6));
}

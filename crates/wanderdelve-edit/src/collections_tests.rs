use serde_json::{Value, json};
use wanderdelve_source::{Manifest, Package};

use crate::{
    catalog::Catalog,
    catalog_definitions::{Definition, Fields},
    images::{Pixel, Pixels},
};

fn fields(v: Value) -> Fields {
    v.as_object().unwrap().clone()
}

fn rows(ink: u8) -> Value {
    let mut p = Pixels::clear(32);
    p.fill([0, 0], Some(Pixel { ink, opacity: 4 }));
    p.rows()
}

/// A package with two oaks in a variant set and a sign wearing an image, all in "yard", and a rock
/// in no collection.
fn package(slug: &str) -> (tempfile::TempDir, Catalog) {
    let dir = tempfile::tempdir().unwrap();
    Package::new(Manifest::new(slug, "Workshop"))
        .write(dir.path())
        .unwrap();
    let mut c = Catalog::open(dir.path()).unwrap();
    let post = |image: &str| {
        json!([{"type": "box", "size": [1, 1, 1], "at": [0, 0.5, 0], "turn": [0, 0, 0], "color": 0,
            "decals": [{"image": image, "face": "0,0,1", "at": [0.5, 0.5], "size": [1, 1], "turn": 0}]}])
    };
    let mut add = |what, name: &str, v: Value| {
        c.add_definition(what, name, &fields(v)).unwrap();
    };
    let image = json!({"id": "anchor01", "collection": "yard", "rows": rows(b'a')});
    add(Definition::Image, "Anchor", image);
    for id in ["oak00001", "oak00002"] {
        let oak = json!({"id": id, "collection": "yard", "set": "great oak", "tags": ["tree"]});
        add(Definition::Object, "Oak", oak);
    }
    let sign = json!({"id": "sign0001", "collection": "yard", "pieces": post("anchor01")});
    add(Definition::Object, "Sign", sign);
    add(Definition::Object, "Rock", json!({"id": "rock0001"}));
    c.end_step();
    (dir, c)
}

fn names(c: &Catalog) -> Vec<String> {
    c.collections().unwrap().into_iter().collect()
}

#[test]
fn renaming_a_collection_renames_what_names_its_sets_and_undoes_as_one_step() {
    let (_dir, mut c) = package("workshop");
    let biome = json!({"trees": ["workshop:yard/great oak", "yard/great oak", "yard/other"]});
    c.set_record("biomes", "grove", Some(fields(biome.clone())))
        .unwrap();
    c.end_step();
    assert_eq!(names(&c), ["yard"]);
    assert!(c.rename_collection("yard", "a/b").is_err());
    c.rename_collection("yard", " garden ").unwrap();
    c.end_step();
    assert_eq!(names(&c), ["garden"]);
    let trees = &c.get("biomes", "grove").unwrap()["trees"];
    assert_eq!(
        *trees,
        json!(["workshop:garden/great oak", "garden/great oak", "yard/other"])
    );
    let oak = &c.shelved(Definition::Object).unwrap()[0];
    assert_eq!(
        (oak.name.as_str(), oak.set.as_deref()),
        ("Oak", Some("great oak"))
    );
    assert_eq!(oak.tags, ["tree"]);
    assert!(c.undo());
    assert_eq!(names(&c), ["yard"]);
    assert_eq!(c.get("biomes", "grove").unwrap()["trees"], biome["trees"]);
    let rock = fields(json!({"collection": "stones"}));
    c.change_definition(Definition::Object, "rock0001", &rock)
        .unwrap();
    assert!(c.rename_collection("stones", "yard").is_err(), "they'd be mixed");
}

#[test]
fn removing_a_collection_takes_all_in_it_and_says_what_else_uses_it() {
    let (_dir, mut c) = package("workshop");
    assert_eq!(c.collection_uses("yard").unwrap(), [""; 0], "only itself");
    let yard = fields(json!({"id": "yard0001", "objects": [{"type": "oak00002", "at": [0, 0]}]}));
    c.add_definition(Definition::Template, "Yard", &yard).unwrap();
    assert_eq!(c.collection_uses("yard").unwrap(), ["templates/yard0001"]);
    c.remove_collection("yard").unwrap();
    let left = c.shelved(Definition::Object).unwrap();
    assert_eq!(
        left.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        ["rock0001"]
    );
    assert!(c.shelved(Definition::Image).unwrap().is_empty());
}

#[test]
fn a_collection_goes_to_a_file_and_into_another_package() {
    let (_dir, c) = package("workshop");
    let file = c.export_collection("yard").unwrap();
    assert_eq!(file["objects"].as_array().unwrap().len(), 3);
    assert!(file["objects"][0].get("collection").is_none());
    let dir = tempfile::tempdir().unwrap();
    Package::new(Manifest::new("harbour", "Harbour"))
        .write(dir.path())
        .unwrap();
    let mut to = Catalog::open(dir.path()).unwrap();
    let came = to.import_collection(&file, "file").unwrap();
    assert_eq!(
        (came.collection.as_str(), came.objects, came.images),
        ("yard", 3, 1)
    );
    to.save().unwrap();
    let to = Catalog::open(dir.path()).unwrap();
    let sign = to.definition(Definition::Object, "sign0001").unwrap();
    assert_eq!(
        (&sign["source"], &sign["collection"]),
        (&json!("yard"), &json!("yard"))
    );
    assert_eq!(
        to.export_collection("yard").unwrap()["images"][0]["rows"],
        rows(b'a')
    );
}

#[test]
fn what_comes_in_gives_way_to_whats_here() {
    let (_dir, mut c) = package("workshop");
    let mut file = c.export_collection("yard").unwrap();
    let came = c.import_collection(&file, "file").unwrap();
    c.end_step();
    assert_eq!(
        (came.collection.as_str(), came.images),
        ("yard 2", 0),
        "the same image"
    );
    let shelf = |c: &Catalog, name: &str| {
        let mut all = c.shelved(Definition::Object).unwrap();
        all.retain(|s| s.collection == name && s.name == "Sign");
        c.definition(Definition::Object, &all[0].id).unwrap()
    };
    let sign = shelf(&c, "yard 2");
    assert_ne!(sign["id"], "sign0001");
    assert_eq!(sign["pieces"][0]["decals"][0]["image"], "anchor01");

    file["images"][0]["rows"] = rows(b'3');
    c.import_collection(&file, "file").unwrap();
    c.end_step();
    let worn = shelf(&c, "yard 3")["pieces"][0]["decals"][0]["image"].clone();
    let image = c.definition(Definition::Image, worn.as_str().unwrap()).unwrap();
    assert_eq!(image["rows"], rows(b'3'), "a new one, which it wears");
    let first = c.definition(Definition::Image, "anchor01").unwrap();
    assert_eq!(first["rows"], rows(b'a'));
    assert!(c.undo() && c.undo());
    assert_eq!(names(&c), ["yard"]);
}

#[test]
fn a_file_with_anything_wrong_adds_nothing() {
    let (_dir, mut c) = package("workshop");
    let mut file = c.export_collection("yard").unwrap();
    file["objects"][2]["pieces"] = json!([]);
    let why = c.import_collection(&file, "file").unwrap_err();
    assert!(why.starts_with("Sign: "), "{why}");
    assert!(c.import_collection(&json!({"objects": 3}), "file").is_err());
    assert!(c.import_collection(&json!([]), "file").is_err());
    assert_eq!(names(&c), ["yard"]);
}

use serde_json::{Value, json};
use wanderdelve_source::{Dependency, Manifest, Package};

use crate::catalog::Catalog;
use crate::catalog_items_tests::fields;

/// A World listing smithing, another package's, and the package installed beside it.
fn world() -> (tempfile::TempDir, Catalog) {
    let dir = tempfile::tempdir().unwrap();
    let installed = dir.path().join("installed");
    let mut base = Package::new(Manifest::new("base", "Base"));
    let smithing = json!({
        "id": "smithing", "name": "Smithing", "kind": "primary",
        "items": [{"id": "nails", "name": "Nails", "quality": "common", "itemLevel": 1}],
        "recipes": [
            {"id": "nails", "learn": 1, "gray": 40, "reagents": [], "makes": {"item": "smithing/nails"}},
            {"id": "bracers", "learn": 20, "gray": 60, "reagents": [], "makes": {"item": "smithing/nails"}}
        ]
    });
    base.records
        .insert("professions", "smithing", fields(smithing))
        .unwrap();
    base.write(&installed.join("base")).unwrap();
    let mut manifest = Manifest::new("vale", "Vale");
    manifest.dependencies.push(Dependency {
        slug: "base".into(),
        version: Some("0.1.0".parse().unwrap()),
        hash: None,
    });
    let mut package = Package::new(manifest);
    let world = json!({"name": "Vale", "professions": {"smithing": "base:smithing"}});
    package
        .records
        .insert("world", "settings", fields(world))
        .unwrap();
    package.write(&dir.path().join("vale")).unwrap();
    let mut c = Catalog::open(&dir.path().join("vale")).unwrap();
    c.read_among(&[installed]).unwrap();
    (dir, c)
}

#[test]
fn a_profession_of_the_package_s_own_is_edited_as_it_is() {
    let (_dir, mut c) = world();
    let id = c.add_profession("Glassblowing").unwrap();
    assert!(c.professions().iter().any(|p| p.name == id && p.own && p.listed));
    let recipe = c.add_entry(&id, "recipes", None).unwrap();
    assert_eq!(recipe, "new-recipe");
    assert!(
        c.check_profession(&id)
            .unwrap()
            .iter()
            .any(|p| p.contains("makes nothing"))
    );
    let item = c.add_entry(&id, "items", None).unwrap();
    let made = json!({"id": recipe, "learn": 1, "gray": 40, "reagents": [], "makes": {"item": format!("{id}/{item}")}});
    c.put_entry(&id, "recipes", &made).unwrap();
    assert!(c.check_profession(&id).unwrap().is_empty());
    let wrong = json!({"id": recipe, "learn": 1, "gray": 40, "reagents": [{"item": "glassblowing/sand", "count": 1}], "makes": {"item": format!("{id}/{item}")}});
    c.put_entry(&id, "recipes", &wrong).unwrap();
    assert!(c.check_profession(&id).unwrap()[0].contains("glassblowing/sand"));
    c.change_profession(&id, &fields(json!({"description": "Sand into glass."})))
        .unwrap();
    assert!(c.change_profession(&id, &fields(json!({"recipes": []}))).is_err());
    c.remove_entry(&id, "items", &item).unwrap();
    c.remove_profession(&id).unwrap();
    assert!(!c.listed_professions().contains_key(&id));
}

#[test]
fn another_package_s_profession_is_edited_through_the_world_s_change_to_it() {
    let (_dir, mut c) = world();
    assert!(
        c.professions()
            .iter()
            .any(|p| p.name == "smithing" && !p.own && !p.changed)
    );
    assert!(c.check_profession("smithing").unwrap().is_empty());
    let nails = c.profession("smithing").unwrap()["recipes"][0].clone();
    let copy = c.add_entry("smithing", "recipes", Some(&nails)).unwrap();
    assert_eq!(copy, "nails-copy");
    c.remove_entry("smithing", "recipes", "bracers").unwrap();
    assert!(
        c.remove_entry("smithing", "items", "nails")
            .unwrap_err()
            .contains("can't go")
    );
    let change = c.of("professions").next().unwrap().1.clone();
    assert_eq!(change["$overrides"], "base:smithing");
    assert_eq!(change["remove"], json!({"recipes": ["bracers"]}));
    assert_eq!(change["recipes"].as_array().unwrap().len(), 1, "only what's new");
    let made: Vec<String> = c.profession("smithing").unwrap()["recipes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(made, ["nails", "nails-copy"]);
    // Putting back what was taken, as it was, leaves no change at all.
    c.remove_entry("smithing", "recipes", "nails-copy").unwrap();
    let bracers: Value = json!({"id": "bracers", "learn": 20, "gray": 60, "reagents": [], "makes": {"item": "smithing/nails"}});
    c.put_entry("smithing", "recipes", &bracers).unwrap();
    assert!(c.of("professions").next().is_none());
    assert!(
        c.change_profession("smithing", &fields(json!({"name": "Forging"})))
            .is_err()
    );
    c.unlist_profession("smithing").unwrap();
    assert!(c.professions().is_empty());
}

#[test]
fn a_recipe_learned_at_the_top_of_the_skill_may_be_gray_from_the_start() {
    let (_dir, mut c) = world();
    let id = c.add_profession("Glassblowing").unwrap();
    let item = c.add_entry(&id, "items", None).unwrap();
    let recipe = |learn: i64, gray: i64| json!({"id": "late", "learn": learn, "gray": gray, "reagents": [], "makes": {"item": format!("{id}/{item}")}});
    c.put_entry(&id, "recipes", &recipe(120, 100)).unwrap();
    assert!(
        c.check_profession(&id)
            .unwrap()
            .iter()
            .any(|p| p.contains("late goes gray"))
    );
    c.put_entry(&id, "recipes", &recipe(300, 300)).unwrap();
    assert!(
        c.check_profession(&id).unwrap().is_empty(),
        "nothing left to give at the top"
    );
}

use serde_json::{Map, json};
use wanderdelve_source::{Manifest, Package, Records};

use crate::catalog::Catalog;
use crate::catalog_items::{Choice, ITEMS, Mode, budget_of};
use crate::testing::fields;

/// An empty package's source, opened to edit.
pub(crate) fn catalog() -> (tempfile::TempDir, Catalog) {
    let dir = tempfile::tempdir().unwrap();
    Package::new(Manifest::new("gear", "Gear"))
        .write(dir.path())
        .unwrap();
    let catalog = Catalog::open(dir.path()).unwrap();
    (dir, catalog)
}

#[test]
fn a_new_item_gets_standard_stats_kept_standard_as_its_budget_changes() {
    let (_dir, mut c) = catalog();
    let id = c.add_item("Hide Vest", &Map::new()).unwrap();
    assert_eq!(id, "hide-vest");
    let vest = c.item(&id).unwrap();
    assert_eq!(
        (vest["slot"].as_str(), vest["armorType"].as_str()),
        (Some("chest"), Some("leather"))
    );
    let budget = c.item_budget(&id).unwrap();
    // A small budget can round a secondary away, so the choice found may be a simpler one.
    assert_eq!(budget.mode, Mode::Guided);
    assert!(
        (budget.spent - budget.budget).abs() <= 1.0,
        "standard stats spend the budget"
    );
    let rare = c.change_item(&id, &fields(json!({"itemLevel": 100}))).unwrap();
    assert!(budget_of(&rare) > budget.budget);
    assert_eq!(
        c.item_budget(&id).unwrap().choice,
        Some(Choice::default()),
        "worked out again"
    );
    assert_eq!(c.add_item("Hide Vest", &Map::new()).unwrap(), "hide-vest-2");
}

#[test]
fn an_item_in_a_folder_has_its_bare_id_added_or_changed() {
    let (_dir, mut c) = catalog();
    let id = c
        .add_item("Letter", &fields(json!({"id": "quest/letter"})))
        .unwrap();
    assert_eq!(id, "quest/letter");
    assert_eq!(c.item(&id).unwrap()["id"], "letter");
    c.change_item(&id, &fields(json!({"name": "Old Letter"})))
        .unwrap();
    assert_eq!(c.item(&id).unwrap()["id"], "letter");
    assert!(c.knows_item("letter"));
}

#[test]
fn slots_and_weapon_types_keep_to_their_rules() {
    let (_dir, mut c) = catalog();
    let id = c.add_item("Band", &fields(json!({"slot": "finger"}))).unwrap();
    let band = c.item(&id).unwrap();
    assert!(band.get("armorType").is_none());
    assert!(
        band["stats"].get("primary").is_none(),
        "rings carry no primary stat"
    );
    let wand = c
        .change_item(&id, &fields(json!({"slot": "oneHand", "weaponType": "wand"})))
        .unwrap();
    assert_eq!(wand["caster"], true, "a wand starts as a caster's");
    let shield = c.change_item(&id, &fields(json!({"slot": "offHand"}))).unwrap();
    assert_eq!(
        (shield["weaponType"].as_str(), shield.get("caster")),
        (Some("shield"), None)
    );
    assert!(
        c.change_item(&id, &fields(json!({"quality": "legendary"})))
            .unwrap_err()
            .contains("quality")
    );
    assert!(
        c.change_item(&id, &fields(json!({"stats": {"luck": 4}})))
            .unwrap_err()
            .contains("luck")
    );
}

#[test]
fn stats_by_hand_are_held_to_the_budget_or_fitted_to_it() {
    let (_dir, mut c) = catalog();
    let id = c
        .add_item(
            "Helm",
            &fields(json!({"slot": "head", "armorType": "plate", "itemLevel": 250})),
        )
        .unwrap();
    c.change_item(&id, &fields(json!({"stats": {"strength": 5, "stamina": 3}})))
        .unwrap();
    assert_eq!(c.item_budget(&id).unwrap().mode, Mode::Budget);
    c.change_item(&id, &fields(json!({"stats": {"strength": 500, "stamina": 300}})))
        .unwrap();
    assert_eq!(c.item_budget(&id).unwrap().mode, Mode::Free);
    let stats = c.fit_item(&id).unwrap();
    assert!(stats["strength"] > stats["stamina"], "kept in proportion");
    let b = c.item_budget(&id).unwrap();
    assert!(b.spent <= b.budget + 0.5);
    let three = Choice {
        primary: "strength".into(),
        secondaries: vec!["critRating".into(), "hasteRating".into(), "masteryRating".into()],
        split: 50,
    };
    assert!(
        c.guide_item(&id, &three).unwrap_err().contains("at most"),
        "uncommon has two"
    );
    c.change_item(&id, &fields(json!({"quality": "epic"}))).unwrap();
    c.guide_item(&id, &three).unwrap();
    assert_eq!(c.item_budget(&id).unwrap().choice, Some(three));
}

#[test]
fn loot_tables_name_items_that_are_there_and_steps_undo_and_save() {
    let (dir, mut c) = catalog();
    let id = c
        .add_item(
            "Agate",
            &fields(json!({"slot": "", "kind": "material", "quality": "common"})),
        )
        .unwrap();
    c.end_step();
    let table = |item: &str| {
        fields(
            json!({"name": "Chest", "bands": [{"from": 1, "gold": 4, "pools": [{"chance": 0.5, "items": [item]}]}]}),
        )
    };
    assert!(
        c.put_loot_table("chest", &table("opal"))
            .unwrap_err()
            .contains("opal")
    );
    assert!(
        c.put_loot_table("chest", &fields(json!({"bands": []})))
            .unwrap_err()
            .contains("no bands")
    );
    c.put_loot_table("chest", &table(&id)).unwrap();
    assert!(
        c.remove_items(std::slice::from_ref(&id), false)
            .unwrap_err()
            .contains("loot table chest")
    );
    c.end_step();
    c.remove_loot_table("chest").unwrap();
    c.end_step();
    assert!(c.undo());
    assert!(c.get("loot-tables", "chest").is_some());
    assert!(c.undo() && c.undo());
    assert!(c.get(ITEMS, &id).is_none());
    assert!(c.redo());
    c.save().unwrap();
    let f = wanderdelve_source::files::Folder::open(dir.path()).unwrap();
    let saved = Records::read(&f, "records").unwrap();
    assert_eq!(saved.get(ITEMS, &id).unwrap()["name"], "Agate");
    assert!(!c.changed());
}

#[test]
fn an_item_in_a_collection_is_named_whole_or_by_its_own_id() {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("gear", "Gear"));
    package
        .records
        .insert(ITEMS, "goods/sage", fields(json!({"id": "sage", "name": "Sage"})))
        .unwrap();
    package.write(dir.path()).unwrap();
    let mut c = Catalog::open(dir.path()).unwrap();
    assert!(c.knows_item("goods/sage") && c.knows_item("sage"));
    assert!(!c.knows_item("goods/salt") && !c.knows_item("salt"));
    let id = c.add_profession("Herbalism").unwrap();
    let recipe = |of: &str| {
        json!({"id": "tea", "learn": 1, "gray": 40, "reagents": [{"item": of, "count": 1}],
            "makes": {"item": "goods/sage"}})
    };
    c.add_entry(&id, "recipes", None).unwrap();
    c.remove_entry(&id, "recipes", "new-recipe").unwrap();
    c.put_entry(&id, "recipes", &recipe("sage")).unwrap();
    assert_eq!(c.check_profession(&id).unwrap(), Vec::<String>::new());
    c.put_entry(&id, "recipes", &recipe("goods/salt")).unwrap();
    assert!(c.check_profession(&id).unwrap()[0].contains("goods/salt"));
}

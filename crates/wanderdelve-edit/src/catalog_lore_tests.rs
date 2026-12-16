use crate::cli_tests::package;
use serde_json::json;

#[test]
fn lore_rename_and_undo_cover_notes_links_and_placed_readables() {
    use crate::catalog::Catalog;
    use crate::testing::fields;
    use wanderdelve_source::placements::{Placement, write_lines};
    let dir = package(&["east"]);
    let mut c = Catalog::open(dir.path()).unwrap();
    let mut sign = Placement::new("sign", 0., 0.);
    sign.id = Some("gate".into());
    sign.settings = Some(fields(json!({"text":"Here"})));
    let path = dir.path().join("lands/east/placements");
    std::fs::create_dir_all(&path).unwrap();
    std::fs::write(path.join("0_0.jsonl"), write_lines(&[sign])).unwrap();
    c.put_lore("one", &fields(json!({"name":"One","type":"people"})), true)
        .unwrap();
    c.put_lore("two", &fields(json!({"name":"Two","text":"[[one]]"})), true)
        .unwrap();
    c.set_record("notes", "town", Some(fields(json!({"note":{"people":"one"}}))))
        .unwrap();
    c.set_shown_lore("east", "objects", "gate", &["one".into()], false)
        .unwrap();
    c.save().unwrap();
    c.rename_lore("one", "new").unwrap();
    c.save().unwrap();
    let check = |name: &str| {
        let mut saved = Catalog::open(dir.path()).unwrap();
        let info = saved.show_lore(name).unwrap();
        assert_eq!(info["backlinks"].as_array().unwrap().len(), 2);
        assert_eq!(info["shown"][0]["id"], "gate");
        assert_eq!(info["shown"][0]["recheck"], false);
    };
    check("new");
    assert!(c.undo());
    c.save().unwrap();
    check("one");
    assert!(c.redo());
    c.save().unwrap();
    check("new");
}

#[test]
fn readable_checks_apply_to_items_and_object_settings() {
    use crate::catalog_items_tests::catalog;
    use crate::testing::fields;
    let (_dir, mut c) = catalog();
    for bad in [
        json!({"text":"<i>Hi"}),
        json!({"look":"page"}),
        json!({"text":"a","set":"x".repeat(61)}),
        json!({"text":"a","lore":[{"entry":"one","checked":"wrong"}]}),
    ] {
        assert!(c.add_item("Book", &fields(bad)).is_err());
    }
    let valid = fields(
        json!({"text":"1 < 2","look":"stone","inLibrary":true,"label":"A tablet","lore":[{"entry":"one","checked":"1234abcd"}]}),
    );
    assert!(crate::catalog_lore::readable_problems(&valid).is_empty());
    assert!(!crate::catalog_lore::readable_problems(&fields(json!({"label":"a\nb"}))).is_empty());
}

#[test]
fn what_can_show_lore_is_listed_with_readables_given_or_read() {
    use crate::catalog::Catalog;
    use crate::catalog_lore::{Readables, Shower};
    use crate::testing::fields;
    use wanderdelve_source::placements::{Placement, write_lines};
    let dir = package(&["east"]);
    let placed = |id: &str, settings| {
        let mut p = Placement::new("sign", 0., 0.);
        p.id = Some(id.into());
        p.settings = Some(fields(settings));
        p
    };
    let path = dir.path().join("lands/east/placements");
    std::fs::create_dir_all(&path).unwrap();
    let signs = [
        placed("gate", json!({"text":"Here","label":"Gate sign"})),
        placed("post", json!({"label":"No text"})),
    ];
    std::fs::write(path.join("0_0.jsonl"), write_lines(&signs)).unwrap();
    let mut c = Catalog::open(dir.path()).unwrap();
    c.use_readables(Readables::read(dir.path()).unwrap());
    c.put_lore("one", &fields(json!({"name":"One"})), true).unwrap();
    c.set_land_record("east", "quests", "hunt", Some(fields(json!({"name":"The hunt"}))))
        .unwrap();
    c.set_record("notes", "town", Some(fields(json!({"note":"[[one]]"}))))
        .unwrap();
    let shower = |kind, id: &str, name: &str, lore: &[&str]| Shower {
        land: "east".into(),
        kind,
        id: id.into(),
        name: name.into(),
        lore: lore.iter().map(|l| l.to_string()).collect(),
    };
    let quest = shower("quests", "hunt", "The hunt", &[]);
    let sign = |lore| shower("objects", "gate", "Gate sign", lore);
    assert_eq!(c.lore_showers().unwrap(), [quest.clone(), sign(&[])]);

    c.set_shown_lore("east", "objects", "gate", &["one".into()], false)
        .unwrap();
    assert_eq!(c.lore_showers().unwrap()[1], sign(&["one"]));
    assert_eq!(Vec::from_iter(c.lands_to_write()), ["east"]);
    // What's kept follows what's saved.
    c.save().unwrap();
    assert!(c.lands_to_write().is_empty());
    assert_eq!(c.lore_showers().unwrap(), [quest, sign(&["one"])]);
    c.undo();
    assert_eq!(c.lore_showers().unwrap().last().unwrap(), &sign(&[]));
}

#[test]
fn a_new_entry_gets_a_free_slug_and_its_types_headings() {
    use crate::catalog_lore::starting_text;
    use crate::testing::fields;
    let dir = package(&["east"]);
    let mut c = crate::catalog::Catalog::open(dir.path()).unwrap();
    assert_eq!(c.new_lore_slug("The Salt War").unwrap(), "the-salt-war");
    c.put_lore("the-salt-war", &fields(json!({"name":"The Salt War"})), true)
        .unwrap();
    assert_eq!(c.new_lore_slug("The Salt War").unwrap(), "the-salt-war-2");
    assert_eq!(c.new_lore_slug("?").unwrap(), "entry");
    assert_eq!(
        starting_text("place"),
        "## What it was\n\n## What happened here\n\n## What's left"
    );
    assert_eq!(starting_text("topic"), "");
}

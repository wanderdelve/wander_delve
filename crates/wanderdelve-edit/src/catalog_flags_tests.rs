use serde_json::{Value, json};
use wanderdelve_source::land::Land;
use wanderdelve_source::placements::{Placement, write_lines};
use wanderdelve_source::{Manifest, Package};

use crate::catalog::Catalog;
use crate::catalog_items_tests::catalog;
use crate::testing::fields;

#[test]
fn flags_are_added_changed_and_taken_away() {
    let (_dir, mut c) = catalog();
    let id = c.add_flag("Mayor's cellar").unwrap();
    assert!(wanderdelve_world::flags::is_flag_id(&id), "{id}");
    assert!(c.add_flag("mayor's CELLAR").unwrap_err().contains("another flag"));
    assert!(c.add_flag(" ").unwrap_err().contains("needs a name"));
    assert!(
        c.add_flag(&"long ".repeat(20))
            .unwrap_err()
            .contains("makes no id")
    );
    let f = c
        .change_flag(
            &id,
            &fields(json!({"name": "The cellar", "notes": "Dorcas opens it"})),
        )
        .unwrap();
    assert_eq!(
        (&f["name"], &f["notes"]),
        (&json!("The cellar"), &json!("Dorcas opens it"))
    );
    assert_eq!(c.flag_names()[&id], "The cellar");
    let mut bad = |v| c.change_flag(&id, &fields(v)).unwrap_err();
    assert!(bad(json!({"colour": "red"})).contains("no field"));
    assert!(bad(json!({"notes": 3})).contains("is text"));
    assert!(bad(json!({"name": null})).contains("needs a name"));
    c.remove_flag(&id, false).unwrap();
    assert!(c.flag(&id).unwrap_err().contains("no flag"));
    assert!(c.remove_flag(&id, false).is_err());
}

#[test]
fn a_flag_a_quest_gives_stays_and_one_that_isnt_there_is_a_problem() {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("vale", "Vale"));
    package.lands.insert("main".into(), Land::new("main").unwrap());
    package.write(dir.path()).unwrap();
    let mut c = Catalog::open(dir.path()).unwrap();
    c.read_among(&[]).unwrap();
    let flag = c.add_flag("Cellar").unwrap();
    let quest = c.add_quest("main", "Rats", "", "").unwrap();
    let gives = |flags: Value| fields(json!({ "flags": flags }));
    c.change_quest(&quest, &gives(json!({"accept": [flag], "finish": ["gone"]})))
        .unwrap();
    let problems = c.check_quest(&quest).unwrap();
    let about: Vec<&String> = problems
        .iter()
        .filter(|p| p.contains("a flag it gives"))
        .collect();
    assert_eq!(about, ["a flag it gives, gone isn't in the world"]);
    assert_eq!(c.flag_uses(&flag).unwrap().quests, 1);
    assert!(c.remove_flag(&flag, false).unwrap_err().contains("1 quests"));
    c.remove_flag(&flag, true).unwrap();
}

#[test]
fn a_flag_placed_objects_go_by_stays() {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("vale", "Vale"));
    let mut land = Land::new("main").unwrap();
    let mut door = Placement::new("stock-objects:door", 10.0, 10.0);
    door.id = Some("objdoor1".into());
    door.settings = Some(fields(json!({"present": {"unless": ["cellar"]}})));
    land.placements.add(door.clone()).unwrap();
    package.lands.insert("main".into(), land);
    let flag = fields(json!({"id": "cellar", "name": "Cellar"}));
    package.records.insert("flags", "cellar", flag).unwrap();
    package.write(dir.path()).unwrap();
    let placements = dir.path().join("dungeons/crypt/placements");
    std::fs::create_dir_all(&placements).unwrap();
    std::fs::write(placements.join("0_0.jsonl"), write_lines(&[door])).unwrap();
    let mut c = Catalog::open(dir.path()).unwrap();
    c.read_among(&[]).unwrap();
    assert_eq!(
        c.flag_uses("cellar").unwrap().objects,
        2,
        "on the Land and in the dungeon"
    );
    assert!(
        c.remove_flag("cellar", false)
            .unwrap_err()
            .contains("2 placed objects")
    );
}

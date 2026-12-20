//! Tests of the commands for a package's records.

use crate::cli_tests::{delvedit, package};
use serde_json::json;

#[test]
fn item_and_loot_table_edit_a_package_s_items() {
    let dir = package(&[]);
    let f = dir.path().to_str().unwrap();
    let staff = delvedit(&[
        "item",
        "add",
        f,
        "--name",
        "Oak Staff",
        "--fields",
        r#"{"slot": "twoHand", "itemLevel": 200}"#,
    ])
    .unwrap();
    assert_eq!(
        (staff["id"].as_str(), staff["weaponType"].as_str()),
        (Some("oak-staff"), Some("greatsword"))
    );
    let shown = delvedit(&["item", "show", f, "--id", "oak-staff"]).unwrap();
    assert_eq!(shown["budget"]["mode"], "guided");
    let guided = delvedit(&[
        "item",
        "guide",
        f,
        "--id",
        "oak-staff",
        "--primary",
        "intellect",
        "--secondary",
        "masteryRating",
    ]);
    assert!(guided.unwrap()["intellect"].as_f64().unwrap() > 0.0);
    delvedit(&[
        "item",
        "change",
        f,
        "--id",
        "oak-staff",
        "--fields",
        r#"{"stats": {"intellect": 900}}"#,
    ])
    .unwrap();
    assert!(
        delvedit(&["item", "fit", f, "--id", "oak-staff"]).unwrap()["intellect"]
            .as_f64()
            .unwrap()
            < 900.0
    );
    let table = r#"{"bands": [{"from": 1, "gold": 2, "pools": [{"chance": 1, "items": ["oak-staff"]}]}]}"#;
    delvedit(&["loot-table", "put", f, "--id", "box", "--table", table]).unwrap();
    assert_eq!(delvedit(&["loot-table", "list", f]).unwrap()[0]["id"], "box");
    assert!(delvedit(&["item", "remove", f, "--id", "oak-staff"]).is_err());
    delvedit(&["item", "remove", f, "--id", "oak-staff", "--anyway"]).unwrap();
    delvedit(&["loot-table", "remove", f, "--id", "box"]).unwrap();
    assert!(
        delvedit(&["item", "list", f])
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["id"] != "oak-staff")
    );
}

#[test]
fn dialogue_edits_lines_choices_and_openings() {
    let dir = package(&[]);
    let f = dir.path().to_str().unwrap();
    let id = delvedit(&["dialogue", "add", f]).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let line = delvedit(&[
        "dialogue",
        "add-line",
        f,
        "--id",
        &id,
        "--text",
        "Back again?",
        "--at",
        "0,300",
    ])
    .unwrap();
    let line = line["line"].as_str().unwrap().to_string();
    delvedit(&[
        "dialogue",
        "add-choice",
        f,
        "--id",
        &id,
        "--line",
        "hello",
        "--text",
        "Again?",
        "--to",
        &line,
    ])
    .unwrap();
    delvedit(&[
        "dialogue",
        "change-choice",
        f,
        "--id",
        &id,
        "--line",
        "hello",
        "--choice",
        "2",
        "--when",
        r#"{"inLog": ["q1"]}"#,
    ])
    .unwrap();
    delvedit(&[
        "dialogue",
        "opening",
        f,
        "--id",
        &id,
        "--line",
        &line,
        "--when",
        r#"{"finished": ["q1"]}"#,
    ])
    .unwrap();
    let shown = delvedit(&["dialogue", "show", f, "--id", &id]).unwrap();
    assert_eq!(shown["dialogue"]["openings"][0]["line"], json!(line));
    assert_eq!(shown["problems"].as_array().unwrap().len(), 2, "no quest q1");
    delvedit(&[
        "dialogue",
        "move-choice",
        f,
        "--id",
        &id,
        "--line",
        "hello",
        "--choice",
        "2",
    ])
    .unwrap();
    delvedit(&["dialogue", "remove-line", f, "--id", &id, "--line", &line]).unwrap();
    assert!(
        delvedit(&["dialogue", "show", f, "--id", &id]).unwrap()["problems"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    delvedit(&["dialogue", "remove", f, "--id", &id]).unwrap();
}

#[test]
fn faction_adds_changes_and_removes_factions() {
    let dir = package(&[]);
    let f = dir.path().to_str().unwrap();
    let id = delvedit(&["faction", "add", f, "--name", "Lamplighters"]).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let changed = delvedit(&[
        "faction",
        "change",
        f,
        "--id",
        &id,
        "--fields",
        r#"{"group": "Towns", "start": 500}"#,
    ])
    .unwrap();
    assert_eq!(changed["group"], "Towns");
    assert_eq!(
        delvedit(&["faction", "list", f]).unwrap()[0]["start"],
        "500 points"
    );
    assert_eq!(
        delvedit(&["faction", "show", f, "--id", &id]).unwrap()["uses"]["quests"],
        0
    );
    delvedit(&["faction", "remove", f, "--id", &id]).unwrap();
}

#[test]
fn flag_adds_changes_and_removes_flags() {
    let dir = package(&[]);
    let f = dir.path().to_str().unwrap();
    let added = delvedit(&["flag", "add", f, "--name", "Cellar opened"]).unwrap();
    let id = added["id"].as_str().unwrap();
    let notes = r#"{"notes": "Dorcas opens it"}"#;
    delvedit(&["flag", "change", f, "--id", id, "--fields", notes]).unwrap();
    let listed = delvedit(&["flag", "list", f]).unwrap();
    assert_eq!(
        (&listed[0]["name"], &listed[0]["notes"]),
        (&json!("Cellar opened"), &json!("Dorcas opens it"))
    );
    let shown = delvedit(&["flag", "show", f, "--id", id]).unwrap();
    assert_eq!(
        (&shown["flag"]["id"], &shown["uses"]["quests"]),
        (&json!(id), &json!(0))
    );
    delvedit(&["flag", "remove", f, "--id", id]).unwrap();
    assert!(
        delvedit(&["flag", "list", f])
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn origin_adds_and_changes_origins() {
    let dir = package(&[]);
    let f = dir.path().to_str().unwrap();
    let id = delvedit(&["origin", "add", f, "--name", "Marshfolk"]).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    delvedit(&[
        "origin",
        "change",
        f,
        "--id",
        &id,
        "--fields",
        r#"{"description": "Born to the reeds."}"#,
    ])
    .unwrap();
    let listed = delvedit(&["origin", "list", f]).unwrap();
    assert_eq!(listed["origins"][0]["offered"], false);
    assert!(delvedit(&["origin", "offer", f, "--id", &id, "--arrival", "nowhere1"]).is_err());
    assert_eq!(delvedit(&["origin", "bodies", f]).unwrap()[0], "humanoid");
    delvedit(&["origin", "remove", f, "--id", &id]).unwrap();
}

#[test]
fn profession_adds_entries_to_a_package_s_own_profession() {
    let dir = package(&[]);
    let f = dir.path().to_str().unwrap();
    let id = delvedit(&["profession", "add", f, "--name", "Weaving"]).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let item = delvedit(&["profession", "add-entry", f, "--name", &id, "--list", "items"]).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let recipe = format!(
        r#"{{"id": "cloth", "learn": 1, "gray": 30, "reagents": [], "makes": {{"item": "{id}/{item}"}}}}"#
    );
    delvedit(&[
        "profession",
        "put-entry",
        f,
        "--name",
        &id,
        "--list",
        "recipes",
        "--entry",
        &recipe,
    ])
    .unwrap();
    let shown = delvedit(&["profession", "show", f, "--name", &id]).unwrap();
    assert_eq!(shown["problems"], json!([]));
    assert_eq!(
        delvedit(&[
            "profession",
            "add-entry",
            f,
            "--name",
            &id,
            "--list",
            "recipes",
            "--copy",
            "cloth"
        ])
        .unwrap()["id"],
        "cloth-copy"
    );
    delvedit(&[
        "profession",
        "remove-entry",
        f,
        "--name",
        &id,
        "--list",
        "recipes",
        "--id",
        "cloth-copy",
    ])
    .unwrap();
    assert_eq!(
        delvedit(&["profession", "list", f]).unwrap()[0]["listed"],
        true,
        "listed in the World"
    );
    delvedit(&["profession", "remove", f, "--id", &id]).unwrap();
}

#[test]
fn class_adds_parts_and_talents() {
    let dir = package(&[]);
    let f = dir.path().to_str().unwrap();
    let id = delvedit(&["class", "add", f, "--name", "Warden"]).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let key = delvedit(&[
        "class",
        "add-part",
        f,
        "--id",
        &id,
        "--list",
        "resources",
        "--kind",
        "rage",
    ])
    .unwrap();
    assert_eq!(key["id"], "rage");
    let ability = r#"{"id": "strike01", "name": "Strike", "level": 1, "target": "enemy", "range": "melee", "effects": [], "cost": [{"resource": "fury", "amount": 5}]}"#;
    let put = delvedit(&[
        "class",
        "put-part",
        f,
        "--id",
        &id,
        "--list",
        "abilities",
        "--part",
        ability,
    ])
    .unwrap();
    assert!(put["problems"][0].as_str().unwrap().contains("fury"));
    let t = delvedit(&["class", "add-talent", f, "--id", &id, "--level", "15"]).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    delvedit(&["class", "remove-talent", f, "--id", &id, "--talent", &t]).unwrap();
    delvedit(&[
        "class",
        "change",
        f,
        "--id",
        &id,
        "--fields",
        r#"{"weapons": ["axe"]}"#,
    ])
    .unwrap();
    let shown = delvedit(&["class", "show", f, "--id", &id]).unwrap();
    assert_eq!(shown["class"]["startingGear"]["weapon"], "axe");
    assert_eq!(delvedit(&["class", "list", f]).unwrap()[0]["problems"], 1);
    delvedit(&["class", "remove", f, "--id", &id]).unwrap();
}

#[test]
fn quest_adds_quests_and_objectives_on_a_land() {
    let dir = package(&["vale"]);
    let f = dir.path().to_str().unwrap();
    let land = "vale";
    let id = delvedit(&["quest", "add", f, "--land", land, "--name", "Errand"]).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let o = delvedit(&["quest", "add-objective", f, "--id", &id, "--kind", "act"]).unwrap();
    assert_eq!(o["id"], "a");
    let shown = delvedit(&["quest", "show", f, "--id", &id]).unwrap();
    assert!(
        shown["problems"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p == "nothing gives it")
    );
    assert!(shown["pay"]["xp"].as_i64().unwrap() > 0);
    assert_eq!(delvedit(&["quest", "list", f]).unwrap()[0]["id"], id.as_str());
    assert!(
        delvedit(&["quest", "chain", f]).unwrap()["cards"]
            .get(&id)
            .is_some()
    );
    delvedit(&["quest", "remove", f, "--id", &id]).unwrap();
}

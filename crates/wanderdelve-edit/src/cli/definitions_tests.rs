//! Tests of the commands for kinds and plans.

use crate::cli_tests::{delvedit, package};
use serde_json::{Value, json};

#[test]
fn package_definitions_share_a_folder_without_a_land() {
    let dir = package(&[]);
    let at = dir.path().to_str().unwrap();
    let add = |cmd: &str, name: &str, fields: Value| {
        delvedit(&[cmd, "add", at, "--name", name, "--fields", &fields.to_string()]).unwrap()
    };
    let unit = add(
        "npc",
        "Keeper",
        json!({"levels":[4,9],"says":["Greetings"],"look":{"body":"humanoid","height":[5.5,6]}}),
    );
    let object = add(
        "object-kind",
        "Bench",
        json!({"collection":"furniture","set":"seats","lofi":true,"pieces":[{"type":"box","size":[6,2,2],"at":[0,1,0],"turn":[0,0,0],"color":0,"texts":[{"name":"plaque","text":"SIT","ink":"0","face":"0,0,1","at":[0.5,0.5],"size":[4,1]}]}]}),
    );
    let plan = add("structure-plan", "Lodge", json!({}));
    let template = add(
        "template-plan",
        "Furnished lodge",
        json!({"structures":[{"structure":plan["id"],"at":[0,0,0]}],"objects":[{"type":object["id"],"at":[0,-4]}]}),
    );
    let get = |cmd: &str, v: &Value| delvedit(&[cmd, "show", at, "--id", v["id"].as_str().unwrap()]).unwrap();
    assert_eq!(get("npc", &unit)["definition"]["levels"], json!([4, 9]));
    let shown = get("object-kind", &object);
    assert_eq!(shown["details"]["footholds"], json!([2.0]));
    assert_eq!(shown["details"]["triangles"], 14, "its box, and its words' two");
    assert_eq!(shown["definition"]["footprint"]["rect"], json!([6.0, 2.0]));
    assert_eq!(shown["uses"].as_array().unwrap().len(), 1);
    assert!(
        delvedit(&[
            "object-kind",
            "remove",
            at,
            "--id",
            object["id"].as_str().unwrap()
        ])
        .is_err()
    );
    let id = plan["id"].as_str().unwrap();
    delvedit(&[
        "structure-plan",
        "part",
        at,
        "--id",
        id,
        "--path",
        "/floors/0/walls/1/openings",
        "--value",
        r#"{"kind":"window","along":3,"width":4,"height":5,"sill":3}"#,
    ])
    .unwrap();
    let new = get("structure-plan", &plan);
    assert_eq!(
        new["definition"]["floors"][0]["walls"][1]["openings"][0]["kind"],
        "window"
    );
    let saved = get("template-plan", &template);
    let old = &saved["definition"]["structures"][0]["structure"];
    assert_ne!(old, id);
    let revision = get("structure-plan", &json!({"id":old}));
    assert_eq!(revision["definition"]["revisionOf"], id);
    assert!(
        revision["definition"]["floors"][0]["walls"][1]
            .get("openings")
            .is_none()
    );
    assert!(dir.path().join("records/items/pebble.json").exists());
    assert!(!dir.path().join("lands").exists());
}

#[test]
fn checking_structures_lists_each_plans_own_warnings_but_not_its_older_versions() {
    let dir = package(&[]);
    let at = dir.path().to_str().unwrap();
    let plan = delvedit(&["structure-plan", "add", at, "--name", "Lodge", "--fields", "{}"]).unwrap();
    let id = plan["id"].as_str().unwrap();
    let check = || delvedit(&["structure-plan", "check", at]).unwrap();
    let warned = |checked: &Value| {
        let all = checked["warnings"].as_array().unwrap().iter();
        all.filter(|w| w["problem"].as_str().unwrap().contains("candle"))
            .map(|w| w["id"].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(warned(&check()), Vec::<Value>::new());
    let light = r#"{"kind":"candle","at":[1,-5],"up":3}"#;
    let part = |more: &[&str]| {
        let on = [
            "structure-plan",
            "part",
            at,
            "--id",
            id,
            "--path",
            "/floors/0/lights",
        ];
        delvedit(&[&on[..], more].concat()).unwrap()
    };
    part(&["--value", light]);
    assert_eq!(warned(&check()), vec![json!(id)]);
    // A template on it keeps the version with the candle once it's gone from the plan.
    let on_it = json!({"structures": [{"structure": id, "at": [0, 0, 0]}]}).to_string();
    delvedit(&["template-plan", "add", at, "--name", "Home", "--fields", &on_it]).unwrap();
    part(&["--index", "0"]);
    let after = check();
    assert_eq!((&after["checked"], warned(&after)), (&json!(2), vec![]));
}

#[test]
fn changing_a_plans_floors_works_out_their_areas_from_their_pieces_as_adding_does() {
    let dir = package(&[]);
    let at = dir.path().to_str().unwrap();
    let floors = json!({"floors": [{"id": "ground", "y": 0, "height": 12,
        "pieces": [{"op": "add", "rect": [0, 0, 20, 10]}]}], "ground": "ground"});
    let added = delvedit(&[
        "structure-plan",
        "add",
        at,
        "--name",
        "Hut",
        "--fields",
        &floors.to_string(),
    ])
    .unwrap();
    let id = added["id"].as_str().unwrap().to_string();
    assert_eq!(
        added["floors"][0]["areas"].as_array().unwrap().len(),
        1,
        "{added}"
    );
    // The same pieces again, and then others, each with no areas given.
    let bigger = json!({"floors": [{"id": "ground", "y": 0, "height": 12,
        "pieces": [{"op": "add", "rect": [0, 0, 30, 10]}]}]});
    for fields in [floors, bigger] {
        let changed = delvedit(&[
            "structure-plan",
            "change",
            at,
            "--id",
            &id,
            "--fields",
            &fields.to_string(),
        ])
        .unwrap();
        assert_eq!(
            changed["floors"][0]["areas"].as_array().map(Vec::len),
            Some(1),
            "{changed}"
        );
        let checked = delvedit(&["structure-plan", "check", at]).unwrap();
        let problems = checked["problems"].to_string();
        assert!(!problems.contains("Nothing's drawn"), "{problems}");
    }
}

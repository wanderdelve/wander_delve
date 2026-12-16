//! Tests of the commands for a zone's story.

use crate::cli_tests::{delvedit, hills};
use serde_json::{Value, json};

#[test]
fn force_adds_changes_rubs_out_and_removes_a_zones_forces() {
    let dir = hills();
    let at = dir.path().to_str().unwrap();
    let mut add = vec!["zone", "add", at, "--name", "Vale"];
    for p in ["0,0", "900,0", "900,900", "0,900"] {
        add.extend(["--point", p]);
    }
    let zone = delvedit(&add).unwrap();
    let zone = zone["zone"]["id"].as_str().unwrap();
    let fields = r#"{"strokes": [[[0, 0], [100, 0]]], "notes": "Hungry."}"#;
    let add = [
        "force", "add", at, "--zone", zone, "--name", "Wolves", "--fields", fields,
    ];
    let wolves = delvedit(&add).unwrap();
    let id = wolves["id"].as_str().unwrap();
    let change = |fields: &str| delvedit(&["force", "change", at, "--id", id, "--fields", fields]);
    let changed = change(r#"{"loci": [[10, 20]], "notes": null}"#).unwrap();
    assert_eq!(
        (&changed["loci"], &changed["notes"]),
        (&json!([[10.0, 20.0]]), &Value::Null)
    );
    assert!(change(r#"{"id": "other"}"#).is_err() && change(r#"{"color": "red"}"#).is_err());
    let rubbed = delvedit(&["force", "erase", at, "--at", "100,0", "--radius", "40"]).unwrap();
    assert_eq!(rubbed, json!({"changed": [id]}));
    let list = delvedit(&["force", "list", at, "--zone", zone]).unwrap();
    assert_eq!(list[0]["strokes"], json!([[[0.0, 0.0], [60.0, 0.0]]]));
    assert!(delvedit(&["force", "list", at, "--zone", "nope"]).is_err());
    delvedit(&["force", "remove", at, "--id", id]).unwrap();
    assert_eq!(delvedit(&["force", "list", at]).unwrap(), json!([]));
}

#[test]
fn quest_and_npc_plans_are_made_and_placed() {
    let (dir, _) = crate::questing::tests::open();
    let at = dir.path().to_str().unwrap();
    let run = |cmd: &str, what: &str, args: &[&str]| delvedit(&[&[cmd, what, at], args].concat());
    let quests = |what: &str, args: &[&str]| run("quest-plan", what, args);
    let line = quests("add-line", &["--zone", "vale", "--name", "The flood"]).unwrap();
    let line = line["key"].as_str().unwrap();
    let add = ["--zone", "vale", "--name", "Flour", "--line", line];
    let flour = quests("add", &add).unwrap();
    let flour = flour["id"].as_str().unwrap();
    let giver = [
        "--id",
        &format!("quests/{flour}"),
        "--fields",
        r#"{"giver": "Ada"}"#,
    ];
    run("note", "change", &giver).unwrap();
    quests("move", &["--id", flour]).unwrap();
    quests("move", &["--id", flour, "--line", line, "--index", "0"]).unwrap();
    assert_eq!(quests("make", &["--id", flour]).unwrap()["giver"], "ada");
    let linked = quests("link", &["--hub", "mill", "--near"]).unwrap();
    assert_eq!(linked, json!({"hub": "mill", "quests": [flour]}));
    quests("link", &["--id", flour]).unwrap();
    assert!(quests("link", &[]).is_err() && quests("link", &["--hub", "mill"]).is_err());
    let list = quests("list", &["--zone", "vale"]).unwrap();
    assert_eq!(list["lines"][0]["quests"], json!([flour]));
    let plan = &list["quests"][0];
    assert_eq!(
        (&plan["made"], &plan["hub"], &plan["line"]),
        (&json!(true), &json!("mill"), &json!(line))
    );
    quests("remove", &["--id", flour]).unwrap();
    quests("remove-line", &["--line", line]).unwrap();

    let bo = run("npc-plan", "add", &["--zone", "vale", "--name", "Bo"]).unwrap();
    let bo = bo["id"].as_str().unwrap();
    let place = ["--id", bo, "--npc", "miller", "--at", "700,500", "--y", "40"];
    assert_eq!(
        run("npc-plan", "place", &place).unwrap()["at"],
        json!([700.0, 40.0, 500.0])
    );
    let npcs = run("npc-plan", "list", &["--zone", "vale"]).unwrap();
    assert!(npcs.as_array().unwrap().iter().all(|n| n["placed"] == true));
}

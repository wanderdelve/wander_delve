//! Tests of the commands for a dungeon's groups and patrols.

use serde_json::json;
use wanderdelve_source::Package;

use crate::cli_tests::{delvedit, hills};
use crate::dungeons::{DungeonChange, new_dungeon};

#[test]
fn groups_and_patrols_are_added_changed_listed_and_taken_away() {
    let dir = hills();
    new_dungeon(dir.path(), "Cellar", &DungeonChange::default()).unwrap();
    let f = dir.path().to_str().unwrap();
    let run = |args: &[&str]| delvedit(&[args, &[f, "--dungeon", "cellar"]].concat());
    run(&["graph", "section", "add", "--name", "Floor"]).unwrap();
    for name in ["Hall", "Tower"] {
        run(&["graph", "space", "add", "--section", "floor", "--name", name]).unwrap();
    }
    for (name, at) in [("Hall", "0,0,0"), ("Tower", "42,0,0")] {
        let space = name.to_lowercase();
        let mass = ["mass", "add", "--name", name, "--space", &space, "--at", at];
        run(&[&mass[..], &["--size", "40,40", "--height", "16"]].concat()).unwrap();
    }

    let tags = run(&["group", "tags"]).unwrap();
    assert!(tags.as_array().unwrap().contains(&json!("swarm")));
    let g = run(&[
        "group",
        "add",
        "--at",
        "-5,0,0",
        "--difficulty",
        "hard",
        "--tags",
        "melee, swarm",
        "--radius",
        "30",
    ])
    .unwrap();
    assert_eq!(
        g,
        json!({"id": "hall-1", "name": "Hall 1", "masses": ["hall"], "at": [-5.0, 0.0, 0.0],
               "radius": 30.0, "difficulty": "hard", "tags": ["melee", "swarm"]})
    );
    assert!(run(&["group", "add", "--at", "0,0,0", "--tags", "pirates"]).is_err());
    assert!(run(&["group", "add", "--at", "0,0,0", "--difficulty", "brutal"]).is_err());

    let p = run(&["group", "add", "--at", "0,0,5", "--path", "42,0,5; 42,0,-5"]).unwrap();
    assert_eq!(p["name"], "Hall-tower patrol 1");
    assert_eq!(p["masses"], json!(["hall", "tower"]));
    let id = p["id"].as_str().unwrap();
    let still = run(&["group", "change", "--id", id, "--path", "", "--name", "Doorman"]).unwrap();
    assert_eq!((&still["name"], still.get("path")), (&json!("Doorman"), None));
    assert!(run(&["group", "change", "--id", id, "--path", "1,2"]).is_err());

    let all = run(&["group", "list"]).unwrap();
    assert_eq!(all.as_array().unwrap().len(), 2);
    run(&["group", "remove", "--id", "hall-1"]).unwrap();
    let all = run(&["group", "list"]).unwrap();
    assert_eq!(all.as_array().unwrap().len(), 1);
}

#[test]
fn units_are_placed_in_a_group_listed_by_it_and_taken_out_of_it() {
    let dir = hills();
    let mut package = Package::read(dir.path()).unwrap();
    let goblin = json!({"id": "goblin", "name": "Goblin"});
    let serde_json::Value::Object(goblin) = goblin else {
        unreachable!()
    };
    package.records.insert("creatures", "goblin", goblin).unwrap();
    package.write(dir.path()).unwrap();
    new_dungeon(dir.path(), "Cellar", &DungeonChange::default()).unwrap();
    let f = dir.path().to_str().unwrap();
    let run = |args: &[&str]| delvedit(&[args, &[f, "--dungeon", "cellar"]].concat());
    let mass = [
        "mass", "add", "--name", "Hall", "--at", "0,0,0", "--size", "40,40",
    ];
    run(&[&mass[..], &["--height", "16"]].concat()).unwrap();
    run(&["group", "add", "--at", "0,0,0"]).unwrap();
    let place = ["unit", "place", "--creature", "goblin", "--at", "2,2", "--y", "0"];
    let a = run(&[&place[..], &["--group", "hall-1"]].concat()).unwrap();
    assert_eq!(a["group"], "hall-1");
    assert_eq!(
        a.get("respawn"),
        None,
        "it stays dead as long as the dungeon's copies say"
    );
    assert!(
        run(&[&place[..], &["--group", "attic-1"]].concat()).is_err(),
        "a group the dungeon doesn't have"
    );
    let b = run(&place).unwrap();
    let (a, b) = (a["id"].as_str().unwrap(), b["id"].as_str().unwrap());
    let ids = |list: serde_json::Value| -> Vec<String> {
        let list = list.as_array().unwrap().iter();
        list.map(|u| u["id"].as_str().unwrap().to_string()).collect()
    };
    assert_eq!(ids(run(&["unit", "list", "--group", "hall-1"]).unwrap()), [a]);
    run(&["unit", "change", "--id", b, "--group", "hall-1"]).unwrap();
    assert_eq!(ids(run(&["unit", "list", "--group", "hall-1"]).unwrap()).len(), 2);
    let out = run(&["unit", "change", "--id", a, "--group", ""]).unwrap();
    assert_eq!(out[0].get("group"), None);
    assert_eq!(ids(run(&["unit", "list", "--group", "hall-1"]).unwrap()), [b]);
    assert!(run(&["unit", "change", "--id", a]).is_err(), "nothing to change");
}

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

#[test]
fn a_flow_s_groups_stand_and_patrol_on_its_land_s_ground() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    delvedit(&["flow", "add", f, "--name", "Keep", "--at", "100,100"]).unwrap();
    delvedit(&["flow", "add", f, "--name", "Barrow", "--at", "300,100"]).unwrap();
    let run = |args: &[&str]| delvedit(&[args, &[f, "--flow", "keep"]].concat());
    let yard = [
        "mass", "add", "--name", "Yard", "--type", "surface", "--at", "100,100", "--size", "80,40",
    ];
    run(&yard).unwrap();
    let ground = |x: f64, z: f64| {
        let e = crate::Editing::open(dir.path(), Some("main")).unwrap();
        e.terrain.height_at(x, z).unwrap()
    };

    let g = run(&["group", "add", "--at", "90,100", "--difficulty", "hard"]).unwrap();
    assert_eq!((&g["name"], &g["masses"]), (&json!("Yard 1"), &json!(["yard"])));
    assert_eq!(
        g["at"],
        json!([90.0, ground(90.0, 100.0), 100.0]),
        "on the ground there"
    );
    assert_eq!(g["flow"], "keep");
    let patrol = run(&["group", "change", "--id", "yard-1", "--path", "120,100;120,110"]).unwrap();
    assert_eq!(patrol["path"][0], json!([120.0, ground(120.0, 100.0), 100.0]));
    assert_eq!(patrol["name"], "Yard patrol 1");
    assert_eq!(run(&["group", "list"]).unwrap().as_array().unwrap().len(), 1);
    let theirs = delvedit(&["group", "list", f, "--flow", "barrow"]).unwrap();
    assert_eq!(theirs, json!([]), "each flow has its own groups");
    let why = delvedit(&["group", "list", f]).unwrap_err();
    assert!(why.to_string().contains("--flow"), "{why}");
}

#[test]
fn units_are_placed_in_a_flow_s_groups_with_a_respawn_of_their_own_unless_the_land_is_instanced() {
    let dir = hills();
    let mut package = Package::read(dir.path()).unwrap();
    let goblin = json!({"id": "goblin", "name": "Goblin"});
    let serde_json::Value::Object(goblin) = goblin else {
        unreachable!()
    };
    package.records.insert("creatures", "goblin", goblin).unwrap();
    package.write(dir.path()).unwrap();
    let f = dir.path().to_str().unwrap();
    let placed = |instanced: bool| {
        if instanced {
            let mut package = Package::read(dir.path()).unwrap();
            let land = package.lands.get_mut("main").unwrap();
            land.settings
                .insert("instanced".into(), json!({"levels": [1, 2], "players": 1}));
            package.write(dir.path()).unwrap();
        }
        let flow = if instanced { "inner" } else { "outer" };
        let at = if instanced { "300,100" } else { "100,100" };
        delvedit(&["flow", "add", f, "--name", flow, "--at", at]).unwrap();
        let run = |args: &[&str]| delvedit(&[args, &[f, "--flow", flow]].concat());
        let yard = [
            "mass", "add", "--name", "Yard", "--type", "surface", "--at", at, "--size", "40,40",
        ];
        run(&yard).unwrap();
        let g = run(&["group", "add", "--at", at]).unwrap();
        let group = g["id"].as_str().unwrap().to_string();
        let place = [
            "unit",
            "place",
            "--creature",
            "goblin",
            "--at",
            at,
            "--group",
            &group,
        ];
        let unit = run(&place).unwrap();
        assert_eq!(unit["group"], group);
        let listed = run(&["unit", "list", "--group", &group]).unwrap();
        assert_eq!(listed.as_array().unwrap().len(), 1);
        unit
    };
    let outside = placed(false);
    assert_eq!(outside["respawn"], 300.0, "the usual 5 minutes in the open world");
    let inside = placed(true);
    assert_eq!(
        inside.get("respawn"),
        None,
        "an instanced Land's copies say how long"
    );
    let why = delvedit(&[
        "unit",
        "place",
        f,
        "--creature",
        "goblin",
        "--at",
        "100,100",
        "--group",
        "yard-1",
    ]);
    assert!(
        why.unwrap_err().to_string().contains("--flow"),
        "a group is in a flow"
    );
}

#[test]
fn a_land_lists_each_flow_s_stages_apart_and_sums_up_one_with_dungeon_stages() {
    let dir = hills();
    let mut package = Package::read(dir.path()).unwrap();
    let goblin = json!({"id": "goblin", "name": "Goblin"});
    let serde_json::Value::Object(goblin) = goblin else {
        unreachable!()
    };
    package.records.insert("creatures", "goblin", goblin).unwrap();
    package.write(dir.path()).unwrap();
    let f = dir.path().to_str().unwrap();
    let run = |flow: &str, args: &[&str]| delvedit(&[args, &[f, "--flow", flow]].concat());
    delvedit(&["flow", "add", f, "--name", "west", "--at", "100,100"]).unwrap();
    delvedit(&["flow", "add", f, "--name", "east", "--at", "300,100"]).unwrap();
    let west = run("west", &["group", "add", "--at", "100,100"]).unwrap();
    let yard = [
        "mass", "add", "--name", "Yard", "--type", "surface", "--at", "300,100", "--size", "40,40",
    ];
    run("east", &yard).unwrap();
    let g = run("east", &["group", "add", "--at", "300,100"]).unwrap();
    let group = g["id"].as_str().unwrap();
    fn place(at: &str) -> [&str; 6] {
        ["unit", "place", "--creature", "goblin", "--at", at]
    }
    run("east", &[&place("302,100")[..], &["--group", group]].concat()).unwrap();
    let stray = delvedit(&[&place("305,105")[..], &[f]].concat()).unwrap();
    delvedit(&[&place("200,200")[..], &[f]].concat()).unwrap();
    let lost = delvedit(&[&place("210,200")[..], &[f]].concat()).unwrap();
    let lost = lost["id"].as_str().unwrap();
    let mut package = Package::read(dir.path()).unwrap();
    let land = package.lands.get_mut("main").unwrap();
    let mut row = land.records.get("spawns", lost).unwrap().clone();
    row.insert("group".into(), "nowhere-1".into());
    land.records.insert("spawns", lost, row).unwrap();
    package.write(dir.path()).unwrap();
    let ready = delvedit(&["check", "ready", f]).unwrap();
    let found: Vec<(String, String, String)> = ready["notReady"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["kind"] == "group" || r["kind"] == "unit")
        .map(|r| {
            let s = |k: &str| r[k].as_str().unwrap_or_default().to_string();
            (s("flow"), s("why"), s("id"))
        })
        .collect();
    let stray = stray["id"].as_str().unwrap();
    assert_eq!(
        found,
        [
            ("".into(), "no-group".into(), lost.into()),
            ("east".into(), "ungrouped".into(), stray.into()),
            (
                "west".into(),
                "massless".into(),
                west["id"].as_str().unwrap().into()
            ),
        ]
    );
    let stages = run("east", &["dungeon", "stages"]).unwrap();
    let row = |stage: &str| {
        stages
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["stage"] == stage)
            .unwrap()
            .clone()
    };
    assert_eq!(
        (&row("units")["count"], &row("units")["notReady"]),
        (&json!(1), &json!(1))
    );
    assert_eq!(
        (&row("groups")["count"], &row("groups")["notReady"]),
        (&json!(1), &json!(0))
    );
    let why = delvedit(&["dungeon", "stages", f]).unwrap_err();
    assert!(why.to_string().contains("--flow"), "{why}");
}

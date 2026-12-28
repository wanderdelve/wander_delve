//! Tests of the commands for a dungeon's masses.

use clap::Parser;
use serde_json::json;

use crate::cli::{Cli, run as run_cli};

use crate::cli_tests::{delvedit, hills};
use crate::dungeons::{DungeonChange, new_dungeon};

#[test]
fn masses_and_markings_are_added_changed_listed_and_taken_away() {
    let dir = hills();
    new_dungeon(dir.path(), "Cellar", &DungeonChange::default()).unwrap();
    let f = dir.path().to_str().unwrap();
    let run = |args: &[&str]| delvedit(&[args, &[f, "--dungeon", "cellar"]].concat());
    run(&["graph", "section", "add", "--name", "Floor"]).unwrap();
    for name in ["Hall", "Tower"] {
        run(&["graph", "space", "add", "--section", "floor", "--name", name]).unwrap();
    }
    run(&["graph", "path", "add", "--between", "hall,tower"]).unwrap();

    let hall = run(&[
        "mass", "add", "--name", "Hall", "--space", "hall", "--at", "0,0,0", "--size", "40,20", "--height",
        "16",
    ])
    .unwrap();
    assert_eq!(
        hall,
        json!({"id": "hall", "name": "Hall", "space": "hall", "shape": "box", "at": [0.0, 0.0, 0.0],
               "size": [40.0, 20.0], "height": 16.0})
    );
    let tower = run(&[
        "mass", "add", "--name", "Tower", "--space", "tower", "--at", "40,12,0", "--radius", "10",
        "--height", "20", "--turn", "15",
    ])
    .unwrap();
    assert_eq!((&tower["shape"], &tower["turn"]), (&json!("round"), &json!(15.0)));
    let apart = run(&["mass", "change", "--id", "tower", "--structure", "The tower"]).unwrap();
    assert_eq!(
        apart["structure"], "The tower",
        "it names the structure its plan goes in"
    );
    let back = run(&["mass", "change", "--id", "tower", "--structure", ""]).unwrap();
    assert!(
        back.get("structure").is_none(),
        "empty puts it back in the usual one"
    );
    let bad = run(&[
        "mass", "add", "--name", "Shed", "--at", "0,0", "--size", "4,4", "--height", "8",
    ]);
    assert!(bad.is_err());

    let ends = [
        "--from",
        "hall:20,0,0",
        "--to",
        "tower:30,12,0",
        "--path",
        "hall-tower",
    ];
    let add = |kind: &str| run(&[&["mass", "mark", "add"][..], &ends[..], &["--kind", kind][..]].concat());
    let why = add("stairs").unwrap_err();
    assert!(why.to_string().contains("aren't one over the other"), "{why}");
    let mark = add("gap").unwrap();
    assert_eq!(
        mark,
        json!({"id": "hall-tower", "kind": "gap", "path": "hall-tower",
               "from": {"mass": "hall", "at": [20.0, 0.0, 0.0]},
               "to": {"mass": "tower", "at": [30.0, 12.0, 0.0]}})
    );
    let changed = run(&[
        "mass",
        "mark",
        "change",
        "--id",
        "hall-tower",
        "--kind",
        "door",
        "--note",
        "low",
    ])
    .unwrap();
    assert_eq!(
        (&changed["kind"], &changed["note"]),
        (&json!("door"), &json!("low"))
    );
    let moved = run(&[
        "mass",
        "change",
        "--id",
        "hall",
        "--size",
        "30,20",
        "--note",
        "the squat",
    ])
    .unwrap();
    assert_eq!(moved["size"], json!([30.0, 20.0]));

    let listed = run(&["mass", "list"]).unwrap();
    assert_eq!(listed["masses"].as_array().unwrap().len(), 2);
    assert_eq!(listed["marks"].as_array().unwrap().len(), 1);
    let args = ["delvedit", "graph", "show", f, "--dungeon", "cellar"];
    let shown = run_cli(Cli::try_parse_from(args).unwrap()).unwrap().text;
    assert!(shown.contains("masses: Hall (hall)"), "{shown}");

    run(&["mass", "mark", "remove", "--id", "hall-tower"]).unwrap();
    run(&["mass", "remove", "--id", "tower"]).unwrap();
    let listed = run(&["mass", "list"]).unwrap();
    assert_eq!(listed, json!({"masses": [moved], "marks": []}));
}

#[test]
fn a_picture_of_masses_is_of_a_flow_or_an_old_dungeon() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let out = dir.path().join("view.png");
    let why = delvedit(&[
        "mass",
        "picture",
        f,
        "--at",
        "0,0,0",
        "--out",
        out.to_str().unwrap(),
    ])
    .unwrap_err();
    assert!(why.to_string().contains("--flow"), "{why}");
}

#[test]
fn an_overview_needs_a_flow_or_old_dungeon_with_masses() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let out = dir.path().join("overview");
    let out = out.to_str().unwrap();
    let why = delvedit(&["mass", "overview", f, "--out", out]).unwrap_err();
    assert!(why.to_string().contains("--flow"), "{why}");
    new_dungeon(dir.path(), "Cellar", &DungeonChange::default()).unwrap();
    let packages = dir.path().join("none");
    let args = ["mass", "overview", f, "--dungeon", "cellar", "--out", out];
    let why = delvedit(&[&args[..], &["--packages", packages.to_str().unwrap()]].concat()).unwrap_err();
    assert!(why.to_string().contains("no masses"), "{why}");
}

#[test]
#[ignore = "needs a GPU"]
fn an_overview_draws_each_view_of_the_masses_labelled() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    new_dungeon(dir.path(), "Cellar", &DungeonChange::default()).unwrap();
    let on = ["--dungeon", "cellar"];
    let add = [
        "mass", "add", f, "--name", "Hall", "--at", "0,0,0", "--size", "60,30", "--height", "20",
    ];
    delvedit(&[&add[..], &on[..]].concat()).unwrap();
    let out = dir.path().join("overview");
    let packages = dir.path().join("none");
    let args = [
        "mass",
        "overview",
        f,
        "--out",
        out.to_str().unwrap(),
        "--size",
        "320x200",
    ];
    let drawn =
        delvedit(&[&args[..], &on[..], &["--packages", packages.to_str().unwrap()]].concat()).unwrap();
    let files = drawn.as_array().unwrap();
    assert_eq!(files.len(), 5, "{drawn}");
    for file in files {
        let image = image::open(file.as_str().unwrap()).unwrap().to_rgba8();
        let labelled = image.pixels().filter(|p| p.0[0] > 235 && p.0[1] > 235).count();
        assert!(labelled > 20, "{file} has its label: {labelled}");
    }
}

#[test]
fn a_viewer_page_is_written_for_a_flow_s_or_old_dungeon_s_masses() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let out = dir.path().join("cellar.html");
    let out_s = out.to_str().unwrap();
    let why = delvedit(&["mass", "viewer", f, "--out", out_s]).unwrap_err();
    assert!(why.to_string().contains("--flow"), "{why}");
    new_dungeon(dir.path(), "Cellar", &DungeonChange::default()).unwrap();
    let on = ["--dungeon", "cellar"];
    let why = delvedit(&[&["mass", "viewer", f, "--out", out_s][..], &on[..]].concat()).unwrap_err();
    assert!(why.to_string().contains("no masses"), "{why}");
    let add = [
        "mass",
        "add",
        f,
        "--name",
        "Wine store",
        "--at",
        "0,0,0",
        "--size",
        "60,30",
        "--height",
        "20",
    ];
    delvedit(&[&add[..], &on[..]].concat()).unwrap();
    let wrote = delvedit(&[&["mass", "viewer", f, "--out", out_s][..], &on[..]].concat()).unwrap();
    assert_eq!(wrote, json!(out_s));
    let page = std::fs::read_to_string(&out).unwrap();
    assert!(
        page.contains("<title>Cellar</title>"),
        "titled with the dungeon's name"
    );
    assert!(page.contains("Wine store"));
}

#[test]
fn a_draft_writes_and_places_a_plan_for_the_masses_and_redrafts_only_when_told() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let why = delvedit(&["mass", "draft", f]).unwrap_err();
    assert!(why.to_string().contains("only a dungeon"), "{why}");
    new_dungeon(dir.path(), "Cellar", &DungeonChange::default()).unwrap();
    let on = ["--dungeon", "cellar"];
    let run = |words: &[&str], rest: &[&str]| delvedit(&[words, &[f], rest, &on[..]].concat());
    let why = run(&["mass", "draft"], &[]).unwrap_err();
    assert!(why.to_string().contains("no masses"), "{why}");
    run(
        &["mass", "add"],
        &[
            "--name", "Hall", "--at", "0,0,0", "--size", "40,20", "--height", "16",
        ],
    )
    .unwrap();
    run(
        &["mass", "add"],
        &[
            "--name", "Store", "--at", "32,0,0", "--size", "20,20", "--height", "16",
        ],
    )
    .unwrap();
    run(
        &["mass", "mark", "add"],
        &["--from", "hall:19,0,0", "--to", "store:23,0,0", "--kind", "door"],
    )
    .unwrap();
    let drafted = run(&["mass", "draft"], &[]).unwrap();
    assert_eq!(drafted["unsettled"], json!([]));
    let one = &drafted["drafted"][0];
    assert_eq!(
        (one["structure"].clone(), one["at"].clone()),
        (json!("Cellar"), json!([32.0, 0.0, 11.0]))
    );
    let plan = one["plan"].as_str().unwrap();
    let shown = delvedit(&["structure-plan", "show", f, "--id", plan]).unwrap();
    let rooms = &shown["definition"]["floors"][0]["rooms"];
    assert_eq!(rooms.as_array().map(Vec::len), Some(2), "{shown}");
    let again = run(&["mass", "draft"], &[]).unwrap_err();
    assert!(again.to_string().contains("drafted already"), "{again}");
    run(&["mass", "change"], &["--id", "hall", "--at=-10,0,0"]).unwrap();
    let redrafted = run(&["mass", "draft"], &["--replace"]).unwrap();
    assert_eq!(
        redrafted["drafted"][0]["plan"],
        json!(plan),
        "the same plan, drafted again"
    );
    let placed = std::fs::read_dir(dir.path().join("dungeons/cellar/records/placed-structures")).unwrap();
    assert_eq!(placed.count(), 1, "placed once, where its anchor now is");
}

#[test]
fn drafted_rooms_out_of_step_with_their_masses_and_what_wasnt_settled_arent_ready() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    new_dungeon(dir.path(), "Cellar", &DungeonChange::default()).unwrap();
    let on = ["--dungeon", "cellar"];
    let run = |words: &[&str], rest: &[&str]| delvedit(&[words, &[f], rest, &on[..]].concat());
    let whys = || -> Vec<(String, String)> {
        let none = dir.path().join("none");
        let found = run(&["check", "ready"], &["--packages", none.to_str().unwrap()]).unwrap();
        found["notReady"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|n| ["mass", "room", "mark", "structure"].contains(&n["kind"].as_str().unwrap()))
            .map(|n| {
                (
                    n["id"].as_str().unwrap().to_string(),
                    n["why"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    };
    run(
        &["mass", "add"],
        &[
            "--name", "Hall", "--at", "0,0,0", "--size", "40,20", "--height", "16",
        ],
    )
    .unwrap();
    run(
        &["mass", "add"],
        &[
            "--name", "Loft", "--at", "0,20,0", "--size", "40,20", "--height", "12",
        ],
    )
    .unwrap();
    run(
        &["mass", "mark", "add"],
        &["--from", "hall:0,0,0", "--to", "loft:0,20,0", "--kind", "stairs"],
    )
    .unwrap();
    assert_eq!(whys(), [], "nothing's asked of a dungeon before it's drafted");
    let drafted = run(&["mass", "draft"], &[]).unwrap();
    let plan = drafted["drafted"][0]["plan"].as_str().unwrap().to_string();
    assert_eq!(whys(), [("hall-loft".to_string(), "stairs-way".to_string())]);
    let why = run(&["mass", "settled"], &["--id", "nothing"]).unwrap_err();
    assert!(why.to_string().contains("nothing unsettled"), "{why}");
    run(&["mass", "settled"], &["--id", "hall-loft"]).unwrap();
    assert_eq!(whys(), []);
    run(&["mass", "change"], &["--id", "hall", "--height", "18"]).unwrap();
    run(
        &["mass", "add"],
        &[
            "--name", "Shed", "--at", "100,0,0", "--size", "10,10", "--height", "8",
        ],
    )
    .unwrap();
    assert_eq!(
        whys(),
        [
            (format!("{plan}/Hall"), "out-of-step".to_string()),
            ("shed".to_string(), "undrafted".to_string()),
        ]
    );
    run(&["mass", "remove"], &["--id", "loft"]).unwrap();
    assert!(whys().contains(&(format!("{plan}/Loft"), "massless".to_string())));
}

#[test]
fn a_mass_is_cut_with_toward_and_at_and_the_cut_taken_away_with_nothing() {
    let dir = hills();
    new_dungeon(dir.path(), "Cellar", &DungeonChange::default()).unwrap();
    let f = dir.path().to_str().unwrap();
    let run = |args: &[&str]| delvedit(&[args, &[f, "--dungeon", "cellar"]].concat());
    let add = [
        "mass", "add", "--name", "Tower", "--at", "0,0,0", "--radius", "50", "--height", "20",
    ];
    run(&[&add[..], &["--cut", "180,24"]].concat()).unwrap();
    let tower = &run(&["mass", "list"]).unwrap()["masses"][0];
    assert_eq!(tower["cut"], json!({"toward": 180.0, "at": 24.0}));
    let back = run(&["mass", "change", "--id", "tower", "--cut", "0,-26"]).unwrap();
    assert_eq!(back["cut"], json!({"toward": 0.0, "at": -26.0}));
    assert!(
        run(&["mass", "change", "--id", "tower", "--cut", "0,80"]).is_err(),
        "it cuts nothing off"
    );
    assert!(run(&["mass", "change", "--id", "tower", "--cut", "north"]).is_err());
    let whole = run(&["mass", "change", "--id", "tower", "--cut", ""]).unwrap();
    assert!(whole.get("cut").is_none());
}

#[test]
fn a_flow_s_masses_have_a_type_and_a_surface_mass_is_lifted_by_a_height() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    delvedit(&["flow", "add", f, "--name", "Keep", "--at", "100,100"]).unwrap();
    let run = |args: &[&str]| delvedit(&[args, &[f, "--flow", "keep"]].concat());
    let yard = run(&[
        "mass", "add", "--name", "Yard", "--type", "surface", "--at", "100,100", "--size", "40,20",
    ])
    .unwrap();
    assert_eq!(
        (&yard["type"], yard.get("height"), yard.get("lifted")),
        (&json!("surface"), None, None)
    );
    assert_eq!(yard["flow"], "keep");
    let lifted = run(&["mass", "change", "--id", "yard", "--at", "100,90,100"]).unwrap();
    assert_eq!(
        (&lifted["at"][1], &lifted["lifted"]),
        (&json!(90.0), &json!(true))
    );
    let hall = run(&[
        "mass", "add", "--name", "Hall", "--at", "140,100", "--size", "20,20", "--height", "16",
    ])
    .unwrap();
    assert!(hall.get("type").is_none(), "a structure is the usual type");
    let why = run(&["mass", "add", "--name", "Den", "--type", "lair", "--at", "1,1"]).unwrap_err();
    assert!(why.to_string().contains("structure, cave, surface"), "{why}");
    let listed = run(&["mass", "list"]).unwrap();
    assert_eq!(listed["masses"].as_array().unwrap().len(), 2);
}

#[test]
fn a_flow_s_viewer_page_is_titled_for_it_and_shows_a_surface_mass_open_to_the_sky() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    delvedit(&["flow", "add", f, "--name", "Old Keep", "--at", "100,100"]).unwrap();
    let on = ["--flow", "old-keep"];
    let yard = [
        "mass", "add", f, "--name", "Yard", "--type", "surface", "--at", "100,100", "--size", "40,20",
    ];
    delvedit(&[&yard[..], &on[..]].concat()).unwrap();
    let out = dir.path().join("keep.html");
    delvedit(
        &[
            &["mass", "viewer", f, "--out", out.to_str().unwrap()][..],
            &on[..],
        ]
        .concat(),
    )
    .unwrap();
    let page = std::fs::read_to_string(&out).unwrap();
    assert!(page.contains("Old Keep"), "titled for the flow");
    assert!(page.contains("a surface mass on the ground"));
}

#[test]
#[ignore = "needs a GPU"]
fn a_flow_s_overview_draws_its_masses_on_the_land_s_ground() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    delvedit(&["flow", "add", f, "--name", "Keep", "--at", "100,100"]).unwrap();
    let on = ["--flow", "keep"];
    for add in [
        &[
            "mass", "add", f, "--name", "Hall", "--at", "100,100", "--size", "60,30", "--height", "20",
        ][..],
        &[
            "mass", "add", f, "--name", "Yard", "--type", "surface", "--at", "100,140", "--size", "40,40",
        ][..],
    ] {
        delvedit(&[add, &on[..]].concat()).unwrap();
    }
    let out = dir.path().join("overview");
    let packages = dir.path().join("none");
    let args = [
        "mass",
        "overview",
        f,
        "--out",
        out.to_str().unwrap(),
        "--size",
        "320x200",
    ];
    let drawn =
        delvedit(&[&args[..], &on[..], &["--packages", packages.to_str().unwrap()]].concat()).unwrap();
    assert_eq!(drawn.as_array().unwrap().len(), 5, "{drawn}");
}

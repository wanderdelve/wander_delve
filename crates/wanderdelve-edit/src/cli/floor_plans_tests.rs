//! Tests of the commands that show a dungeon's floor plans.

use serde_json::json;

use crate::cli_tests::{delvedit, hills};
use crate::dungeons::{DungeonChange, new_dungeon};

/// A dungeon, Cellar, with a hall and a store drafted into a plan, and its folder.
fn drafted() -> tempfile::TempDir {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    new_dungeon(dir.path(), "Cellar", &DungeonChange::default()).unwrap();
    let run =
        |words: &[&str], rest: &[&str]| delvedit(&[words, &[f], rest, &["--dungeon", "cellar"]].concat());
    for (name, at, size) in [("Hall", "0,0,0", "40,20"), ("Store", "32,0,0", "20,20")] {
        let add = ["--name", name, "--at", at, "--size", size, "--height", "16"];
        run(&["mass", "add"], &add).unwrap();
    }
    run(&["mass", "draft"], &[]).unwrap();
    dir
}

#[test]
fn a_viewer_page_is_written_for_a_dungeons_drafted_floor_plans() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let out = dir.path().join("plans.html");
    let out_s = out.to_str().unwrap();
    let why = delvedit(&["floor-plan", "viewer", f, "--out", out_s]).unwrap_err();
    assert!(why.to_string().contains("--flow"), "{why}");
    new_dungeon(dir.path(), "Empty", &DungeonChange::default()).unwrap();
    let why = delvedit(&["floor-plan", "viewer", f, "--out", out_s, "--dungeon", "empty"]).unwrap_err();
    assert!(why.to_string().contains("no structures"), "{why}");

    let dir = drafted();
    let f = dir.path().to_str().unwrap();
    let out = dir.path().join("plans.html");
    let out_s = out.to_str().unwrap();
    let wrote = delvedit(&["floor-plan", "viewer", f, "--out", out_s, "--dungeon", "cellar"]).unwrap();
    assert_eq!(wrote, json!({"out": out_s, "unread": []}));
    let page = std::fs::read_to_string(&out).unwrap();
    assert!(
        page.contains("<title>Cellar: floor plans</title>"),
        "titled with the dungeon's name"
    );
    for room in ["\"Hall\"", "\"Store\""] {
        assert!(page.contains(room), "{room} is labelled");
    }
}

#[test]
#[ignore = "needs a GPU"]
fn an_overview_draws_each_view_of_the_floor_plans_labelled() {
    let dir = drafted();
    let f = dir.path().to_str().unwrap();
    let out = dir.path().join("overview");
    let none = dir.path().join("none");
    let args = [
        "floor-plan",
        "overview",
        f,
        "--out",
        out.to_str().unwrap(),
        "--size",
        "320x200",
    ];
    let more = ["--dungeon", "cellar", "--packages", none.to_str().unwrap()];
    let drawn = delvedit(&[&args[..], &more[..]].concat()).unwrap();
    let files = drawn["drawn"].as_array().unwrap();
    assert_eq!(files.len(), 5, "{drawn}");
    for file in files {
        let image = image::open(file.as_str().unwrap()).unwrap().to_rgba8();
        let labelled = image.pixels().filter(|p| p.0[0] > 235 && p.0[1] > 235).count();
        assert!(labelled > 20, "{file} has its labels: {labelled}");
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_picture_is_drawn_from_behind_a_person_in_the_empty_structures() {
    let dir = drafted();
    let f = dir.path().to_str().unwrap();
    let out = dir.path().join("inside.png");
    let none = dir.path().join("none");
    let args = [
        "floor-plan",
        "picture",
        f,
        "--at",
        "0,0,0",
        "--yaw",
        "90",
        "--out",
        out.to_str().unwrap(),
    ];
    let more = [
        "--size",
        "320x200",
        "--dungeon",
        "cellar",
        "--packages",
        none.to_str().unwrap(),
    ];
    let drawn = delvedit(&[&args[..], &more[..]].concat()).unwrap();
    assert_eq!(drawn["floors"], json!(1), "{drawn}");
    let image = image::open(&out).unwrap().to_rgba8();
    let lit = image
        .pixels()
        .filter(|p| p.0[0] > 40 || p.0[1] > 40 || p.0[2] > 40)
        .count();
    assert!(lit > 320 * 200 / 4, "the walls and floor fill much of it: {lit}");
}

#[test]
fn a_flow_s_structure_masses_draft_a_plan_on_its_land_with_a_door_out_to_its_yard() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    delvedit(&["flow", "add", f, "--name", "Old Keep", "--at", "100,100"]).unwrap();
    delvedit(&["flow", "add", f, "--name", "Barrow", "--at", "300,100"]).unwrap();
    let run =
        |words: &[&str], rest: &[&str]| delvedit(&[words, &[f], rest, &["--flow", "old-keep"]].concat());
    let hall = [
        "--name", "Hall", "--at", "100,100", "--size", "40,20", "--height", "16",
    ];
    let hall = run(&["mass", "add"], &hall).unwrap();
    let y = hall["at"][1].as_f64().unwrap();
    let yard = [
        "--name", "Yard", "--type", "surface", "--at", "100,125", "--size", "40,30",
    ];
    run(&["mass", "add"], &yard).unwrap();
    let (inside, outside) = (format!("hall:100,{y},109"), format!("yard:100,{y},111"));
    run(
        &["mass", "mark", "add"],
        &["--from", &inside, "--to", &outside, "--kind", "door"],
    )
    .unwrap();

    let drafted = run(&["mass", "draft"], &[]).unwrap();
    assert_eq!(drafted["unsettled"], json!([]), "{drafted}");
    let placed = &drafted["drafted"][0];
    assert_eq!(placed["structure"], "Old Keep", "named for the flow");
    let plan = placed["plan"].as_str().unwrap();
    let e = crate::Editing::open(dir.path(), Some("main")).unwrap();
    let on_land = e.structures().into_iter().any(|p| p.id == placed["placed"]);
    assert!(on_land, "placed on the Land");
    let fields = e.own_plan(plan).unwrap();
    assert_eq!(
        fields["draft"],
        json!({"land": "main", "flow": "old-keep", "structure": "Old Keep", "unsettled": []})
    );
    let walls = fields["floors"][0]["walls"].as_array().unwrap();
    let doorways = walls
        .iter()
        .flat_map(|w| w["openings"].as_array().cloned().unwrap_or_default())
        .filter(|o| o["kind"] == "doorway")
        .count();
    assert_eq!(doorways, 1, "the door out to the yard opens the outer wall");

    let again = run(&["mass", "draft"], &[]).unwrap_err();
    assert!(again.to_string().contains("drafted already"), "{again}");
    // Drafted again, the plan changes where it stands, and no frozen copy keeps the old one up.
    run(&["mass", "change"], &["--id", "hall", "--size", "44,20"]).unwrap();
    let redrafted = run(&["mass", "draft"], &["--replace"]).unwrap();
    assert_eq!(redrafted["drafted"][0]["plan"], plan);
    let e = crate::Editing::open(dir.path(), Some("main")).unwrap();
    let standing: Vec<String> = e.structures().into_iter().map(|p| p.structure).collect();
    assert_eq!(standing, [plan.to_string()]);
    let revisions = e
        .package
        .records
        .of("structures")
        .filter(|(_, p)| p.contains_key("revisionOf"));
    assert_eq!(revisions.count(), 0);
    let other = delvedit(&["mass", "draft", f, "--flow", "barrow"]).unwrap_err();
    assert!(
        other.to_string().contains("no masses"),
        "each flow drafts its own"
    );

    let out = dir.path().join("keep.html");
    run(&["floor-plan", "viewer"], &["--out", out.to_str().unwrap()]).unwrap();
    let page = std::fs::read_to_string(&out).unwrap();
    assert!(page.contains("Old Keep: floor plans"));
    let why = delvedit(&[
        "floor-plan",
        "viewer",
        f,
        "--flow",
        "barrow",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert!(
        why.unwrap_err().to_string().contains("no structures"),
        "the keep is the other flow's"
    );
}

#[test]
fn a_flow_s_drafted_rooms_out_of_step_with_their_masses_arent_ready_and_its_caves_arent_drafted() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    delvedit(&["flow", "add", f, "--name", "Keep", "--at", "100,100"]).unwrap();
    let run = |words: &[&str], rest: &[&str]| delvedit(&[words, &[f], rest, &["--flow", "keep"]].concat());
    let hall = [
        "--name", "Hall", "--at", "100,100", "--size", "40,20", "--height", "16",
    ];
    run(&["mass", "add"], &hall).unwrap();
    let den = [
        "--name",
        "Den",
        "--type",
        "cave",
        "--at",
        "100,-40,100",
        "--size",
        "30,30",
        "--height",
        "12",
    ];
    run(&["mass", "add"], &den).unwrap();
    run(&["mass", "draft"], &[]).unwrap();
    let whys = || {
        let mut e = crate::Editing::open(dir.path(), Some("main")).unwrap();
        e.pick_flow(Some("keep")).unwrap();
        let found = e.floor_plans_not_ready();
        found.into_iter().map(|f| (f.id, f.why)).collect::<Vec<_>>()
    };
    assert_eq!(
        whys(),
        [],
        "the cave mass isn't a structure's, so nothing's undrafted"
    );
    run(&["mass", "change"], &["--id", "hall", "--size", "44,20"]).unwrap();
    let found = whys();
    assert!(found.iter().any(|(_, why)| why == "out-of-step"), "{found:?}");
}

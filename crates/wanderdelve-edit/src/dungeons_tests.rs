use serde_json::json;
use wanderdelve_source::{Package, Placement};

use crate::Editing;
use crate::cli_tests::{delvedit, hills};
use crate::dungeons::{DungeonChange, dungeons, new_dungeon};

#[test]
fn a_dungeon_is_made_changed_listed_and_taken_away() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let made = delvedit(&["dungeon", "add", f, "--name", "The Old Cellar"]).unwrap();
    let id = "the-old-cellar";
    assert_eq!(
        made,
        json!({"id": id, "name": "The Old Cellar", "levels": [1, 1], "players": 1,
            "sky": {"kind": "normal", "time": "afternoon", "scenery": "plain"}, "resettable": true, "respawn": 7200.0, "wallWidth": 2.0})
    );
    let again = delvedit(&["dungeon", "add", f, "--name", "The old cellar"]);
    assert!(again.is_err(), "there's one already");
    assert!(
        delvedit(&["dungeon", "add", f, "--name", "Main"]).is_err(),
        "a Land's called that"
    );
    assert!(
        delvedit(&["dungeon", "add", f, "--name", "12"]).is_err(),
        "no id in it"
    );

    let change = |more: &[&str]| delvedit(&[&["dungeon", "change", f, "--id", id], more].concat());
    let changed = change(&[
        "--name",
        "Cellar",
        "--levels",
        "10,12",
        "--players",
        "5",
        "--sight",
        "300",
    ]);
    let want = json!({"id": id, "name": "Cellar", "levels": [10, 12], "players": 5, "sight": 300.0,
        "sky": {"kind": "normal", "time": "afternoon", "scenery": "plain"}, "resettable": true, "respawn": 7200.0, "wallWidth": 2.0});
    assert_eq!(changed.unwrap(), want);
    for bad in [
        ["--levels", "0,2"],
        ["--levels", "5,2"],
        ["--players", "0"],
        ["--sight", "nan"],
        ["--name", " "],
        ["--sky", "astral"],
        ["--time", "teatime"],
        ["--scenery", "volcano"],
        ["--resettable", "maybe"],
        ["--wall-width", "0"],
    ] {
        assert!(change(&bad).is_err(), "{bad:?}");
    }
    assert_eq!(delvedit(&["dungeon", "list", f]).unwrap(), json!([want]));
    assert!(change(&["--sight", "0"]).unwrap().get("sight").is_none());
    let sky = change(&["--time", "dusk", "--scenery", "pine-mountains"]).unwrap();
    assert_eq!(
        sky["sky"],
        json!({"kind": "normal", "time": "dusk", "scenery": "pine-mountains"})
    );
    let dark = change(&["--sky", "black"]).unwrap();
    assert_eq!(dark["sky"]["time"], "dusk", "the rest kept");
    let read = || Package::read(dir.path()).unwrap().dungeons[id].settings.clone();
    assert_eq!(read()["sky"]["kind"], "black");
    change(&["--sky", "normal", "--time", "afternoon", "--scenery", "plain"]).unwrap();
    assert!(
        read().get("sky").is_none(),
        "as it is unless it says, it's left unsaid"
    );

    assert_eq!(change(&["--resettable", "false"]).unwrap()["resettable"], false);
    assert_eq!(read()["resettable"], false);
    change(&["--resettable", "true"]).unwrap();
    assert!(read().get("resettable").is_none(), "left unsaid too");
    assert_eq!(change(&["--wall-width", "6"]).unwrap()["wallWidth"], 6.0);
    assert_eq!(read()["wallWidth"], 6.0);
    change(&["--wall-width", "2"]).unwrap();
    assert!(read().get("wallWidth").is_none(), "left unsaid too");

    delvedit(&["dungeon", "remove", f, "--id", id]).unwrap();
    assert_eq!(delvedit(&["dungeon", "list", f]).unwrap(), json!([]));
    assert!(delvedit(&["dungeon", "remove", f, "--id", id]).is_err());
}

#[test]
fn things_are_placed_in_a_dungeon_at_heights_of_their_own_and_undone() {
    let dir = hills();
    new_dungeon(dir.path(), "Cellar", &DungeonChange::default()).unwrap();
    let before = Package::read(dir.path()).unwrap();
    assert!(Editing::open_dungeon(dir.path(), "attic").is_err());
    let mut e = Editing::open_dungeon(dir.path(), "cellar").unwrap();
    assert_eq!(e.dungeon(), Some("cellar"));

    let on_ground = e.place_object(Placement::new("stock-objects:barrel", 5.0, 5.0));
    assert!(on_ground.unwrap_err().contains("no ground"));
    let mut barrel = Placement::new("stock-objects:barrel", 5.0, 5.0);
    barrel.at = vec![5.0, 12.0, 5.0];
    e.place_object(barrel).unwrap();
    e.end_stroke();
    e.undo();
    assert_eq!(e.terrain().read_placed(|p| p.all().count()), 0);
    e.redo();
    e.save().unwrap();
    assert!(!e.changed());

    let after = Package::read(dir.path()).unwrap();
    assert_eq!(after.lands, before.lands, "its Land is as it was");
    let cellar = &after.dungeons["cellar"];
    assert_eq!(cellar.settings, before.dungeons["cellar"].settings);
    let placed: Vec<_> = cellar.placements.all().map(|p| p.at.clone()).collect();
    assert_eq!(placed, [[5.0, 12.0, 5.0]]);
    assert_eq!(dungeons(dir.path()).unwrap().len(), 1);
}

#[test]
fn what_a_dungeon_hasnt_got_is_refused_in_it() {
    let dir = hills();
    new_dungeon(dir.path(), "Cellar", &DungeonChange::default()).unwrap();
    let f = dir.path().to_str().unwrap();
    let why = |args: &[&str]| delvedit(args).unwrap_err().to_string();
    let yard = [
        "graveyard",
        "add",
        f,
        "--dungeon",
        "cellar",
        "--name",
        "Yard",
        "--at",
        "1,2",
    ];
    assert!(why(&yard).contains("no ground"));
    let mut e = Editing::open_dungeon(dir.path(), "cellar").unwrap();
    for kind in ["zones", "roads", "quests", "spawn-areas"] {
        let said = e.put_row(kind, "a", Some(Default::default())).unwrap_err();
        assert!(said.starts_with("a dungeon has no "), "{said}");
    }
    let both = ["graveyard", "list", f, "--land", "main", "--dungeon", "cellar"];
    assert!(delvedit(&both).is_err(), "one or the other");
}

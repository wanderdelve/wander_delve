use serde_json::{Value, json};
use wanderdelve_source::{Dungeon, Package};

use crate::cli_tests::{delvedit, hills};

/// The hills with a dungeon of one link and an object in it.
fn with_cellar() -> tempfile::TempDir {
    let dir = hills();
    let mut package = Package::read(dir.path()).unwrap();
    let mut cellar = Dungeon::new("cellar").unwrap();
    let settings = json!({"name": "Cellar", "levels": [1, 2], "players": 1,
        "ways": [{"id": "stone", "kind": "link"}]});
    cellar.settings = settings.as_object().unwrap().clone();
    let barrel = wanderdelve_source::Placement::new("stock-objects:barrel", 10.0, 20.0);
    cellar.placements.add(barrel).unwrap();
    package.dungeons.insert("cellar".into(), cellar);
    package.write(dir.path()).unwrap();
    dir
}

#[test]
fn a_portal_is_placed_changed_listed_and_removed() {
    let dir = with_cellar();
    let f = dir.path().to_str().unwrap();
    let before = Package::read(dir.path()).unwrap().dungeons["cellar"].clone();
    let set = |more: &[&str]| {
        let mut args = vec!["portal", "set", f, "--dungeon", "cellar", "--id", "door"];
        args.extend(more);
        delvedit(&args)
    };
    assert!(set(&["--inside", "1,2,3"]).is_err(), "a new one needs both ends");
    let ends = ["--inside", "1,2,-3", "--inside-yaw", "3", "--world", "4,5,6"];
    let why = set(&ends).unwrap_err().to_string();
    assert!(why.contains("which Land"), "{why}");
    let placed = set(&[&ends[..], &["--land", "main"]].concat()).unwrap();
    assert_eq!(
        placed,
        json!({"dungeon": "cellar", "id": "door", "kind": "portal",
            "inside": {"at": [1.0, 2.0, -3.0], "yaw": 3.0}, "world": {"land": "main", "at": [4.0, 5.0, 6.0]}})
    );
    let changed = set(&["--world-size", "6,9"]).unwrap();
    assert_eq!(
        changed["world"],
        json!({"at": [4.0, 5.0, 6.0], "width": 6.0, "height": 9.0, "land": "main"})
    );
    assert_eq!(changed["inside"], placed["inside"], "left as it was");
    assert_eq!(delvedit(&["portal", "list", f]).unwrap(), json!([changed]));

    delvedit(&["portal", "remove", f, "--dungeon", "cellar", "--id", "door"]).unwrap();
    assert_eq!(
        delvedit(&["portal", "list", f, "--dungeon", "cellar"]).unwrap(),
        json!([])
    );
    let after = Package::read(dir.path()).unwrap().dungeons["cellar"].clone();
    assert_eq!(after, before, "the rest of it is as it was");
}

#[test]
fn a_portal_that_cant_be_is_refused() {
    let dir = with_cellar();
    let f = dir.path().to_str().unwrap();
    let set = |dungeon: &str, id: &str, more: &[&str]| {
        let mut args = vec!["portal", "set", f, "--dungeon", dungeon, "--id", id];
        args.extend(["--inside", "1,2,3", "--world", "4,5,6"]);
        if !more.contains(&"--land") {
            args.extend(["--land", "main"]);
        }
        args.extend(more);
        delvedit(&args)
    };
    assert!(set("attic", "door", &[]).is_err(), "no such dungeon");
    assert!(set("cellar", "a door", &[]).is_err(), "no id");
    assert!(set("cellar", "stone", &[]).is_err(), "a link");
    assert!(set("cellar", "door", &["--land", "nowhere"]).is_err());
    assert!(set("cellar", "door", &["--world-size", "0,9"]).is_err());
    let remove = |id: &str| delvedit(&["portal", "remove", f, "--dungeon", "cellar", "--id", id]);
    assert!(remove("door").is_err() && remove("stone").is_err());
    assert_eq!(
        delvedit(&["portal", "list", f]).unwrap(),
        Value::Array(Vec::new())
    );
}

#[test]
fn a_portals_pattern_and_color_are_set_and_taken_away() {
    let dir = with_cellar();
    let f = dir.path().to_str().unwrap();
    let set = |more: &[&str]| {
        let mut args = vec!["portal", "set", f, "--dungeon", "cellar", "--id", "door"];
        args.extend(more);
        delvedit(&args)
    };
    set(&["--inside", "1,2,3", "--world", "4,5,6", "--land", "main"]).unwrap();
    let way = set(&["--pattern", "ink-veins", "--color", "#ff8000"]).unwrap();
    assert_eq!(
        (&way["pattern"], &way["color"]),
        (&json!("ink-veins"), &json!("#ff8000"))
    );
    let way = set(&["--color", ""]).unwrap();
    assert_eq!((&way["pattern"], way.get("color")), (&json!("ink-veins"), None));
    let why = set(&["--pattern", "plaid"]).unwrap_err().to_string();
    assert!(why.contains("pool-rings"), "it lists them: {why}");
    assert!(set(&["--color", "red"]).is_err());
}

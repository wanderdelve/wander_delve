//! Tests of the commands on packages as a whole.

use crate::cli_tests::{delvedit, heights_at};
use crate::packages::{SQUARE_FT, change_manifest, new_package};
use serde_json::json;

#[test]
fn new_starts_an_empty_package_in_a_folder_named_for_its_slug() {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path().to_str().unwrap();
    let folder = dir.path().join("old-keep");
    assert_eq!(
        delvedit(&["new", at, " Old Keep "]).unwrap(),
        json!({"slug": "old-keep", "name": "Old Keep", "folder": folder})
    );
    let folder = folder.to_str().unwrap();
    assert_eq!(
        delvedit(&["get", folder]).unwrap(),
        json!({"records": [], "lands": {}})
    );
    let manifest = delvedit(&["get", folder, "package"]).unwrap();
    assert_eq!(manifest["name"], "Old Keep");
    assert_eq!(manifest["version"], "0.1");

    let again = delvedit(&["new", at, "Old Keep"]).unwrap_err();
    assert!(again.to_string().contains("there already"), "{again}");
}

#[test]
fn new_takes_a_slug_and_needs_one_where_the_name_makes_none() {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path().to_str().unwrap();
    let none = delvedit(&["new", at, "1234"]).unwrap_err();
    assert!(none.to_string().contains("--slug"), "{none}");
    let bad = delvedit(&["new", at, "1234", "--slug", "Not One"]).unwrap_err();
    assert!(bad.to_string().contains("can't be an id"), "{bad}");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);

    let made = delvedit(&["new", at, "1234", "--slug", "numbers"]).unwrap();
    assert_eq!(made["slug"], "numbers");
    assert!(dir.path().join("numbers/package.json").is_file());
}

#[test]
fn land_instanced_makes_an_instanced_land_from_a_setup_and_prints_it() {
    let dir = tempfile::tempdir().unwrap();
    delvedit(&["new", dir.path().to_str().unwrap(), "Keep"]).unwrap();
    let at = dir.path().join("keep");
    let at = at.to_str().unwrap();
    let made = delvedit(&[
        "land",
        "instanced",
        at,
        "Fen",
        "--size",
        "800x400",
        "--levels",
        "3,6",
    ])
    .unwrap();
    assert_eq!((&made["land"], &made["squares"]), (&json!("fen"), &json!([1, 1])));
    assert_eq!(made["boundary"].as_array().unwrap().len(), 16);
    assert_eq!(made["portal"]["name"], "fen");
    let yaw = made["portal"]["yaw"].as_f64().unwrap();
    assert!(
        (yaw - std::f64::consts::PI).abs() < 1e-6,
        "facing north, in: {yaw}"
    );
    let land = delvedit(&["get", at, "land", "--land", "fen"]).unwrap();
    assert_eq!(land["instanced"]["levels"], json!([3, 6]));
    assert_eq!(land["instanced"]["sizes"], json!([1]));
    assert!(land["instanced"].get("sky").is_none(), "as usual, unsaid");
    let args = ["--sky", "black", "--time", "midnight", "--scenery", "mountains"];
    delvedit(&[&["land", "instanced", at, "Pit"][..], &args].concat()).unwrap();
    let pit = delvedit(&["get", at, "land", "--land", "pit"]).unwrap();
    assert_eq!(
        pit["instanced"]["sky"],
        json!({"kind": "black", "time": "midnight", "scenery": "mountains"})
    );
    let bad = delvedit(&["land", "instanced", at, "Bad", "--time", "teatime"]).unwrap_err();
    assert!(bad.to_string().contains("one of"), "{bad}");
    let bad = delvedit(&["land", "instanced", at, "Bog", "--size", "800"]).unwrap_err();
    assert!(bad.to_string().contains("WIDTHxDEPTH"), "{bad}");
    let bad = delvedit(&["render", at, "views.json", "--out", "x", "--time", "teatime"]).unwrap_err();
    assert!(
        bad.to_string().contains("one of"),
        "render's times are a dungeon's: {bad}"
    );
    let both = delvedit(&[
        "render",
        at,
        "views.json",
        "--out",
        "x",
        "--time",
        "dusk",
        "--night",
    ])
    .unwrap_err();
    assert!(both.to_string().contains("cannot be used with"), "{both}");
}

#[test]
fn land_dungeon_changes_an_instanced_lands_settings_such_as_how_long_its_mobs_stay_dead() {
    let dir = tempfile::tempdir().unwrap();
    delvedit(&["new", dir.path().to_str().unwrap(), "Keep"]).unwrap();
    let at = dir.path().join("keep");
    let at = at.to_str().unwrap();
    delvedit(&["land", "instanced", at, "Fen"]).unwrap();
    delvedit(&["land", "add", at, "Moor", "--squares", "1x1"]).unwrap();
    let change = |args: &[&str]| delvedit(&[&["land", "dungeon", at][..], args].concat());
    let row = change(&["--land", "fen", "--respawn", "3600", "--sizes", "5,1,3"]).unwrap();
    assert_eq!(
        (&row["name"], &row["respawn"], &row["sizes"]),
        (&json!("Fen"), &json!(3600.0), &json!([1, 3, 5]))
    );
    let land = delvedit(&["get", at, "land", "--land", "fen"]).unwrap();
    assert_eq!(land["instanced"]["respawn"], 3600.0);
    assert!(
        change(&["--land", "fen", "--sizes", "0"]).is_err(),
        "a size is 1 or more"
    );
    let usual = change(&["--land", "fen", "--respawn", "7200"]).unwrap();
    assert_eq!(usual["respawn"], 7200.0);
    let land = delvedit(&["get", at, "land", "--land", "fen"]).unwrap();
    assert!(land["instanced"].get("respawn").is_none(), "as usual, unsaid");
    assert!(land["instanced"]["boundary"].is_array(), "the rest kept");
    let why = change(&["--land", "fen", "--respawn", "0"]).unwrap_err();
    assert!(why.to_string().contains("over 0 seconds"), "{why}");
    let why = change(&["--land", "moor", "--respawn", "60"]).unwrap_err();
    assert!(why.to_string().contains("isn't an instanced Land"), "{why}");
}

#[test]
fn land_add_gives_the_package_flat_ground_of_the_size_asked() {
    let dir = tempfile::tempdir().unwrap();
    delvedit(&["new", dir.path().to_str().unwrap(), "Keep"]).unwrap();
    let keep = dir.path().join("keep");
    let at = keep.to_str().unwrap();
    let made = delvedit(&["land", "add", at, "North Isle", "--squares", "2x1"]).unwrap();
    let feet = [2.0 * SQUARE_FT, SQUARE_FT];
    assert_eq!(
        made,
        json!({"land": "north-isle", "name": "North Isle", "feet": feet})
    );
    assert_eq!(delvedit(&["get", at, "land"]).unwrap()["name"], "North Isle");
    assert_eq!(heights_at(&keep, &["0,0"]), [json!(10.0)]);

    let again = delvedit(&["land", "add", at, "North Isle", "--squares", "1x1"]).unwrap_err();
    assert!(again.to_string().contains("already a Land"), "{again}");
    for size in ["9x1", "0x1", "2", "axb"] {
        assert!(
            delvedit(&["land", "add", at, "South", "--squares", size]).is_err(),
            "{size}"
        );
    }
    assert_eq!(
        delvedit(&["get", at]).unwrap()["lands"],
        json!({"north-isle": []})
    );
}

#[test]
fn depend_add_takes_the_newest_installed_or_the_version_or_release_asked_for() {
    let dir = tempfile::tempdir().unwrap();
    let packages = dir.path().join("packages");
    std::fs::create_dir(&packages).unwrap();
    for version in ["0.9", "0.10"] {
        let source = tempfile::tempdir().unwrap();
        let at = new_package(source.path(), "props", "Props").unwrap();
        change_manifest(&at, |m| m.version = version.parse().unwrap()).unwrap();
        wanderdelve_source::release::build(&at)
            .unwrap()
            .write_to(&packages)
            .unwrap();
    }
    new_package(&packages, "inns", "Inns").unwrap();
    let keep = new_package(dir.path(), "keep", "Keep").unwrap();
    let (at, packages) = (keep.to_str().unwrap(), packages.to_str().unwrap());
    let add = |rest: &[&str]| {
        let mut args = vec!["depend", "add", at, "--packages", packages];
        args.extend(rest);
        delvedit(&args)
    };

    assert_eq!(
        add(&["props"]).unwrap(),
        json!({"dependencies": [{"slug": "props", "version": "0.10"}]})
    );
    let refused = add(&["props", "--version", "0.9", "--exact"]).unwrap_err();
    assert!(
        refused.to_string().contains("only a World does that"),
        "{refused}"
    );
    let mut world = wanderdelve_source::package::Package::read(&keep).unwrap();
    let settings = json!({"name": "Keep"}).as_object().unwrap().clone();
    world.records.insert("world", "settings", settings).unwrap();
    world.write(&keep).unwrap();
    let pinned = add(&["props", "--version", "0.9", "--exact"]).unwrap();
    assert_eq!(pinned["dependencies"].as_array().unwrap().len(), 1);
    assert_eq!(pinned["dependencies"][0]["version"], "0.9");
    assert_eq!(pinned["dependencies"][0]["hash"].as_str().unwrap().len(), 64);
    assert_eq!(
        delvedit(&["get", at, "package"]).unwrap()["dependencies"],
        pinned["dependencies"]
    );

    for (args, why) in [
        (&["barns"][..], "barns isn't installed in"),
        (&["props", "--version", "0.11"], "props 0.11 isn't installed in"),
        (&["inns", "--exact"], "inns isn't installed as a release"),
        (&["props", "--version", "new"], "two numbers"),
    ] {
        let refused = add(args).unwrap_err();
        assert!(refused.to_string().contains(why), "{refused}");
    }
    assert_eq!(
        delvedit(&["get", at, "package"]).unwrap()["dependencies"],
        pinned["dependencies"]
    );

    add(&["inns"]).unwrap();
    assert_eq!(
        delvedit(&["depend", "remove", at, "props"]).unwrap(),
        json!({"dependencies": [{"slug": "inns", "version": "0.1"}]})
    );
    let gone = delvedit(&["depend", "remove", at, "props"]).unwrap_err();
    assert!(gone.to_string().contains("doesn't build on props"), "{gone}");
}

#[test]
fn world_make_turns_a_package_into_a_world_whose_settings_change() {
    let dir = tempfile::tempdir().unwrap();
    let keep = new_package(dir.path(), "keep", "The Keep").unwrap();
    let at = keep.to_str().unwrap();
    let none = delvedit(&["world", "show", at]).unwrap_err();
    assert!(none.to_string().contains("isn't a World"), "{none}");
    let change = |fields: &str| delvedit(&["world", "change", at, "--fields", fields]);
    assert!(change(r#"{"levelCap": 10}"#).is_err(), "it isn't one yet");

    assert_eq!(delvedit(&["world", "make", at]).unwrap()["name"], "The Keep");
    let again = delvedit(&["world", "make", at]).unwrap_err();
    assert!(again.to_string().contains("already"), "{again}");

    change(r#"{"levelCap": 10, "dailyReset": 4, "notes": "A hub.", "classes": ["props:guard"]}"#).unwrap();
    let before = change(r#"{"notes": null}"#).unwrap();
    assert_eq!(before["levelCap"], 10);
    assert_eq!(before["classes"], json!(["props:guard"]));
    assert!(before.get("notes").is_none());
    for (fields, why) in [
        (r#"{"name": " "}"#, "needs a name"),
        (r#"{"name": null}"#, "needs a name"),
        (r#"{"levelCap": 61}"#, "from 1 to 60"),
        (r#"{"dailyReset": 24}"#, "from 0 to 23"),
        (r#"{"notes": 3}"#, "notes are text"),
        (r#"{"classes": "props:guard"}"#, "list of ids"),
        (r#"{"classes": ["guard"]}"#, "isn't another package's class"),
        (r#"{"origins": []}"#, "origin offer"),
        (r#"{"professions": {}}"#, "`profession`"),
        (r#"{"continents": []}"#, "isn't set here"),
        (r#"{"levelCap": 20, "dailyReset": 99}"#, "from 0 to 23"),
    ] {
        let refused = change(fields).unwrap_err();
        assert!(refused.to_string().contains(why), "{fields}: {refused}");
    }
    assert_eq!(delvedit(&["world", "show", at]).unwrap(), before);
}

#[cfg(unix)]
#[test]
fn a_worlds_classes_have_to_be_there_among_the_installed_packages() {
    let dir = tempfile::tempdir().unwrap();
    let packages = crate::cli_tests::test_packages(dir.path());
    let packages = packages.to_str().unwrap();
    let keep = new_package(dir.path(), "keep", "Keep").unwrap();
    let at = keep.to_str().unwrap();
    delvedit(&["depend", "add", at, "stock-gameplay", "--packages", packages]).unwrap();
    delvedit(&["world", "make", at]).unwrap();
    let change =
        |fields: &str| delvedit(&["world", "change", at, "--packages", packages, "--fields", fields]);
    let made = change(r#"{"classes": ["stock-gameplay:warrior"]}"#).unwrap();
    assert_eq!(made["classes"], json!(["stock-gameplay:warrior"]));
    let none = change(r#"{"classes": ["stock-gameplay:nobody"]}"#).unwrap_err();
    assert!(
        none.to_string().contains("no class stock-gameplay:nobody"),
        "{none}"
    );
}

#[test]
fn world_join_adds_lists_and_removes_the_worlds_joins() {
    let dir = tempfile::tempdir().unwrap();
    let keep = new_package(dir.path(), "keep", "The Keep").unwrap();
    let at = keep.to_str().unwrap();
    let join = |args: &[&str]| {
        let mut all = vec!["world", "join"];
        all.extend(args);
        delvedit(&all)
    };
    assert!(
        join(&["list", at])
            .unwrap_err()
            .to_string()
            .contains("isn't a World")
    );
    delvedit(&["world", "make", at]).unwrap();
    assert_eq!(join(&["list", at]).unwrap(), json!([]));
    assert_eq!(
        join(&["add", at, "cavern-door", "castle:gate"]).unwrap(),
        json!([["cavern-door", "castle:gate"]])
    );
    for (a, b, why) in [
        ("castle:gate", "cavern-door", "already"),
        ("door", "door", "itself"),
        (" ", "door", "two names"),
    ] {
        let refused = join(&["add", at, a, b]).unwrap_err().to_string();
        assert!(refused.contains(why), "{a} {b}: {refused}");
    }
    join(&["add", at, "square", "castle:hall"]).unwrap();
    assert_eq!(join(&["list", at]).unwrap().as_array().unwrap().len(), 2);
    assert_eq!(
        join(&["remove", at, "castle:gate", "cavern-door"]).unwrap(),
        json!([["square", "castle:hall"]]),
        "either way round"
    );
    assert!(
        join(&["remove", at, "a", "b"])
            .unwrap_err()
            .to_string()
            .contains("isn't joined")
    );
    join(&["remove", at, "square", "castle:hall"]).unwrap();
    let settings = delvedit(&["world", "show", at]).unwrap();
    assert!(settings.get("joins").is_none(), "no empty list kept: {settings}");
}

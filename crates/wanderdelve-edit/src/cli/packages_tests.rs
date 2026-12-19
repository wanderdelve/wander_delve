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
    assert_eq!(manifest["version"], "0.1.0");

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
    for version in ["0.9.0", "0.10.0"] {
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
        json!({"dependencies": [{"slug": "props", "version": "0.10.0"}]})
    );
    let pinned = add(&["props", "--version", "0.9.0", "--exact"]).unwrap();
    assert_eq!(pinned["dependencies"].as_array().unwrap().len(), 1);
    assert_eq!(pinned["dependencies"][0]["version"], "0.9.0");
    assert_eq!(pinned["dependencies"][0]["hash"].as_str().unwrap().len(), 64);
    assert_eq!(
        delvedit(&["get", at, "package"]).unwrap()["dependencies"],
        pinned["dependencies"]
    );

    for (args, why) in [
        (&["barns"][..], "barns isn't installed in"),
        (
            &["props", "--version", "0.11.0"],
            "props 0.11.0 isn't installed in",
        ),
        (&["inns", "--exact"], "inns isn't installed as a release"),
        (&["props", "--version", "new"], "three numbers"),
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
        json!({"dependencies": [{"slug": "inns", "version": "0.1.0"}]})
    );
    let gone = delvedit(&["depend", "remove", at, "props"]).unwrap_err();
    assert!(gone.to_string().contains("doesn't build on props"), "{gone}");
}

//! Tests of the commands on packages as a whole.

use crate::cli_tests::{delvedit, heights_at};
use crate::packages::SQUARE_FT;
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

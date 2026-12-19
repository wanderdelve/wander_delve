//! Tests of the commands on packages as a whole.

use crate::cli_tests::delvedit;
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

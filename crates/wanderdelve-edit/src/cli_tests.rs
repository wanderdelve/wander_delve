use clap::Parser;
use serde_json::{Value, json};
use wanderdelve_source::land::Land;
use wanderdelve_source::{Manifest, Package};

use crate::cli::{Cli, run};

/// A package's source in a temp dir: an item, and Lands `lands`, each with a zone and settings.
fn package(lands: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let record = |v: Value| v.as_object().unwrap().clone();
    package
        .records
        .insert(
            "items",
            "pebble",
            record(json!({"id": "pebble", "name": "Pebble"})),
        )
        .unwrap();
    for key in lands {
        let mut land = Land::new(key).unwrap();
        land.settings.insert("name".into(), json!(format!("The {key}")));
        land.records
            .insert("zones", "vale", record(json!({"id": "vale", "name": "Vale"})))
            .unwrap();
        package.lands.insert(key.to_string(), land);
    }
    package.write(dir.path()).unwrap();
    dir
}

/// What delvedit prints for `args`, read as JSON.
fn delvedit(args: &[&str]) -> anyhow::Result<Value> {
    let cli = Cli::try_parse_from(std::iter::once("delvedit").chain(args.iter().copied()))?;
    Ok(serde_json::from_str(&run(cli)?.text)?)
}

#[test]
fn get_lists_the_kinds_the_package_and_its_lands_hold() {
    let dir = package(&["east", "west"]);
    let at = dir.path().to_str().unwrap();
    assert_eq!(
        delvedit(&["get", at]).unwrap(),
        json!({"records": ["items"], "lands": {"east": ["zones"], "west": ["zones"]}})
    );
}

#[test]
fn get_gives_a_kinds_ids_a_record_or_the_manifest() {
    let dir = package(&["main"]);
    let at = dir.path().to_str().unwrap();
    assert_eq!(delvedit(&["get", at, "items"]).unwrap(), json!(["pebble"]));
    assert_eq!(
        delvedit(&["get", at, "items", "pebble"]).unwrap()["name"],
        "Pebble"
    );
    assert_eq!(delvedit(&["get", at, "package"]).unwrap()["slug"], "hills");
    let missing = delvedit(&["get", at, "items", "boulder"]).unwrap_err();
    assert!(missing.to_string().contains("no items boulder"), "{missing}");
}

#[test]
fn get_reads_a_lands_records_and_settings_naming_it_when_there_are_more() {
    let dir = package(&["east", "west"]);
    let at = dir.path().to_str().unwrap();
    assert_eq!(
        delvedit(&["get", at, "zones", "--land", "west"]).unwrap(),
        json!(["vale"])
    );
    assert_eq!(
        delvedit(&["get", at, "land", "--land", "west"]).unwrap()["name"],
        "The west"
    );
    let unnamed = delvedit(&["get", at, "land"]).unwrap_err();
    assert!(unnamed.to_string().contains("more than one Land"), "{unnamed}");
    assert!(delvedit(&["get", at, "land", "--land", "north"]).is_err());

    let one = package(&["main"]);
    assert_eq!(
        delvedit(&["get", one.path().to_str().unwrap(), "land"]).unwrap()["name"],
        "The main"
    );
}

#[test]
fn a_folder_that_isnt_a_package_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let refused = delvedit(&["get", dir.path().to_str().unwrap()]).unwrap_err();
    assert!(refused.to_string().contains("isn't a package"), "{refused}");
}

#[test]
fn validate_gives_the_compactors_problems_and_says_the_package_is_wanting() {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("loose", "Loose"));
    let table = json!({"id": "pocket", "name": "Pocket", "bands": [{"from": 1, "pools": [{"chance": 1, "items": ["marble"]}]}]});
    package
        .records
        .insert("loot-tables", "pocket", table.as_object().unwrap().clone())
        .unwrap();
    package.write(dir.path()).unwrap();
    let packages = tempfile::tempdir().unwrap();
    let at = dir.path().to_str().unwrap();
    let cli = Cli::try_parse_from([
        "delvedit",
        "validate",
        at,
        "--packages",
        packages.path().to_str().unwrap(),
    ])
    .unwrap();
    let printed = run(cli).unwrap();
    let problems: Value = serde_json::from_str(&printed.text).unwrap();
    let expected = wanderdelve_server::compact::compact(dir.path(), packages.path()).problems;
    assert!(expected.iter().any(|p| p.contains("marble")), "{expected:?}");
    assert_eq!(problems, json!({ "problems": expected }));
    assert!(printed.wanting);
}

#[test]
fn validate_finds_nothing_wrong_with_a_whole_package() {
    let packages = tempfile::tempdir().unwrap();
    let cli = Cli::try_parse_from([
        "delvedit",
        "validate",
        wanderdelve_source::testing::folder()
            .join("stock-sounds")
            .to_str()
            .unwrap(),
        "--packages",
        packages.path().to_str().unwrap(),
    ])
    .unwrap();
    let printed = run(cli).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&printed.text).unwrap(),
        json!({ "problems": [] })
    );
    assert!(!printed.wanting);
}

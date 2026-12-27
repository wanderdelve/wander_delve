use std::path::PathBuf;

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use wanderdelve_source::{Manifest, Package};

use super::PackageScreen;
use crate::screens::start::Start;
use crate::testing::{self, click, press, wait_for};
use crate::{App, Shared};

/// The page of a package with two items and a sound theme nothing edits, in the app.
fn page() -> (tempfile::TempDir, Shared, PathBuf) {
    let (dir, shared) = testing::fresh();
    let at = shared.folders.projects().join("keep");
    let mut p = Package::new(Manifest::new("keep", "The Keep"));
    for (kind, id) in [("items", "axe"), ("items", "bow"), ("cave-themes", "damp")] {
        let record = json!({"id": id, "name": id}).as_object().unwrap().clone();
        p.records.insert(kind, id, record).unwrap();
    }
    p.write(&at).unwrap();
    (dir, shared, at)
}

/// Makes the package at `at` a World, by giving it a `world` record.
fn make_world(at: &std::path::Path) {
    let mut p = Package::read(at).unwrap();
    let settings = json!({"name": "The Keep"}).as_object().unwrap().clone();
    p.records.insert("world", "settings", settings).unwrap();
    p.write(at).unwrap();
}

fn open(shared: Shared, at: &std::path::Path) -> Harness<'static, App> {
    let mut app = App::new(Start::default(), shared);
    app.open(PackageScreen::open(at));
    let mut h = testing::harness(app);
    wait_for(&mut h, "ADD");
    h
}

#[test]
fn the_page_counts_what_a_package_holds_and_opens_each_kind_in_its_editor() {
    let (_dir, shared, at) = page();
    let mut h = open(shared, &at);
    h.get_by_label("The Keep");
    h.get_by_label("2");
    h.get_by_label("It also has these, which Build can't edit yet: Cave themes (1).");
    press(&mut h, "Items");
    h.get_by_label("Records of keep");
    assert!(h.query_all_by_label_contains("axe").count() > 0);
    press(&mut h, "‹ Back");
    for kind in ["Factions", "Flags"] {
        press(&mut h, kind);
        h.get_by_label("Records of keep");
        press(&mut h, "‹ Back");
    }
    h.get_by_label("The Keep");
}

#[test]
fn a_land_is_added_with_its_size_and_opens_in_the_land_editor() {
    let (_dir, shared, at) = page();
    let mut h = open(shared, &at);
    press(&mut h, "Land");
    assert!(testing::disabled(&h, "Add Land"), "it has no name yet");
    h.get_by_label("1.6 by 1.6 miles");
    h.get_by_label("Land's name").click();
    testing::settle(&mut h);
    h.get_by_label("Land's name").type_text("North Isle");
    testing::settle(&mut h);
    press(&mut h, "Add Land");
    wait_for(&mut h, "LANDS");
    assert!(h.query_by_label("Add Land").is_none());
    assert_eq!(
        Package::read(&at).unwrap().lands["north-isle"]
            .ground
            .chunks()
            .count(),
        4
    );

    press(&mut h, "Land");
    h.get_by_label("Land's name").click();
    testing::settle(&mut h);
    h.get_by_label("Land's name").type_text("north isle");
    testing::settle(&mut h);
    press(&mut h, "Add Land");
    h.get_by_label("There's already a Land north-isle.");
    click(&mut h, "Cancel");
    h.get_by_role_and_label(Role::Button, "North Isle").click();
    testing::wait_until(&mut h, "ADD", "went as the Land editor opened", |h| {
        h.query_by_label("ADD").is_none()
    });
}

#[test]
fn a_dungeon_is_added_set_up_opened_and_removed() {
    let (_dir, shared, at) = page();
    let mut h = open(shared, &at);
    press(&mut h, "Dungeon");
    assert!(testing::disabled(&h, "Add dungeon"), "it has no name yet");
    retype(&mut h, "Dungeon's name", "The Old Cellar");
    retype(&mut h, "Players", "5");
    press(&mut h, "Add dungeon");
    wait_for(&mut h, "DUNGEONS");
    h.get_by_label("Level 1 · for up to 5");
    let read = || Package::read(&at).unwrap().dungeons;
    assert_eq!(read()["the-old-cellar"].settings["players"], 5);

    press(&mut h, "Settings");
    retype(&mut h, "Highest level", "4");
    click(&mut h, "Limit sight");
    press(&mut h, "Save settings");
    wait_for(&mut h, "Levels 1 to 4 · for up to 5");
    assert_eq!(read()["the-old-cellar"].settings["sight"], 300.0);

    press(&mut h, "Settings");
    h.get_by_label("Time of day").click();
    testing::settle(&mut h);
    click(&mut h, "Dusk");
    h.get_by_label("Scenery").click();
    testing::settle(&mut h);
    click(&mut h, "Tiny island");
    press(&mut h, "Save settings");
    wait_for(&mut h, "Levels 1 to 4 · for up to 5");
    let sky = &read()["the-old-cellar"].settings["sky"];
    assert_eq!(
        (&sky["time"], &sky["scenery"]),
        (&"dusk".into(), &"tiny-island".into())
    );
    assert!(read()["the-old-cellar"].settings.get("resettable").is_none());
    press(&mut h, "Settings");
    h.get_by_label("Copies can be reset").click();
    press(&mut h, "Save settings");
    wait_for(&mut h, "Levels 1 to 4 · for up to 5");
    assert_eq!(read()["the-old-cellar"].settings["resettable"], false);

    h.get_by_role_and_label(Role::Button, "The Old Cellar").click();
    testing::wait_until(&mut h, "Level", "went as the editor opened", |h| {
        h.query_by_label("Level").is_some()
    });
    assert!(h.query_by_label("Raise").is_none(), "there's no ground to shape");
    press(&mut h, "‹ Back");
    wait_for(&mut h, "DUNGEONS");
    press(&mut h, "Settings");
    press(&mut h, "Remove…");
    press(&mut h, "Remove it and all that's in it");
    testing::wait_until(&mut h, "DUNGEONS", "went with the last one", |h| {
        h.query_by_label("DUNGEONS").is_none()
    });
    assert!(read().is_empty());
}

#[test]
fn an_instanced_land_is_added_from_a_setup_and_listed_with_the_lands() {
    let (_dir, shared, at) = page();
    let mut h = open(shared, &at);
    press(&mut h, "Instanced Land");
    assert!(testing::disabled(&h, "Add instanced Land"), "it has no name yet");
    testing::wait_until(&mut h, "Reading…", "the biomes were read", |h| {
        h.query_by_label("Reading…").is_none()
    });
    retype(&mut h, "Instanced Land's name", "The Fen");
    retype(&mut h, "Width", "400");
    retype(&mut h, "Highest level", "6");
    h.get_by_label("Ground").click();
    testing::settle(&mut h);
    click(&mut h, "Basin ringed by hills");
    h.get_by_label("Way in").click();
    testing::settle(&mut h);
    click(&mut h, "In a cavern");
    retype(&mut h, "Cavern depth", "120");
    h.get_by_label("Time of day").click();
    testing::settle(&mut h);
    click(&mut h, "Dusk");
    press(&mut h, "Add instanced Land");
    wait_for(&mut h, "LANDS");
    h.get_by_role_and_label(Role::Button, "The Fen");
    assert!(h.query_by_label("Add instanced Land").is_none());

    let land = &Package::read(&at).unwrap().lands["the-fen"];
    let instanced = &land.settings["instanced"];
    assert_eq!(instanced["levels"], json!([1, 6]));
    assert_eq!(instanced["sky"]["time"], "dusk");
    let xs = instanced["boundary"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p[0].as_f64().unwrap());
    let wide = xs.clone().fold(f64::MIN, f64::max) - xs.fold(f64::MAX, f64::min);
    assert!((300.0..=500.0).contains(&wide), "about 400 ft: {wide}");
    assert!(land.caves.get("the-fen-cave").is_some(), "its first cavern");
    let portal = land.records.of("portals").next().unwrap().1;
    assert_eq!(portal["name"], "the-fen");

    press(&mut h, "Instanced Land");
    retype(&mut h, "Instanced Land's name", "the fen");
    press(&mut h, "Add instanced Land");
    wait_for(&mut h, "There's already a Land the-fen.");
    click(&mut h, "Cancel");
    assert!(h.query_by_label("Add instanced Land").is_none());
}

/// Types `text` over what's in the field labelled `label`, and leaves it.
fn retype(h: &mut Harness<'_, App>, label: &str, text: &str) {
    h.get_by_label(label).click();
    testing::settle(h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get_by_label(label).type_text(text);
    testing::settle(h);
    h.key_press(egui::Key::Enter);
    testing::settle(h);
}

/// Installs release `version` of package `slug`: its hash.
fn install(shared: &Shared, slug: &str, name: &str, version: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let mut manifest = Manifest::new(slug, name);
    manifest.version = version.parse().unwrap();
    Package::new(manifest).write(dir.path()).unwrap();
    let release = wanderdelve_source::release::build(dir.path()).unwrap();
    release.write_to(&shared.folders.packages()).unwrap();
    release.hash
}

#[test]
fn a_packages_name_and_version_are_saved_as_theyre_typed() {
    let (_dir, shared, at) = page();
    let mut h = open(shared, &at);
    let manifest = || Package::read(&at).unwrap().manifest;
    retype(&mut h, "Version", "1.2");
    assert_eq!(manifest().version.to_string(), "1.2");
    retype(&mut h, "Version", "soon");
    h.get_by_label("\"soon\" isn't a version: it's two numbers, as in 1.2.");
    assert_eq!(manifest().version.to_string(), "1.2");
    assert_eq!(h.get_by_label("Version").value().as_deref(), Some("1.2"));
    retype(&mut h, "Name", "The Old Keep");
    assert_eq!(manifest().name, "The Old Keep");
    h.get_by_label("The Old Keep");
    assert!(h.query_by_label_contains("isn't a version").is_none());
}

#[test]
fn a_package_builds_on_installed_ones_by_version_and_a_world_on_one_exactly() {
    let (_dir, shared, at) = page();
    install(&shared, "props", "Props", "1.1");
    install(&shared, "props", "Props", "1.3");
    let mut h = open(shared, &at);
    click(&mut h, "Build on another…");
    click(&mut h, "Props 1.3");
    let need = &Package::read(&at).unwrap().manifest.dependencies[0];
    assert_eq!(
        (need.version.unwrap().to_string(), &need.hash),
        ("1.3".into(), &None)
    );
    assert!(h.query_by_label("Exactly this").is_none(), "only a World pins");

    let (_dir, shared, at) = page();
    make_world(&at);
    install(&shared, "props", "Props", "1.1");
    let hash = install(&shared, "props", "Props", "1.3");
    let mut h = open(shared, &at);
    let needs = || Package::read(&at).unwrap().manifest.dependencies;
    h.get_by_label("Nothing: it stands alone.");
    click(&mut h, "Build on another…");
    click(&mut h, "Props 1.3");
    assert_eq!(needs()[0].version.unwrap().to_string(), "1.3");
    assert_eq!(needs()[0].hash, None);

    click(&mut h, "Exactly this");
    testing::wait_until(&mut h, "1.3", "was pinned", |_| needs()[0].hash.is_some());
    assert_eq!(needs()[0].hash.as_deref(), Some(&hash[..]));
    testing::settle(&mut h);
    click(&mut h, "Exactly this");
    assert_eq!(needs()[0].hash, None);

    click(&mut h, "Remove");
    assert_eq!(needs(), []);
}

#[test]
fn a_package_that_isnt_installed_is_said_to_be_missing() {
    let (_dir, shared, at) = page();
    install(&shared, "props", "Props", "1.1");
    wanderdelve_edit::packages::change_manifest(&at, |m| {
        wanderdelve_edit::packages::depend_on(m, "props", "2.0".parse().unwrap(), None);
    })
    .unwrap();
    let h = open(shared, &at);
    h.get_by_label("No version that would do is installed.");

    let (_dir, shared, at) = page();
    make_world(&at);
    install(&shared, "props", "Props", "1.1");
    wanderdelve_edit::packages::change_manifest(&at, |m| {
        let other = Some("ab".repeat(32));
        wanderdelve_edit::packages::depend_on(m, "props", "1.1".parse().unwrap(), other);
    })
    .unwrap();
    let h = open(shared, &at);
    h.get_by_label("That very release isn't installed.");
}

#[test]
fn an_installed_package_shows_what_it_is_and_its_page_becomes_its_copys() {
    let (_dir, shared, at) = page();
    install(&shared, "props", "Props", "1.1");
    wanderdelve_edit::packages::change_manifest(&at, |m| {
        m.slug = "keep".into();
        wanderdelve_edit::packages::depend_on(m, "props", "1.0".parse().unwrap(), None);
    })
    .unwrap();
    let zip = wanderdelve_source::release::build(&at)
        .unwrap()
        .write_to(&shared.folders.packages())
        .unwrap();
    std::fs::remove_dir_all(&at).unwrap();

    let mut app = App::new(Start::default(), shared);
    app.open(PackageScreen::view(&zip));
    let mut h = testing::harness(app);
    wait_for(&mut h, "WHAT'S IN IT");
    h.get_by_label("Props, 1.0 or later 1.x");
    assert!(h.query_by_label("ADD").is_none());
    assert!(h.query_by_label("Name").is_none());
    press(&mut h, "Items");
    h.get_by_label("This one's installed, so it can't be changed.");

    h.get_by_role_and_label(Role::Button, "Copy to edit").click();
    wait_for(&mut h, "ADD");
    h.get_by_label("The Keep");
    assert!(h.query_by_label_contains("can't be changed").is_none());
    assert_eq!(Package::read(&at).unwrap().records.of("items").count(), 2);
}

#[test]
fn a_package_you_already_have_elsewhere_isnt_copied_again() {
    let (dir, shared, at) = page();
    let zip = wanderdelve_source::release::build(&at)
        .unwrap()
        .write_to(&shared.folders.packages())
        .unwrap();
    let elsewhere = dir.path().join("elsewhere");
    std::fs::rename(&at, &elsewhere).unwrap();
    crate::projects::add(&shared.folders, &elsewhere).unwrap();
    let mut app = App::new(Start::default(), shared);
    app.open(PackageScreen::view(&zip));
    let mut h = testing::harness(app);
    wait_for(&mut h, "Copy to edit");
    h.get_by_label("Copy to edit").click();
    testing::wait_until_shows(&mut h, "You already have a package with its id");
    assert!(!at.exists());
}

#[test]
fn validating_lists_what_is_wrong_and_keeps_it_while_its_put_right() {
    let (_dir, shared, at) = page();
    let mut p = Package::read(&at).unwrap();
    let table = json!({"id": "chest", "bands": [
        {"from": 1, "gold": 1, "pools": [{"chance": 1, "items": ["crown"]}]},
    ]});
    let table = table.as_object().unwrap().clone();
    p.records = Default::default();
    p.records.insert("loot-tables", "chest", table).unwrap();
    p.write(&at).unwrap();
    let mut h = open(shared, &at);
    press(&mut h, "Validate");
    testing::wait_until_shows(&mut h, "when it was last checked");
    assert!(h.query_all_by_label_contains("crown").count() > 0);

    press(&mut h, "Loot tables");
    // Put right before it's back on the page, which reads the package again on another thread.
    p.records = Default::default();
    p.write(&at).unwrap();
    press(&mut h, "‹ Back");
    assert!(h.query_all_by_label_contains("crown").count() > 0, "still listed");
    press(&mut h, "Validate");
    wait_for(&mut h, "Nothing's wrong with it.");
    retype(&mut h, "Version", "0.2");
    assert!(
        h.query_by_label("Nothing's wrong with it.").is_none(),
        "it's changed since"
    );
}

/// The releases installed, by version.
fn released(packages: &std::path::Path) -> Vec<String> {
    wanderdelve_edit::packages::installed(packages)
        .iter()
        .map(|(m, _)| m.version.to_string())
        .collect()
}

#[test]
fn a_release_is_made_once_and_a_changed_package_needs_another_version() {
    let (_dir, shared, at) = page();
    let mut p = Package::read(&at).unwrap();
    p.records = Default::default();
    p.write(&at).unwrap();
    let packages = shared.folders.packages();
    let mut h = open(shared, &at);
    press(&mut h, "Make release");
    wait_for(&mut h, "0.1 is made and installed.");
    h.get_by_label("Packages and Games can build on it now.");
    assert_eq!(released(&packages), ["0.1"]);
    let zips = || std::fs::read_dir(&packages).unwrap().count();
    let first = wanderdelve_edit::packages::installed(&packages).remove(0).1;
    let bytes = std::fs::read(&first).unwrap();

    // The same package again is the same release.
    press(&mut h, "Make release");
    wait_for(&mut h, "0.1 is made and installed.");
    assert_eq!(zips(), 1);

    retype(&mut h, "Name", "The New Keep");
    press(&mut h, "Make release");
    testing::wait_until_shows(&mut h, "There's already a release 0.1");
    assert_eq!(zips(), 1);
    press(&mut h, "Make it 0.2");
    wait_for(&mut h, "0.2 is made and installed.");
    assert_eq!(released(&packages), ["0.1", "0.2"]);
    assert_eq!(Package::read(&at).unwrap().manifest.version.to_string(), "0.2");
    assert_eq!(std::fs::read(&first).unwrap(), bytes, "the first is as it was");
}

#[test]
fn a_package_with_something_wrong_isnt_released() {
    let (_dir, shared, at) = page();
    let mut p = Package::read(&at).unwrap();
    let table = json!({"id": "chest"}).as_object().unwrap().clone();
    p.records.insert("loot-tables", "chest", table).unwrap();
    p.write(&at).unwrap();
    let packages = shared.folders.packages();
    let mut h = open(shared, &at);
    press(&mut h, "Make release");
    testing::wait_until_shows(&mut h, "when it was last checked");
    assert_eq!(released(&packages), Vec::<String>::new());
}

#[test]
fn only_a_world_has_achievements_to_add() {
    let (_dir, shared, at) = page();
    let mut h = open(shared, &at);
    assert!(h.query_by_label("Lore").is_some() && h.query_by_label("Achievements").is_none());
    press(&mut h, "‹ Back");
    let mut package = Package::read(&at).unwrap();
    let settings = json!({"name": "Keep"}).as_object().unwrap().clone();
    package.records.insert("world", "settings", settings).unwrap();
    package.write(&at).unwrap();
    h.state_mut().open(PackageScreen::open(&at));
    wait_for(&mut h, "ADD");
    press(&mut h, "Achievements");
    testing::wait_until_shows(&mut h, "Stock achievements, made from the World");
}

//! Packages bundled with the app, copied in once, each World with a first Game.

use std::path::Path;

use serde_json::json;
use wanderdelve_game::Game;
use wanderdelve_game::bundled::{Copied, copy_in};
use wanderdelve_game::installed::Packages;
use wanderdelve_source::land::Land;
use wanderdelve_source::manifest::{Dependency, Manifest};
use wanderdelve_source::package::Package;

fn bundle(dir: &Path, slug: &str, world: bool) {
    bundle_named(dir, slug, world, slug);
}

/// A release of `slug`, whose World's settings name it `name`, so each name is another release.
fn bundle_named(dir: &Path, slug: &str, world: bool, name: &str) {
    let mut p = Package::new(Manifest::new(slug, &format!("The {slug}")));
    if world {
        let settings = json!({"name": name}).as_object().unwrap().clone();
        p.records.insert("world", "settings", settings).unwrap();
        p.lands.insert("main".into(), Land::new("main").unwrap());
    }
    let src = dir.join("src").join(slug);
    p.write(&src).unwrap();
    wanderdelve_source::release::build(&src)
        .unwrap()
        .write_to(&dir.join("bundled"))
        .unwrap();
}

#[test]
fn bundled_packages_are_copied_in_once_each_world_with_a_game() {
    let dir = tempfile::tempdir().unwrap();
    bundle(dir.path(), "stock-bits", false);
    bundle(dir.path(), "small", true);
    std::fs::write(dir.path().join("bundled/broken.zip"), b"no").unwrap();
    let packages = Packages::new(dir.path().join("packages"));
    let games = dir.path().join("games");
    // Someone's own Game took the World's folder name already.
    std::fs::create_dir_all(games.join("small")).unwrap();

    let copied = copy_in(&dir.path().join("bundled"), &packages, &games);
    let mut made = Vec::new();
    let mut failed = 0;
    for c in &copied {
        match c {
            Copied::Installed { game: Some(game), .. } => made.push(game.clone()),
            Copied::Installed { game: None, .. } => {}
            Copied::Failed(..) => failed += 1,
        }
    }
    assert_eq!((copied.len(), failed), (3, 1));
    assert_eq!(packages.list().len(), 2);
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].folder, games.join("small-2"));
    assert_eq!(made[0].file.name, "The small");
    assert!(made[0].load(packages.dir()).is_ok());

    // Again: nothing new, and nothing replaced.
    let again = copy_in(&dir.path().join("bundled"), &packages, &games);
    assert_eq!(again.len(), 1, "only the broken one, tried again");
    assert!(!games.join("small-3").exists());
}

/// Bundles a release of World `slug` at `version`.
fn bundle_version(dir: &Path, slug: &str, version: &str) {
    let mut manifest = Manifest::new(slug, &format!("The {slug}"));
    manifest.version = version.parse().unwrap();
    let mut p = Package::new(manifest);
    let settings = json!({"name": slug}).as_object().unwrap().clone();
    p.records.insert("world", "settings", settings).unwrap();
    p.lands.insert("main".into(), Land::new("main").unwrap());
    let src = dir.join("src").join(slug);
    p.write(&src).unwrap();
    wanderdelve_source::release::build(&src)
        .unwrap()
        .write_to(&dir.join("bundled"))
        .unwrap();
}

#[test]
fn another_build_of_a_pinned_version_takes_its_place_in_the_game() {
    let dir = tempfile::tempdir().unwrap();
    let packages = Packages::new(dir.path().join("packages"));
    let games = dir.path().join("games");
    bundle(dir.path(), "small", true);
    copy_in(&dir.path().join("bundled"), &packages, &games);
    let before = Game::read(&games.join("small")).unwrap();

    bundle_named(dir.path(), "small", true, "Small, changed");
    let copied = copy_in(&dir.path().join("bundled"), &packages, &games);
    let [
        Copied::Installed {
            path,
            game: None,
            swapped,
        },
    ] = &copied[..]
    else {
        panic!("{copied:?}");
    };
    assert_eq!(swapped.len(), 1);
    assert_eq!(wanderdelve_game::game_folders(&games), [games.join("small")]);
    let after = Game::read(&games.join("small")).unwrap();
    assert_ne!(after.world_pin(), before.world_pin());
    assert_eq!(packages.dir().join(after.world_pin().unwrap().file_name()), *path);
    assert!(after.load(packages.dir()).is_ok());
}

#[test]
fn a_newer_version_of_a_world_is_installed_and_the_game_kept_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let packages = Packages::new(dir.path().join("packages"));
    let games = dir.path().join("games");
    bundle_version(dir.path(), "small", "0.1.0");
    copy_in(&dir.path().join("bundled"), &packages, &games);
    let before = Game::read(&games.join("small")).unwrap();

    bundle_version(dir.path(), "small", "0.2.0");
    let copied = copy_in(&dir.path().join("bundled"), &packages, &games);
    assert!(
        matches!(&copied[..], [Copied::Installed { game: None, swapped, .. }] if swapped.is_empty()),
        "{copied:?}"
    );
    assert_eq!(packages.list().len(), 2);
    assert_eq!(wanderdelve_game::game_folders(&games), [games.join("small")]);
    assert_eq!(Game::read(&games.join("small")).unwrap(), before);
}

/// Bundles World `slug`, needing version 0.1.0 of each package in `needs`.
fn bundle_needing(dir: &Path, slug: &str, needs: &[&str]) {
    let mut manifest = Manifest::new(slug, &format!("The {slug}"));
    manifest.dependencies = needs
        .iter()
        .map(|need| Dependency {
            slug: need.to_string(),
            version: Some("0.1.0".parse().unwrap()),
            hash: None,
        })
        .collect();
    let mut p = Package::new(manifest);
    let settings = json!({"name": slug}).as_object().unwrap().clone();
    p.records.insert("world", "settings", settings).unwrap();
    p.lands.insert("main".into(), Land::new("main").unwrap());
    let src = dir.join("src").join(slug);
    p.write(&src).unwrap();
    wanderdelve_source::release::build(&src)
        .unwrap()
        .write_to(&dir.join("bundled"))
        .unwrap();
}

/// The slugs of the packages installed.
fn installed(packages: &Packages) -> Vec<String> {
    packages.list().into_iter().map(|p| p.manifest.slug).collect()
}

#[test]
fn a_world_gets_its_game_whatever_order_what_it_needs_comes_in() {
    let dir = tempfile::tempdir().unwrap();
    let packages = Packages::new(dir.path().join("packages"));
    let games = dir.path().join("games");
    // Each comes before what it needs by name, and one needs another World.
    bundle_needing(dir.path(), "all", &["big", "stock-bits"]);
    bundle_needing(dir.path(), "big", &["stock-bits"]);
    bundle(dir.path(), "stock-bits", false);

    let copied = copy_in(&dir.path().join("bundled"), &packages, &games);
    assert!(
        copied.iter().all(|c| matches!(c, Copied::Installed { .. })),
        "{copied:?}"
    );
    assert_eq!(installed(&packages), ["all", "big", "stock-bits"]);
    for slug in ["all", "big"] {
        let game = Game::read(&games.join(slug)).unwrap();
        assert!(game.load(packages.dir()).is_ok(), "{slug}");
    }
}

#[test]
fn a_world_missing_what_it_needs_is_tried_again_once_thats_bundled() {
    let dir = tempfile::tempdir().unwrap();
    let packages = Packages::new(dir.path().join("packages"));
    let games = dir.path().join("games");
    bundle_needing(dir.path(), "big", &["stock-bits"]);
    let copied = copy_in(&dir.path().join("bundled"), &packages, &games);
    assert!(matches!(&copied[..], [Copied::Failed(..)]), "{copied:?}");
    assert!(installed(&packages).is_empty());

    bundle(dir.path(), "stock-bits", false);
    copy_in(&dir.path().join("bundled"), &packages, &games);
    assert_eq!(installed(&packages), ["big", "stock-bits"]);
    assert!(Game::read(&games.join("big")).is_ok());

    // Its Game deleted, it isn't made again.
    std::fs::remove_dir_all(games.join("big")).unwrap();
    assert!(copy_in(&dir.path().join("bundled"), &packages, &games).is_empty());
    assert!(wanderdelve_game::game_folders(&games).is_empty());
}

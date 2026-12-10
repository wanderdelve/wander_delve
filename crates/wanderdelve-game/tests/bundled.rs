//! Packages bundled with the app, copied in once, each World with a first Game.

use std::path::Path;

use serde_json::json;
use wanderdelve_game::Game;
use wanderdelve_game::bundled::{Copied, copy_in};
use wanderdelve_game::installed::Packages;
use wanderdelve_source::land::Land;
use wanderdelve_source::manifest::{Kind, Manifest};
use wanderdelve_source::package::Package;

fn bundle(dir: &Path, slug: &str, kind: Kind) {
    bundle_named(dir, slug, kind, slug);
}

/// A release of `slug`, whose World's settings name it `name`, so each name is another release.
fn bundle_named(dir: &Path, slug: &str, kind: Kind, name: &str) {
    let mut p = Package::new(Manifest::new(slug, kind, &format!("The {slug}")));
    if kind == Kind::World {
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
    bundle(dir.path(), "stock-bits", Kind::Assets);
    bundle(dir.path(), "small", Kind::World);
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
    let mut manifest = Manifest::new(slug, Kind::World, &format!("The {slug}"));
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
    bundle(dir.path(), "small", Kind::World);
    copy_in(&dir.path().join("bundled"), &packages, &games);
    let before = Game::read(&games.join("small")).unwrap();

    bundle_named(dir.path(), "small", Kind::World, "Small, changed");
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

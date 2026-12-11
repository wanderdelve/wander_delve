//! Installing release zips into the packages folder, listing them and deleting them.

use std::path::Path;

use serde_json::json;
use wanderdelve_game::installed::Packages;
use wanderdelve_game::{Error, Game};
use wanderdelve_source::land::Land;
use wanderdelve_source::manifest::Manifest;
use wanderdelve_source::package::Package;
use wanderdelve_source::release::Release;

/// The release of a package `slug` at `version`, its source under `dir`.
fn release(dir: &Path, slug: &str, world: bool, version: &str) -> Release {
    let mut m = Manifest::new(slug, slug);
    m.version = version.parse().unwrap();
    let mut p = Package::new(m);
    if world {
        let settings = json!({"name": slug}).as_object().unwrap().clone();
        p.records.insert("world", "settings", settings).unwrap();
        p.lands.insert("main".into(), Land::new("main").unwrap());
    }
    let src = dir.join("src").join(format!("{slug}-{version}"));
    p.write(&src).unwrap();
    wanderdelve_source::release::build(&src).unwrap()
}

#[test]
fn a_release_installs_once_checked_and_named_for_its_hash() {
    let dir = tempfile::tempdir().unwrap();
    let packages = Packages::new(dir.path().join("packages"));
    let r = release(dir.path(), "stock-bits", false, "0.1.0");
    let path = packages.install(&r.bytes, Some(&r.hash)).unwrap();
    assert_eq!(path, packages.dir().join(r.file_name()));
    assert!(std::fs::metadata(&path).unwrap().permissions().readonly());
    assert_eq!(packages.install(&r.bytes, None).unwrap(), path, "already there");
    assert_eq!(packages.by_hash(&r.hash).unwrap().path, path);
    assert!(packages.by_hash(&"0".repeat(64)).is_none());
    let same_start = format!("{}{}", &r.hash[..8], "0".repeat(56));
    assert!(
        packages.by_hash(&same_start).is_none(),
        "the whole hash has to match"
    );

    let wrong = "0".repeat(64);
    assert!(matches!(
        packages.install(&r.bytes, Some(&wrong)),
        Err(Error::Changed(..))
    ));
    assert!(packages.install(b"not a zip", None).is_err());
    let left: Vec<String> = std::fs::read_dir(packages.dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(left, [r.file_name()], "nothing half-installed is left");
}

#[test]
fn installed_packages_list_worlds_and_newest() {
    let dir = tempfile::tempdir().unwrap();
    let packages = Packages::new(dir.path().join("packages"));
    for (slug, world, version) in [
        ("stock-bits", false, "0.2.0"),
        ("stock-bits", false, "0.10.0"),
        ("small", true, "1.0.0"),
    ] {
        packages
            .install(&release(dir.path(), slug, world, version).bytes, None)
            .unwrap();
    }
    std::fs::write(packages.dir().join("junk.zip"), b"junk").unwrap();
    let listed = |v: Vec<wanderdelve_game::installed::Installed>| {
        v.iter()
            .map(|p| format!("{} {}", p.manifest.slug, p.manifest.version))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        listed(packages.list()),
        ["small 1.0.0", "stock-bits 0.2.0", "stock-bits 0.10.0"]
    );
    assert_eq!(listed(packages.worlds()), ["small 1.0.0"]);
    assert_eq!(listed(packages.newest()), ["small 1.0.0", "stock-bits 0.10.0"]);
    let needs = |version: &str| wanderdelve_source::manifest::Dependency {
        slug: "stock-bits".into(),
        version: Some(version.parse().unwrap()),
        hash: None,
    };
    assert_eq!(
        listed(packages.newest_meeting(&[needs("0.2.0")])),
        ["small 1.0.0", "stock-bits 0.2.0"]
    );
    assert_eq!(
        listed(packages.newest_meeting(&[needs("0.3.0")])),
        ["small 1.0.0", "stock-bits 0.10.0"],
        "none meets it, so the newest"
    );
}

#[test]
fn a_world_a_game_is_made_from_cant_be_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let packages = Packages::new(dir.path().join("packages"));
    let world = packages
        .install(&release(dir.path(), "small", true, "1.0.0").bytes, None)
        .unwrap();
    let other = packages
        .install(&release(dir.path(), "other", true, "1.0.0").bytes, None)
        .unwrap();
    let games = dir.path().join("games");
    Game::of_world(&games.join("mine"), "Mine", &world, packages.dir())
        .unwrap()
        .write()
        .unwrap();

    assert!(matches!(packages.delete(&world, &games), Err(Error::Invalid(_))));
    assert!(world.is_file());
    packages.delete(&other, &games).unwrap();
    assert!(!other.exists());
}

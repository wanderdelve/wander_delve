//! Upgrading installed releases in an older format. There's no older major of the format yet,
//! so these make releases in a made-up major 0 and upgrade them through a step from it.

use wanderdelve_source::manifest::Version;

use crate::installed::Packages;
use crate::testing::{STEPS, needs, old_release};

#[test]
fn old_releases_are_listed_and_left_out_of_play() {
    let dir = tempfile::tempdir().unwrap();
    let packages = dir.path().join("packages");
    let (kit, hash) = old_release(dir.path(), &packages, "kit", false, vec![]);
    let installed = Packages::with_steps(&packages, STEPS);
    let old = installed.old();
    assert_eq!(old.len(), 1);
    assert_eq!(
        (old[0].path.as_path(), old[0].hash.as_str(), old[0].to_string()),
        (kit.as_path(), hash.as_str(), "kit 1.0".to_string())
    );
    assert_eq!(old[0].peeked.format, Version { major: 0, minor: 0 });
    assert_eq!(installed.old_with_hash(&hash), Some(old[0].clone()));
    assert_eq!(installed.old_with_hash(&format!("{}0", &hash[..8])), None);
    assert!(installed.list().is_empty());
    assert_eq!(
        installed.by_hash(&hash),
        None,
        "an old release isn't one this app reads"
    );
}

#[test]
fn upgrading_a_world_upgrades_what_it_pins_first_and_repins_it() {
    let dir = tempfile::tempdir().unwrap();
    let packages = dir.path().join("packages");
    let (kit, kit_hash) = old_release(dir.path(), &packages, "kit", false, vec![]);
    let (sounds, _) = old_release(dir.path(), &packages, "sounds", false, vec![]);
    let (world, _) = old_release(
        dir.path(),
        &packages,
        "vale",
        true,
        vec![needs("kit", Some(&kit_hash)), needs("sounds", None)],
    );
    let installed = Packages::with_steps(&packages, STEPS);
    let done = installed.upgrade(&world).unwrap();
    let order: Vec<_> = done.iter().map(|u| u.to.manifest.slug.as_str()).collect();
    assert_eq!(order, ["kit", "sounds", "vale"]);
    assert_eq!(done[0].from, kit);
    assert_eq!(done[1].from, sounds);
    for up in &done {
        assert_eq!(
            up.to.manifest.version,
            crate::testing::version_1(),
            "the version's kept"
        );
        assert_eq!(up.to.manifest.name, "Upgraded", "the step ran");
        assert_eq!(up.to.manifest.format, wanderdelve_source::FORMAT);
    }
    let new_kit = wanderdelve_source::release::hash_of(&done[0].to.path).unwrap();
    assert_eq!(done[0].hash, new_kit);
    assert_eq!(done[0].to_string(), "kit 1.0");
    assert_eq!(
        installed.by_hash(&new_kit).map(|i| i.path),
        Some(done[0].to.path.clone())
    );
    let pin = done[2]
        .to
        .manifest
        .dependencies
        .iter()
        .find(|d| d.slug == "kit")
        .unwrap();
    assert_eq!(pin.hash.as_deref(), Some(new_kit.as_str()));
    // The old ones are kept, and the new ones play.
    assert!(kit.is_file() && world.is_file());
    assert_eq!(installed.list().len(), 3);
    assert!(installed.old().iter().all(|o| o.path != done[2].to.path));
    // Upgraded again, it comes out the same, and what it needs by version is in this format now.
    let again = installed.upgrade(&world).unwrap();
    let order: Vec<_> = again.iter().map(|u| u.to.manifest.slug.as_str()).collect();
    assert_eq!(order, ["kit", "vale"]);
    assert_eq!(again[1].to.path, done[2].to.path);
    assert_eq!(installed.list().len(), 3);
}

#[test]
fn a_release_upgrades_only_once_what_it_needs_has_in_this_format() {
    let dir = tempfile::tempdir().unwrap();
    let packages = dir.path().join("packages");
    let (kit, _) = old_release(dir.path(), &packages, "kit", false, vec![]);
    let installed = Packages::with_steps(&packages, STEPS);
    installed.upgrade(&kit).unwrap();
    let (world, _) = old_release(dir.path(), &packages, "vale", true, vec![needs("kit", None)]);
    let done = installed.upgrade(&world).unwrap();
    let order: Vec<_> = done.iter().map(|u| u.to.manifest.slug.as_str()).collect();
    assert_eq!(order, ["vale"], "kit's in this format already");
}

#[test]
fn every_release_it_needs_has_to_be_installed() {
    let dir = tempfile::tempdir().unwrap();
    let packages = dir.path().join("packages");
    let (pinned, _) = old_release(
        dir.path(),
        &packages,
        "vale",
        true,
        vec![needs("kit", Some(&"c".repeat(64)))],
    );
    let installed = Packages::with_steps(&packages, STEPS);
    let e = installed.upgrade(&pinned).unwrap_err().to_string();
    assert!(e.contains("kit cccccccc"), "{e}");
    let (needing, _) = old_release(dir.path(), &packages, "moor", true, vec![needs("sounds", None)]);
    let e = installed.upgrade(&needing).unwrap_err().to_string();
    assert!(e.contains("sounds 1.0"), "{e}");
    // Without a step from its format, it isn't upgraded.
    let e = Packages::new(&packages)
        .upgrade(&needing)
        .unwrap_err()
        .to_string();
    assert!(e.contains("nothing upgrades"), "{e}");
}

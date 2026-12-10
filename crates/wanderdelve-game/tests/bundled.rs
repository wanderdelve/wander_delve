//! Packages bundled with the app, copied in once, each World with a first Game.

use std::path::Path;

use serde_json::json;
use wanderdelve_game::bundled::{Copied, copy_in};
use wanderdelve_game::installed::Packages;
use wanderdelve_source::land::Land;
use wanderdelve_source::manifest::{Kind, Manifest};
use wanderdelve_source::package::Package;

fn bundle(dir: &Path, slug: &str, kind: Kind) {
    let mut p = Package::new(Manifest::new(slug, kind, &format!("The {slug}")));
    if kind == Kind::World {
        let settings = json!({"name": slug}).as_object().unwrap().clone();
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
            Copied::Installed(_, Some(game)) => made.push(game.clone()),
            Copied::Installed(_, None) => {}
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

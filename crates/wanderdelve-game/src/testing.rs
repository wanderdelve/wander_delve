//! Games made for tests, here and in the crates that use Games.

use std::path::{Path, PathBuf};

/// Makes a Game called `name` in `root/games/<folder>`, of a small World release it installs in
/// `root/packages/`, with `cover` as its World's cover.png where there's one, and gives the World's
/// release.
pub fn small_game(root: &Path, folder: &str, name: &str, cover: Option<&[u8]>) -> PathBuf {
    use wanderdelve_source::{Manifest, Package};
    let mut package = Package::new(Manifest::new("small", "Small"));
    let serde_json::Value::Object(settings) = serde_json::json!({"name": "Small world"}) else {
        unreachable!()
    };
    package.records.insert("world", "settings", settings).unwrap();
    let src = root.join("src/small");
    package.write(&src).unwrap();
    if let Some(cover) = cover {
        std::fs::write(src.join("cover.png"), cover).unwrap();
    }
    let release = wanderdelve_source::release::build(&src).unwrap();
    let packages = crate::installed::Packages::new(crate::packages_dir(root));
    let world = packages.install(&release.bytes, None).unwrap();
    let game = crate::games_dir(root).join(folder);
    crate::Game::of_world(&game, name, &world, packages.dir())
        .unwrap()
        .write()
        .unwrap();
    world
}

/// Installs version `version` of the small World `small_game` makes Games of in `root/packages/`,
/// giving its release.
pub fn newer_small(root: &Path, version: &str) -> PathBuf {
    use wanderdelve_source::{Manifest, Package};
    let mut manifest = Manifest::new("small", "Small");
    manifest.version = version.parse().unwrap();
    let mut package = Package::new(manifest);
    let serde_json::Value::Object(settings) = serde_json::json!({"name": "Small world"}) else {
        unreachable!()
    };
    package.records.insert("world", "settings", settings).unwrap();
    let src = root.join("src").join(format!("small-{version}"));
    package.write(&src).unwrap();
    let release = wanderdelve_source::release::build(&src).unwrap();
    crate::installed::Packages::new(crate::packages_dir(root))
        .install(&release.bytes, None)
        .unwrap()
}

/// Takes the installed release at `release` away, though releases are made read-only, so the Game
/// made from it misses it: its bytes, to supply again.
pub fn take_away(release: &Path) -> Vec<u8> {
    let bytes = std::fs::read(release).unwrap();
    let mut writable = std::fs::metadata(release).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    writable.set_readonly(false);
    std::fs::set_permissions(release, writable).unwrap();
    std::fs::remove_file(release).unwrap();
    bytes
}

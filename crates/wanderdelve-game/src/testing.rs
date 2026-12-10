//! Games made for tests, here and in the crates that use Games.

use std::path::{Path, PathBuf};

/// Makes a Game called `name` in `root/games/<folder>`, of a small World release it installs in
/// `root/packages/`, with `cover` as its World's cover.png where there's one, and gives the World's
/// release.
pub fn small_game(root: &Path, folder: &str, name: &str, cover: Option<&[u8]>) -> PathBuf {
    use wanderdelve_source::{Kind, Manifest, Package};
    let mut package = Package::new(Manifest::new("small", Kind::World, "Small"));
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

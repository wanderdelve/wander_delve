//! Games in a data folder, for the tests of Manage and its commands.
// Each test file uses only some of it.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

/// Makes a Game called `name` in `root/games/<folder>`, of a small World release it installs in
/// `root/packages/`, and gives the World's release.
pub fn game_in(root: &Path, folder: &str, name: &str) -> PathBuf {
    use wanderdelve_source::{Kind, Manifest, Package};
    let mut package = Package::new(Manifest::new("small", Kind::World, "Small"));
    let serde_json::Value::Object(settings) = serde_json::json!({"name": "Small world"}) else {
        unreachable!()
    };
    package.records.insert("world", "settings", settings).unwrap();
    let src = root.join("src/small");
    package.write(&src).unwrap();
    let release = wanderdelve_source::release::build(&src).unwrap();
    let packages = wanderdelve_game::installed::Packages::new(root.join("packages"));
    let world = packages.install(&release.bytes, None).unwrap();
    let game = root.join("games").join(folder);
    wanderdelve_game::Game::of_world(&game, name, &world, packages.dir())
        .unwrap()
        .write()
        .unwrap();
    world
}

/// Gives a Game in `game` characters, each a player's.
pub fn players_in(game: &Path, players: &[(&str, &str)]) {
    let saves = wanderdelve_saves::Saves::open(game.join("save.sqlite")).unwrap();
    for (player, class) in players {
        saves
            .create_character(&wanderdelve_protocol::create::NewCharacter {
                player: (*player).into(),
                origin: "stock/human".into(),
                class: (*class).into(),
                ..Default::default()
            })
            .unwrap();
    }
}

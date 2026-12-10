//! Games in a data folder, for the tests of Manage and its commands.
// Each test file uses only some of it.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

/// Makes a Game called `name` in `root/games/<folder>`, of a small World release it installs in
/// `root/packages/`, and gives the World's release.
pub fn game_in(root: &Path, folder: &str, name: &str) -> PathBuf {
    wanderdelve_game::testing::small_game(root, folder, name, None)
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

use std::path::Path;

use wanderdelve_protocol::rails::Character;
use wanderdelve_saves::Saves;

pub use crate::testing::{game_in, newer_small, release_of, tiny_png};
use crate::worlds::{AppWorlds, CharacterEntry, Worlds};

/// The worlds in data folder `root`: its Games, and the packages installed beside them.
fn worlds_in(root: &Path) -> AppWorlds {
    AppWorlds::new(root.join("games"), root.join("packages"))
}

#[test]
fn a_games_details_name_its_origins_and_classes() {
    let dir = tempfile::tempdir().unwrap();
    crate::testing::game_of(
        dir.path(),
        "fixture",
        "Fixture",
        &mut wanderdelve_source::testing::fixture(),
    );
    let details = worlds_in(dir.path()).details("games/fixture").unwrap();
    assert_eq!(details.origins.len(), 1);
    assert_eq!(details.origins[0].id, "stock-gameplay:human");
    assert_eq!(details.origins[0].name, "Human");
    assert_eq!(details.origins[0].body, "humanoid");
    for class in &details.classes {
        assert!(details.origins[0].classes.contains(&class.id));
    }
}

#[test]
fn your_name_is_kept_in_the_games_folder() {
    let dir = tempfile::tempdir().unwrap();
    game_in(dir.path(), "mine", "My game");
    let worlds = worlds_in(dir.path());
    assert_eq!(worlds.player_name("games/mine"), None);
    worlds.set_player_name("games/mine", "  Nev ").unwrap();
    assert_eq!(worlds.player_name("games/mine").as_deref(), Some("Nev"));
    assert!(dir.path().join("games/mine/you.toml").exists());
    worlds.set_player_name("games/mine", "").unwrap();
    assert_eq!(worlds.player_name("games/mine"), None);
    assert!(
        worlds.set_player_name("small-0.1", "Nev").is_err(),
        "only a Game keeps it"
    );
}

#[test]
fn the_character_you_last_entered_with_is_kept_beside_your_name() {
    let dir = tempfile::tempdir().unwrap();
    game_in(dir.path(), "mine", "My game");
    let worlds = worlds_in(dir.path());
    assert_eq!(worlds.last_character("games/mine"), None);
    worlds.set_player_name("games/mine", "Nev").unwrap();
    worlds.set_last_character("games/mine", 7).unwrap();
    assert_eq!(worlds.last_character("games/mine"), Some(7));
    assert_eq!(
        worlds.player_name("games/mine").as_deref(),
        Some("Nev"),
        "it keeps your name"
    );
    assert!(
        worlds.set_last_character("small-0.1", 7).is_err(),
        "only a Game keeps it"
    );
}

#[test]
fn your_characters_come_from_the_games_save_file() {
    let dir = tempfile::tempdir().unwrap();
    game_in(dir.path(), "mine", "My game");
    let worlds = worlds_in(dir.path());
    assert_eq!(worlds.characters("games/mine", "Nev"), Ok(Vec::new()));

    let mut saves = Saves::open(worlds.saves("games/mine").unwrap()).unwrap();
    let knight = Character {
        id: 4,
        handle: "Nev".into(),
        class: Some("stock-gameplay:warrior".into()),
        specialization: Some("praesidium".into()),
        level: 24,
        ..Default::default()
    };
    saves.import_characters(&[knight]).unwrap();
    drop(saves);

    assert_eq!(
        worlds.characters("games/mine", "nev"),
        Ok(vec![CharacterEntry {
            id: 4,
            class: Some("stock-gameplay:warrior".into()),
            specialization: Some("praesidium".into()),
            level: 24,
        }])
    );
    assert_eq!(worlds.characters("games/mine", " "), Ok(Vec::new()));
}

#[test]
fn installed_world_releases_are_found_by_their_release_hash() {
    let dir = tempfile::tempdir().unwrap();
    let world = release_of(dir.path(), "small", true);
    let assets = release_of(dir.path(), "stock-bits", false);
    let worlds = worlds_in(dir.path());
    assert!(!worlds.has_release(&world.hash));
    assert!(
        worlds.install_release(&world.bytes, &assets.hash).is_err(),
        "not what it said"
    );
    worlds.install_release(&world.bytes, &world.hash).unwrap();
    worlds.install_release(&assets.bytes, &assets.hash).unwrap();
    assert!(worlds.has_release(&world.hash) && worlds.has_release(&assets.hash));

    let id = worlds.by_hash(&world.hash).unwrap();
    assert_eq!(format!("{id}.zip"), world.file_name());
    assert_eq!(worlds.files(&id), None, "only a Game is played alone");
    assert!(worlds.details(&id).is_ok());
    assert_eq!(worlds.by_hash(&assets.hash), None, "only Worlds are worlds");
    assert!(worlds.list().is_empty(), "Play doesn't list them");
}

#[test]
fn an_installed_world_release_offers_characters_from_the_packages_it_needs() {
    let dir = tempfile::tempdir().unwrap();
    let mut fixture = wanderdelve_source::testing::fixture();
    let packages = dir.path().join("packages");
    crate::testing::install_releases(&packages, &mut fixture);
    let worlds = worlds_in(dir.path());
    let id = worlds
        .by_hash(&crate::testing::world_release(&mut fixture).hash)
        .unwrap();
    let details = worlds.details(&id).unwrap();
    assert_eq!(details.origins[0].id, "stock-gameplay:human");
}

/// Gives the Game in `folder` a character for each of `players`, a human of no class.
pub fn players_in(folder: &Path, players: &[&str]) {
    let saves = wanderdelve_saves::Saves::open(folder.join("save.sqlite")).unwrap();
    for player in players {
        saves
            .create_character(&wanderdelve_protocol::create::NewCharacter {
                player: (*player).into(),
                origin: "stock-gameplay:human".into(),
                ..Default::default()
            })
            .unwrap();
    }
}

#[test]
fn a_games_entry_says_when_a_newer_version_of_its_world_is_installed() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let worlds = AppWorlds::new(root.join("games"), root.join("packages"));
    game_in(root, "mine", "My game");
    assert_eq!(worlds.list()[0].newer, None);
    newer_small(root);
    assert_eq!(
        worlds.list()[0].newer,
        Some(crate::worlds::Newer {
            version: Some("0.2".into()),
            game: root.join("games/mine"),
        })
    );
}

#[test]
fn play_lists_the_games() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let worlds = AppWorlds::new(root.join("games"), root.join("packages"));
    assert!(!worlds.has_any());
    assert!(worlds.list().is_empty());
    assert_eq!(worlds.where_they_go(), "Make a Game in Manage");

    let world = game_in(root, "mine", "My game");
    std::fs::create_dir_all(root.join("games/not-a-game")).unwrap();
    assert!(worlds.has_any());
    let list = worlds.list();
    assert_eq!(list.len(), 1);
    let entry = &list[0];
    assert_eq!(
        (entry.id.as_str(), entry.name.as_str()),
        ("games/mine", "My game")
    );
    assert_eq!(entry.cover.as_deref(), Some(tiny_png().as_slice()));
    assert_eq!(entry.problem, None);
    assert!(worlds.details("games/mine").is_ok());
    assert_eq!(
        worlds.files("games/mine").unwrap(),
        (root.join("games/mine"), root.join("games/mine/save.sqlite"))
    );
    worlds.set_player_name("games/mine", "Nev").unwrap();
    assert_eq!(worlds.player_name("games/mine").as_deref(), Some("Nev"));
    assert!(root.join("games/mine/you.toml").is_file());
    assert_eq!(
        worlds.files("games/../mine"),
        None,
        "a Game's id names only its own folder"
    );

    // A Game whose World isn't installed says so.
    wanderdelve_game::testing::take_away(&world);
    let list = worlds.list();
    assert!(list[0].problem.is_some());
    assert!(worlds.details("games/mine").is_err());
}

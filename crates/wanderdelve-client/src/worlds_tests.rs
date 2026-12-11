use std::path::{Path, PathBuf};

use wanderdelve_protocol::rails::Character;
use wanderdelve_saves::Saves;

use crate::worlds::{AppWorlds, CharacterEntry, Worlds};

/// A PNG two pixels square.
pub fn tiny_png() -> Vec<u8> {
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(2, 2, image::Rgba([200, 150, 60, 255]))
        .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
        .unwrap();
    bytes
}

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
    assert_eq!(details.origins[0].id, "stock-system:human");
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
        worlds.set_player_name("small-0.1.0", "Nev").is_err(),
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
        class: Some("stock-system:knight".into()),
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
            class: Some("stock-system:knight".into()),
            specialization: Some("praesidium".into()),
            level: 24,
        }])
    );
    assert_eq!(worlds.characters("games/mine", " "), Ok(Vec::new()));
}

/// The release of a package `slug`, built under `dir`: a small World when `world`, else an empty
/// package.
pub fn release_of(dir: &Path, slug: &str, world: bool) -> wanderdelve_source::release::Release {
    use wanderdelve_source::{Manifest, Package};
    let mut package = Package::new(Manifest::new(slug, slug));
    if world {
        let serde_json::Value::Object(settings) = serde_json::json!({"name": "Small world"}) else {
            unreachable!()
        };
        package.records.insert("world", "settings", settings).unwrap();
    }
    let src = dir.join("src").join(slug);
    package.write(&src).unwrap();
    wanderdelve_source::release::build(&src).unwrap()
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
    assert_eq!(details.origins[0].id, "stock-system:human");
}

/// A Game called `name` in `root/games/<folder>`, of a World release installed in
/// `root/packages` with a cover.
pub fn game_in(root: &Path, folder: &str, name: &str) -> PathBuf {
    wanderdelve_game::testing::small_game(root, folder, name, Some(&tiny_png()))
}

/// Gives the Game in `folder` a character for each of `players`, a human of no class.
pub fn players_in(folder: &Path, players: &[&str]) {
    let saves = wanderdelve_saves::Saves::open(folder.join("save.sqlite")).unwrap();
    for player in players {
        saves
            .create_character(&wanderdelve_protocol::create::NewCharacter {
                player: (*player).into(),
                origin: "stock-system:human".into(),
                ..Default::default()
            })
            .unwrap();
    }
}

/// Installs version 0.2.0 of the small World `game_in` makes Games of, in `root/packages/`.
pub fn newer_small(root: &Path) {
    use wanderdelve_source::{Manifest, Package};
    let mut manifest = Manifest::new("small", "Small");
    manifest.version = "0.2.0".parse().unwrap();
    let src = root.join("src/small-newer");
    Package::new(manifest).write(&src).unwrap();
    let release = wanderdelve_source::release::build(&src).unwrap();
    wanderdelve_game::installed::Packages::new(root.join("packages"))
        .install(&release.bytes, None)
        .unwrap();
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
            version: "0.2.0".into(),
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
    let mut writable = std::fs::metadata(&world).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    writable.set_readonly(false);
    std::fs::set_permissions(&world, writable).unwrap();
    std::fs::remove_file(&world).unwrap();
    let list = worlds.list();
    assert!(list[0].problem.is_some());
    assert!(worlds.details("games/mine").is_err());
}

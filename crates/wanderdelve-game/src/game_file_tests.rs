//! `game.toml`'s format: a fixture for each format there's been, in `testdata/games/`, named
//! `<format>.toml` and kept as it was written, for good; and a test that its format moves with its
//! fields.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use wanderdelve_formats::{GAME_FORMAT, upgrade_game_file};

use crate::{Game, GameFile, Pin};

/// `GAME_FORMAT` as this test last saw it, and the hash of `game.toml`'s fields then.
const GAME_FORMAT_HASH: (u32, &str) = (
    1,
    "dd9f1d5d707c95a5047250e29ec9a00fb2b16e55841b9ec7eb97fd2b696309ef",
);

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/games")
}

/// A TOML value with each plain value put as its type, so only its fields and their types show.
fn shape(value: &mut toml::Value) {
    match value {
        toml::Value::Table(t) => t.iter_mut().for_each(|(_, v)| shape(v)),
        toml::Value::Array(a) => a.iter_mut().for_each(shape),
        v => *v = toml::Value::String(v.type_str().to_string()),
    }
}

#[test]
fn the_game_file_format_moves_with_its_fields() {
    let file = GameFile {
        format: GAME_FORMAT,
        name: "x".into(),
        world: "w".into(),
        packages: vec![Pin {
            slug: "w".into(),
            version: "1.0".parse().unwrap(),
            hash: "a".repeat(64),
        }],
    };
    let mut value = toml::Value::try_from(&file).unwrap();
    shape(&mut value);
    let hash: String = Sha256::digest(value.to_string().as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert!(
        hash == GAME_FORMAT_HASH.1 || GAME_FORMAT != GAME_FORMAT_HASH.0,
        "game.toml's fields changed: bump GAME_FORMAT in wanderdelve-formats, with a step from the \
         format before and its fixture in testdata/games, then set GAME_FORMAT_HASH to ({}, \"{hash}\")",
        GAME_FORMAT + 1
    );
    assert_eq!(
        (GAME_FORMAT, hash.as_str()),
        GAME_FORMAT_HASH,
        "set GAME_FORMAT_HASH to ({GAME_FORMAT}, \"{hash}\")"
    );
}

#[test]
fn every_game_file_format_has_a_fixture_that_upgrades_and_reads() {
    let mut formats = Vec::new();
    let dir = tempfile::tempdir().unwrap();
    for entry in std::fs::read_dir(fixtures()).unwrap() {
        let path = entry.unwrap().path();
        let format: u32 = path.file_stem().unwrap().to_str().unwrap().parse().unwrap();
        formats.push(format);
        let table: toml::Table = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let file: GameFile = upgrade_game_file(table).unwrap().try_into().unwrap();
        assert_eq!(file.format, GAME_FORMAT);
        assert!(file.packages.iter().any(|p| p.slug == file.world), "{format}");
        // Written and read back as a Game.
        let game = Game {
            folder: dir.path().join(format.to_string()),
            file,
        };
        game.write().unwrap();
        assert_eq!(Game::read(&game.folder).unwrap(), game);
    }
    formats.sort();
    assert_eq!(
        formats,
        (1..=GAME_FORMAT).collect::<Vec<_>>(),
        "testdata/games needs a fixture for each game.toml format"
    );
}

#[test]
fn a_game_file_of_another_format_says_which_way_to_upgrade() {
    let dir = tempfile::tempdir().unwrap();
    let write = |text: &str| std::fs::write(dir.path().join(crate::GAME_FILE), text).unwrap();
    let body = std::fs::read_to_string(fixtures().join("1.toml")).unwrap();
    write(&format!("format = {}\n{body}", GAME_FORMAT + 1));
    for e in [
        Game::read(dir.path()).unwrap_err().to_string(),
        Game::read_any(dir.path()).unwrap_err().to_string(),
    ] {
        assert!(e.contains("upgrade the app"), "{e}");
    }
    write(&format!("format = 0\n{body}"));
    assert!(Game::read(dir.path()).is_err() && Game::read_any(dir.path()).is_err());
    write(&body);
    assert_eq!(Game::read(dir.path()).unwrap().file.format, 1);
    let read = Game::read_any(dir.path()).unwrap();
    assert!(!read.older_file, "it's in this app's format");
    assert_eq!(read.game, Game::read(dir.path()).unwrap());
}

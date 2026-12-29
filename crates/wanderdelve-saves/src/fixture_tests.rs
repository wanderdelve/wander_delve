//! A fixture save for each save version from 23 on, in `testdata/saves/`, named for its version:
//! `<version>.sqlite`. Each is kept as it was made, for good, and upgraded here through every
//! migration since.
//!
//! A new migration needs its version's fixture, which `cargo test -p wanderdelve-saves
//! fixture_tests -- --ignored` writes if there isn't one.

use std::path::{Path, PathBuf};

use serde_json::json;

use crate::{Character, MIGRATIONS, NewCharacter, Saves};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/saves")
}

/// Every fixture, with the version it's named for, in order.
fn each() -> Vec<(usize, PathBuf)> {
    let mut found: Vec<(usize, PathBuf)> = std::fs::read_dir(fixtures())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "sqlite"))
        .map(|p| {
            let version = p.file_stem().unwrap().to_str().unwrap().parse().unwrap();
            (version, p)
        })
        .collect();
    found.sort();
    found
}

/// A character with something in most of what a save keeps.
fn ada() -> Character {
    serde_json::from_value(json!({
        "id": 7, "personaId": 3, "name": "Ada", "look": {"hair": "red"},
        "origin": "human", "class": "knight", "level": 4, "xp": 120,
        "talents": {"a": "b"}, "bars": [["strike"]],
        "position": {"continent": "north", "at": [1.0, 2.0, 3.0], "yaw": 0.5},
        "home": "vale", "gold": 250, "startingGiven": true,
        "quests": [
            {"quest": "wolves", "objectives": {"kill:wolf": 3}},
            {"quest": "letters", "completed": true}
        ]
    }))
    .unwrap()
}

#[test]
fn this_save_version_has_a_fixture() {
    assert!(
        each().iter().any(|(v, _)| *v == MIGRATIONS.len()),
        "testdata/saves needs a fixture for save version {}: see fixture_tests.rs",
        MIGRATIONS.len()
    );
}

#[test]
fn every_fixture_opens_in_this_version_with_what_it_had() {
    let dir = tempfile::tempdir().unwrap();
    for (version, path) in each() {
        let copy = dir.path().join(format!("{version}.sqlite"));
        std::fs::copy(&path, &copy).unwrap();
        let older = version < MIGRATIONS.len();
        assert_eq!(Saves::needs_upgrade(&copy).unwrap(), older, "{version}");
        if older {
            assert!(matches!(Saves::open(&copy), Err(crate::Error::Older { .. })));
        }
        let ran = Saves::upgrade(&copy).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(ran, MIGRATIONS.len() - version);
        assert!(!Saves::needs_upgrade(&copy).unwrap());
        let saves = Saves::open(&copy).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let have: i64 = saves
            .conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(have, MIGRATIONS.len() as i64);
        let c = saves.character_by_name("Ada").unwrap().expect("Ada is kept");
        assert_eq!((c.level, c.gold, c.quests.len()), (4, 250, 2), "{version}");
        assert_eq!(saves.characters_of("nev").unwrap().len(), 1, "{version}");
        if version >= 24 {
            assert_eq!(saves.hidden().unwrap()[0].thing, "old-sword", "{version}");
            assert_eq!(saves.matched_world().unwrap().as_deref(), Some("fragment 0.4"));
        }
        if version >= 25 {
            let roster = saves.roster("main/inn").unwrap().expect("its roster is kept");
            assert_eq!(roster[0].name, "Bram Hale", "{version}");
            assert_eq!(saves.seed().unwrap(), 42, "{version}");
        }
        if version >= 26 {
            assert_eq!(
                saves.hired().unwrap()[&7][0].hireling.name,
                "Wren Marsh",
                "{version}"
            );
        }
    }
}

#[test]
#[ignore = "writes this save version's fixture, when it has none"]
fn make_this_version_s_fixture() {
    let path = fixtures().join(format!("{}.sqlite", MIGRATIONS.len()));
    if path.exists() {
        return;
    }
    let saves = Saves::in_memory().unwrap();
    saves.import_character(&ada()).unwrap();
    saves
        .hide(
            7,
            &crate::HiddenThing {
                kind: wanderdelve_protocol::things::ThingKind::Item,
                thing: "old-sword".into(),
                value: json!({"item": "old-sword", "count": 1}),
            },
        )
        .unwrap();
    saves.set_matched_world("fragment 0.4").unwrap();
    saves.set_setting("seed", Some("42")).unwrap();
    saves
        .set_roster(
            "main/inn",
            &[crate::KeptHireling {
                place: 0,
                name: "Bram Hale".into(),
                origin: "human".into(),
                class: "knight".into(),
                specialization: "guard".into(),
                look: json!({"hair": "dark"}).as_object().unwrap().clone(),
            }],
        )
        .unwrap();
    saves
        .set_hired(
            7,
            &[crate::KeptHired {
                tavern: "main/inn".into(),
                hireling: crate::KeptHireling {
                    place: 4,
                    name: "Wren Marsh".into(),
                    origin: "human".into(),
                    class: "knight".into(),
                    specialization: "blade".into(),
                    look: json!({"hair": "red"}).as_object().unwrap().clone(),
                },
            }],
        )
        .unwrap();
    saves
        .create_character(&NewCharacter {
            player: "Nev".into(),
            origin: "human".into(),
            class: "knight".into(),
            look: json!({"hair": "dark"}).as_object().unwrap().clone(),
        })
        .unwrap();
    std::fs::create_dir_all(fixtures()).unwrap();
    saves.copy_to(&path).unwrap();
}

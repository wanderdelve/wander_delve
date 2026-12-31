use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::App;
use crate::screens::play::PlayScreen;
use crate::testing::{self, disabled, fileless, wait_for};
use crate::worlds::{CharacterEntry, ClassChoice, WorldDetails, WorldEntry, Worlds};

/// Worlds made up for a test.
#[derive(Default)]
pub struct FakeWorlds {
    pub worlds: Vec<WorldEntry>,
    pub names: Mutex<BTreeMap<String, String>>,
    pub last: Mutex<BTreeMap<String, i64>>,
    pub characters: Vec<(String, CharacterEntry)>,
    pub details: WorldDetails,
    /// While it's set, no world's details read, as when its packages need upgrading.
    pub unreadable: Arc<std::sync::atomic::AtomicBool>,
}

impl Worlds for FakeWorlds {
    fn where_they_go(&self) -> String {
        "Make a Game somewhere".into()
    }

    fn list(&self) -> Vec<WorldEntry> {
        self.worlds.clone()
    }

    fn details(&self, _id: &str) -> Result<WorldDetails, String> {
        if self.unreadable.load(std::sync::atomic::Ordering::SeqCst) {
            return Err("it needs packages that aren't here".into());
        }
        Ok(self.details.clone())
    }

    fn player_name(&self, id: &str) -> Option<String> {
        self.names.lock().unwrap().get(id).cloned()
    }

    fn set_player_name(&self, id: &str, name: &str) -> Result<(), String> {
        self.names.lock().unwrap().insert(id.into(), name.trim().into());
        Ok(())
    }

    fn last_character(&self, id: &str) -> Option<i64> {
        self.last.lock().unwrap().get(id).copied()
    }

    fn set_last_character(&self, id: &str, character: i64) -> Result<(), String> {
        self.last.lock().unwrap().insert(id.into(), character);
        Ok(())
    }

    fn characters(&self, _id: &str, name: &str) -> Result<Vec<CharacterEntry>, String> {
        Ok(self
            .characters
            .iter()
            .filter(|(owner, _)| owner.eq_ignore_ascii_case(name.trim()))
            .map(|(_, c)| c.clone())
            .collect())
    }

    fn by_hash(&self, _hash: &str) -> Option<String> {
        None
    }

    fn files(&self, _id: &str) -> Option<(PathBuf, PathBuf)> {
        None
    }

    fn has_release(&self, _hash: &str) -> bool {
        false
    }

    fn install_release(&self, _zip: &[u8], _hash: &str) -> Result<(), String> {
        Err("these worlds take no downloads".into())
    }
}

pub fn world(id: &str, name: &str) -> WorldEntry {
    WorldEntry {
        id: id.into(),
        name: name.into(),
        cover: None,
        problem: None,
        newer: None,
    }
}

pub fn knight_world() -> FakeWorlds {
    FakeWorlds {
        worlds: vec![world("ember", "Emberwake")],
        characters: vec![(
            "Nev".into(),
            CharacterEntry {
                id: 1,
                class: Some("stock-gameplay:warrior".into()),
                specialization: Some("praesidium".into()),
                level: 24,
            },
        )],
        details: WorldDetails {
            origins: Vec::new(),
            classes: vec![ClassChoice {
                id: "stock-gameplay:warrior".into(),
                name: "Knight".into(),
                description: String::new(),
                specializations: [("praesidium".into(), "Praesidium".into())].into(),
            }],
        },
        ..Default::default()
    }
}

pub fn harness(worlds: FakeWorlds) -> Harness<'static, App> {
    let mut shared = fileless();
    shared.worlds = Arc::new(worlds);
    testing::harness(App::new(PlayScreen::default(), shared))
}

#[test]
fn with_no_worlds_it_says_where_they_go() {
    let mut harness = harness(FakeWorlds::default());
    wait_for(&mut harness, "No worlds yet.");
    assert!(harness.query_by_label("Make a Game somewhere").is_some());
}

#[test]
fn your_name_shows_your_characters_by_class_spec_and_level() {
    let mut harness = harness(knight_world());
    wait_for(&mut harness, "Emberwake");
    harness.get_by_label("Emberwake").click();
    testing::settle(&mut harness);
    assert!(
        harness
            .query_by_label("Set your name to see your characters.")
            .is_some()
    );

    let field = harness.get_by_label("Your name in this world");
    field.focus();
    field.type_text("nev");
    testing::settle(&mut harness);
    harness.key_press(egui::Key::Enter);
    testing::settle(&mut harness);
    wait_for(&mut harness, "Knight · Praesidium · level 24");

    assert!(!disabled(&harness, "Enter"), "your only character's picked");
}

#[test]
fn the_character_you_last_entered_with_is_picked_or_else_the_first() {
    let mut worlds = knight_world();
    worlds.names.lock().unwrap().insert("ember".into(), "Nev".into());
    worlds.characters.push((
        "Nev".into(),
        CharacterEntry {
            id: 2,
            class: Some("stock-gameplay:warrior".into()),
            specialization: Some("praesidium".into()),
            level: 3,
        },
    ));
    worlds.last.lock().unwrap().insert("ember".into(), 2);
    let worlds = Arc::new(worlds);
    let mut shared = fileless();
    shared.worlds = worlds.clone();
    let mut harness = testing::harness(App::new(PlayScreen::default(), shared));
    wait_for(&mut harness, "Emberwake");
    harness.get_by_label("Emberwake").click();
    testing::settle(&mut harness);
    wait_for(&mut harness, "Knight · Praesidium · level 3");
    harness.get_by_label("Enter").click();
    testing::settle(&mut harness);
    assert_eq!(
        worlds.last.lock().unwrap().get("ember"),
        Some(&2),
        "it entered with the one picked"
    );

    assert_eq!(crate::screens::characters::preselect(&[], Some(2)), None);
    let listed = [worlds.characters[0].1.clone()];
    assert_eq!(
        crate::screens::characters::preselect(&listed, Some(2)),
        Some(1),
        "the last one's gone, so the first"
    );
}

#[test]
fn your_name_is_remembered_for_the_world() {
    let worlds = knight_world();
    worlds.names.lock().unwrap().insert("ember".into(), "Nev".into());
    let mut harness = harness(worlds);
    wait_for(&mut harness, "Emberwake");
    harness.get_by_label("Emberwake").click();
    testing::settle(&mut harness);
    wait_for(&mut harness, "Knight · Praesidium · level 24");
}

#[test]
fn a_world_that_cant_be_played_says_why() {
    let mut broken = world("old", "Old World");
    broken.problem = Some("it's a version 1 world".into());
    let mut harness = harness(FakeWorlds {
        worlds: vec![broken],
        ..Default::default()
    });
    wait_for(&mut harness, "Old World");
    harness.get_by_label("Old World").click();
    testing::settle(&mut harness);
    assert!(
        harness
            .query_by_label("It can't be played: it's a version 1 world.")
            .is_some()
    );
    assert!(harness.query_by_label("Enter").is_none());
}

#[test]
fn a_world_upgraded_in_manage_is_read_again_on_coming_back() {
    let mut ember = world("ember", "Emberwake");
    ember.newer = Some(crate::worlds::Newer {
        version: Some("0.2".into()),
        game: PathBuf::from("/nowhere/ember"),
    });
    let worlds = FakeWorlds {
        worlds: vec![ember],
        ..knight_world()
    };
    let unreadable = worlds.unreadable.clone();
    unreadable.store(true, std::sync::atomic::Ordering::SeqCst);
    let mut harness = harness(worlds);
    wait_for(&mut harness, "Emberwake");
    harness.get_by_label("Emberwake").click();
    testing::settle(&mut harness);
    assert!(disabled(&harness, "New character"), "it didn't read");
    // Manage upgrades it, and back in play it reads.
    unreadable.store(false, std::sync::atomic::Ordering::SeqCst);
    testing::click(&mut harness, "Manage…");
    testing::click(&mut harness, "‹ Back");
    testing::wait_for_enabled(&mut harness, "New character");
}

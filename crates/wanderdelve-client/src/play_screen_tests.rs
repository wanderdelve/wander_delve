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
    pub characters: Vec<(String, CharacterEntry)>,
    pub details: WorldDetails,
}

impl Worlds for FakeWorlds {
    fn where_they_go(&self) -> String {
        "Make a Game somewhere".into()
    }

    fn list(&self) -> Vec<WorldEntry> {
        self.worlds.clone()
    }

    fn details(&self, _id: &str) -> Result<WorldDetails, String> {
        Ok(self.details.clone())
    }

    fn player_name(&self, id: &str) -> Option<String> {
        self.names.lock().unwrap().get(id).cloned()
    }

    fn set_player_name(&self, id: &str, name: &str) -> Result<(), String> {
        self.names.lock().unwrap().insert(id.into(), name.trim().into());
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

    assert!(disabled(&harness, "Enter"));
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

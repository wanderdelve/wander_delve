use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::screens::play::PlayScreen;
use crate::worlds::{CharacterEntry, ClassChoice, WorldDetails, WorldEntry, Worlds};
use crate::{App, Folders, Options, Shared};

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
        "Put world zips in /somewhere".into()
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
}

pub fn world(id: &str, name: &str) -> WorldEntry {
    WorldEntry {
        id: id.into(),
        name: name.into(),
        cover: None,
        problem: None,
    }
}

pub fn knight_world() -> FakeWorlds {
    FakeWorlds {
        worlds: vec![world("ember", "Emberwake")],
        characters: vec![(
            "Nev".into(),
            CharacterEntry {
                id: 1,
                class: Some("stock/knight".into()),
                specialization: Some("praesidium".into()),
                level: 24,
            },
        )],
        details: WorldDetails {
            origins: Vec::new(),
            classes: vec![ClassChoice {
                id: "stock/knight".into(),
                name: "Knight".into(),
                description: String::new(),
                specializations: [("praesidium".into(), "Praesidium".into())].into(),
            }],
        },
        ..Default::default()
    }
}

pub fn harness(worlds: FakeWorlds) -> Harness<'static, App> {
    let mut shared = Shared::new(Folders::at("unused"), Options::default());
    shared.worlds = Arc::new(worlds);
    Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_ui_state(
            |ui, app: &mut App| {
                crate::theme::install(ui.ctx());
                app.ui(ui);
            },
            App::new(PlayScreen::default(), shared),
        )
}

/// Runs frames until `label` shows, as work on other threads finishes.
pub fn wait_for(harness: &mut Harness<'_, App>, label: &str) {
    let start = Instant::now();
    while harness.query_by_label(label).is_none() {
        assert!(start.elapsed() < Duration::from_secs(5), "{label:?} never showed");
        std::thread::sleep(Duration::from_millis(5));
        harness.run();
    }
}

#[test]
fn with_no_worlds_it_says_where_they_go() {
    let mut harness = harness(FakeWorlds::default());
    wait_for(&mut harness, "No worlds yet.");
    assert!(harness.query_by_label("Put world zips in /somewhere").is_some());
}

#[test]
fn your_name_shows_your_characters_by_class_spec_and_level() {
    let mut harness = harness(knight_world());
    wait_for(&mut harness, "Emberwake");
    harness.get_by_label("Emberwake").click();
    harness.run();
    assert!(
        harness
            .query_by_label("Set your name to see your characters.")
            .is_some()
    );

    let field = harness.get_by_label("Your name in this world");
    field.focus();
    field.type_text("nev");
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    wait_for(&mut harness, "Knight · Praesidium · level 24");

    let enter = harness.get_by_label("Enter");
    assert!(enter.accesskit_node().is_disabled());
}

#[test]
fn your_name_is_remembered_for_the_world() {
    let worlds = knight_world();
    worlds.names.lock().unwrap().insert("ember".into(), "Nev".into());
    let mut harness = harness(worlds);
    wait_for(&mut harness, "Emberwake");
    harness.get_by_label("Emberwake").click();
    harness.run();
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
    harness.run();
    assert!(
        harness
            .query_by_label("It can't be played: it's a version 1 world.")
            .is_some()
    );
    assert!(harness.query_by_label("Enter").is_none());
}

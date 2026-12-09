use std::sync::Arc;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use wanderdelve_protocol::messages::Character;
use wanderdelve_rules::combat::Class;

use crate::hud::Book;
use crate::scene::Scene;
use crate::spellbook::{Spellbook, entries};

fn scene_and_book() -> (Scene, Book) {
    let class: Class = serde_json::from_value(serde_json::json!({
        "id": "cleric",
        "abilities": [
            {"id": "renew", "name": "Renew", "level": 4},
            {"id": "smite", "name": "Holy Smite", "level": 1},
            {"id": "miracle", "name": "Miracle", "level": 40}
        ]
    }))
    .unwrap();
    let mut scene = Scene::default();
    scene.you = Some(Character {
        id: 1,
        class: "cleric".into(),
        level: 5,
        ..Default::default()
    });
    (scene, Book::of(&[Arc::new(class)]))
}

#[test]
fn the_spellbook_lists_attack_then_what_your_level_has_reached() {
    let (scene, book) = scene_and_book();
    let list = entries(&scene, &book);
    let shown: Vec<(&str, &str, i64)> = list
        .iter()
        .map(|e| (e.name.as_str(), e.letters.as_str(), e.level))
        .collect();
    assert_eq!(
        shown,
        [("Attack", "AT", 0), ("Holy Smite", "HS", 1), ("Renew", "RE", 4)]
    );
}

#[test]
fn the_spellbook_shows_while_its_open() {
    let (scene, book) = scene_and_book();
    let mut spellbook = Spellbook::default();
    spellbook.toggle();
    let mut harness = Harness::new_ui(move |ui| {
        crate::theme::install(ui.ctx());
        spellbook.show(ui.ctx(), &scene, &book);
    });
    harness.run();
    harness.get_by_label("Holy Smite");
    harness.get_by_label("Level 4");
}

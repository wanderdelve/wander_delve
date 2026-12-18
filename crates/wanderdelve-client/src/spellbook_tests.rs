use std::sync::Arc;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use wanderdelve_protocol::messages::Character;
use wanderdelve_rules::combat::Class;

use crate::hud::Book;
use crate::scene::Scene;
use crate::spellbook::{Spellbook, entries, phone_extras};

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
        spellbook.show(ui.ctx(), &scene, &book, None);
    });
    harness.run();
    harness.get_by_label("Holy Smite");
    harness.get_by_label("Level 4");
}

#[test]
fn a_phone_s_spellbook_lists_system_actions_and_what_you_carry_that_has_a_use() {
    use wanderdelve_protocol::messages::{InventoryFromServer, ServerMessage, ShownItem};
    let cake = |at: &str| ShownItem {
        at: at.into(),
        name: "Oat Cake".into(),
        r#use: "item:stock:oat-cake".into(),
        ..Default::default()
    };
    let mut inventory = crate::items::Inventory::default();
    inventory.hear(&ServerMessage::Inventory(InventoryFromServer {
        items: vec![
            cake("bag:0"),
            cake("bag:3"),
            ShownItem {
                at: "bag:1".into(),
                name: "Rock".into(),
                ..Default::default()
            },
        ],
        gold: 0,
    }));
    let extras = phone_extras(&inventory);
    assert_eq!(extras.len(), crate::system_actions::ACTIONS.len() + 1);
    assert_eq!(extras[0].id, "sys:autorun");
    assert_eq!(extras.last().map(|e| e.name.as_str()), Some("Oat Cake"));
}

#[test]
fn on_a_phone_a_tap_chooses_an_ability_and_another_lets_it_go() {
    let (scene, book) = scene_and_book();
    let inventory = crate::items::Inventory::default();
    let mut harness = Harness::new_ui_state(
        move |ui, spellbook: &mut Spellbook| {
            crate::theme::install(ui.ctx());
            spellbook.show(ui.ctx(), &scene, &book, Some(&inventory));
        },
        Spellbook {
            open: true,
            ..Default::default()
        },
    );
    harness.run();
    harness.get_by_label("Bags");
    harness.get_by_label("Tile for Holy Smite").click();
    harness.run();
    assert_eq!(harness.state().chosen.as_deref(), Some("smite"));
    harness.get_by_label("Tile for Holy Smite").click();
    harness.run();
    assert_eq!(harness.state().chosen, None);
}

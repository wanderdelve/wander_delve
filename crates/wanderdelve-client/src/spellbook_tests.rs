use std::sync::Arc;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use wanderdelve_protocol::messages::Character;
use wanderdelve_rules::combat::Class;

use crate::hud::Book;
use crate::scene::Scene;
use crate::spellbook::{Spellbook, carried, entries, interface_actions};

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
fn a_phone_s_items_page_lists_what_you_carry_that_has_a_use_once() {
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
    let names: Vec<String> = carried(&inventory).into_iter().map(|e| e.name).collect();
    assert_eq!(names, ["Oat Cake"]);

    let (scene, book) = scene_and_book();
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
    assert!(
        harness.query_by_label("Tile for Oat Cake").is_none(),
        "the abilities page has abilities only"
    );
    harness.get_by_label("Items").click();
    harness.run();
    assert!(harness.query_by_label("Tile for Holy Smite").is_none());
    harness.get_by_label("Tile for Oat Cake").click();
    harness.run();
    assert_eq!(harness.state().chosen.as_deref(), Some("item:stock:oat-cake"));
}

#[test]
fn a_desktops_spellbook_has_no_items_page() {
    let (scene, book) = scene_and_book();
    let mut harness = Harness::new_ui_state(
        move |ui, spellbook: &mut Spellbook| {
            crate::theme::install(ui.ctx());
            spellbook.show(ui.ctx(), &scene, &book, None);
        },
        Spellbook {
            open: true,
            page: crate::spellbook::Page::Items,
            ..Default::default()
        },
    );
    harness.run();
    assert!(harness.query_by_label("Items").is_none());
    assert_eq!(harness.state().page, crate::spellbook::Page::Abilities);
}

#[test]
fn interface_actions_are_a_page_of_their_own_with_the_quest_log_and_character() {
    let ids: Vec<String> = interface_actions().into_iter().map(|e| e.id).collect();
    for id in ["sys:bags", "sys:quests", "sys:character", "sys:autorun"] {
        assert!(ids.iter().any(|i| i == id), "{id}");
    }
    assert_eq!(crate::system_actions::action_of("sys:quests"), Some("quests"));
    assert_eq!(
        crate::system_actions::action_of("sys:character"),
        Some("character")
    );
    let (scene, book) = scene_and_book();
    let mut harness = Harness::new_ui_state(
        move |ui, spellbook: &mut Spellbook| {
            crate::theme::install(ui.ctx());
            spellbook.show(ui.ctx(), &scene, &book, None);
        },
        Spellbook {
            open: true,
            ..Default::default()
        },
    );
    harness.run();
    assert!(
        harness.query_by_label("Bags").is_none(),
        "the spellbook's abilities only"
    );
    harness.get_by_label("Interface actions").click();
    harness.run();
    assert!(harness.query_by_label("Tile for Holy Smite").is_none());
    let bags = harness.get_by_label("Tile for Bags").rect().center();
    harness.hover_at(bags);
    harness.drag_at(bags);
    harness.step();
    harness.hover_at(bags + egui::vec2(30.0, 0.0));
    harness.step();
    assert_eq!(
        harness.state().picked.as_deref(),
        Some("sys:bags"),
        "it drags onto a bar"
    );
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
    assert!(
        harness.query_by_label("Bags").is_none(),
        "they're Interface actions"
    );
    harness.get_by_label("Tile for Holy Smite").click();
    harness.run();
    assert_eq!(harness.state().chosen.as_deref(), Some("smite"));
    harness.get_by_label("Tile for Holy Smite").click();
    harness.run();
    assert_eq!(harness.state().chosen, None);
    harness.get_by_label("Shifted bars").click();
    harness.run();
    assert!(
        harness.state().shifted,
        "shift's under it, so it shows the shifted bars itself"
    );
}

#[test]
fn on_a_phone_a_held_ability_says_what_it_is_till_it_s_let_go() {
    let (scene, book) = scene_and_book();
    let inventory = crate::items::Inventory::default();
    let mut h = Harness::new_ui_state(
        move |ui, spellbook: &mut Spellbook| {
            crate::theme::install(ui.ctx());
            crate::phone_windows::set(ui.ctx(), true);
            spellbook.show(ui.ctx(), &scene, &book, Some(&inventory));
        },
        Spellbook {
            open: true,
            ..Default::default()
        },
    );
    h.run();
    let at = h.get_by_label("Tile for Holy Smite").rect().center();
    let press = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    h.event(egui::Event::PointerMoved(at));
    h.event(press(true));
    let mut said = Vec::new();
    // Well past the longest press that still counts as a tap.
    for _ in 0..12 {
        h.step();
        h.event(egui::Event::PointerMoved(at));
        said.push(h.state().hovered.clone());
    }
    assert_eq!(
        said.last().unwrap().as_deref(),
        Some("smite"),
        "it still says while held: {said:?}"
    );
    h.event(press(false));
    h.run();
    assert_eq!(h.state().chosen, None, "a hold doesn't choose it");
}

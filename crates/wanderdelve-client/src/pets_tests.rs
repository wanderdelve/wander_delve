use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use wanderdelve_protocol::messages::{
    Character, ClientMessage, PetFromClient, PetsFromServer, ServerMessage, ShownPet, SnapshotFromServer,
    WelcomeFromServer,
};

use crate::pets::{Button, message};

fn wolf() -> ShownPet {
    ShownPet {
        id: -7,
        name: "Wolf".into(),
        stance: "assist".into(),
        order: "follow".into(),
        ..Default::default()
    }
}

#[test]
fn each_button_asks_the_server_for_its_order() {
    let pet = |order: &str, target, stance: &str| {
        ClientMessage::Pet(PetFromClient {
            order: order.into(),
            target,
            stance: stance.into(),
            ..Default::default()
        })
    };
    assert_eq!(message(Button::Order("attack"), 9), pet("attack", 9, ""));
    assert_eq!(message(Button::Order("stay"), 9), pet("stay", 0, ""));
    assert_eq!(message(Button::Stance("passive"), 9), pet("stance", 0, "passive"));
    assert_eq!(message(Button::Dismiss, 9), pet("dismiss", 0, ""));
}

type State = (Vec<ShownPet>, Vec<ClientMessage>);

#[test]
fn the_bar_changes_the_pets_order_and_stance_at_once() {
    let mut harness = Harness::new_ui_state(
        |ui, (pets, sent): &mut State| {
            crate::theme::install(ui.ctx());
            sent.extend(crate::pets::bar(ui, pets, 9));
        },
        (vec![wolf()], Vec::new()),
    );
    harness.run();
    harness.get_by_label("Stay").click();
    harness.run();
    harness.get_by_label("Defensive").click();
    harness.run();
    harness.get_by_label("Attack").click();
    harness.run();
    let (pets, sent) = harness.state();
    assert_eq!(
        (pets[0].order.as_str(), pets[0].stance.as_str()),
        ("stay", "defensive")
    );
    assert_eq!(sent.len(), 3);
    assert_eq!(sent[2], message(Button::Order("attack"), 9));
}

#[test]
fn no_pet_no_bar() {
    let mut harness = Harness::new_ui_state(
        |ui, (pets, sent): &mut State| {
            crate::theme::install(ui.ctx());
            sent.extend(crate::pets::bar(ui, pets, 0));
        },
        (Vec::new(), Vec::new()),
    );
    harness.run();
    assert!(harness.query_by_label("Dismiss").is_none());
}

#[test]
fn the_pet_frame_shows_its_name_and_health_as_its_drawn() {
    let mut scene = crate::scene::Scene::default();
    scene.hear(&ServerMessage::Welcome(WelcomeFromServer {
        you: Character {
            id: 1,
            ..Default::default()
        },
        ..Default::default()
    }));
    scene.hear(&ServerMessage::Pets(PetsFromServer { pets: vec![wolf()] }));
    let view = crate::hud::pet_view(&scene, &scene.pets[0]);
    assert_eq!((view.name.as_str(), view.text.as_str()), ("Wolf", ""));
    scene.hear(&ServerMessage::Snapshot(SnapshotFromServer {
        characters: vec![Character {
            id: -7,
            health: 30.0,
            max_health: 120.0,
            ..Default::default()
        }],
    }));
    let view = crate::hud::pet_view(&scene, &scene.pets[0]);
    assert_eq!((view.health, view.text.as_str()), (0.25, "30 / 120"));
}

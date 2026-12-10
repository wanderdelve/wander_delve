use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use wanderdelve_protocol::messages::{
    Character, ClientMessage, PetFromClient, PetsFromServer, ServerMessage, ShownPet, SnapshotFromServer,
    WelcomeFromServer,
};

use std::sync::Arc;

use crate::hud::Book;
use crate::pets::{Asked, Button, message};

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
    let pet = |order: &str, target, stance: &str, ability: &str| {
        Some(ClientMessage::Pet(PetFromClient {
            order: order.into(),
            target,
            stance: stance.into(),
            ability: ability.into(),
            ..Default::default()
        }))
    };
    assert_eq!(message(&Button::Order("attack"), 9), pet("attack", 9, "", ""));
    assert_eq!(message(&Button::Order("stay"), 9), pet("stay", 0, "", ""));
    assert_eq!(message(&Button::Order("moveTo"), 9), None, "it waits for a spot");
    assert_eq!(
        message(&Button::Stance("passive"), 9),
        pet("stance", 0, "passive", "")
    );
    let bite = |aimed| Button::Ability {
        id: "bite".into(),
        aimed,
    };
    assert_eq!(message(&bite(true), 9), pet("use", 9, "", "bite"));
    assert_eq!(message(&bite(false), 9), pet("use", 0, "", "bite"));
    assert_eq!(message(&Button::Dismiss, 9), pet("dismiss", 0, "", ""));
}

type State = (Vec<ShownPet>, Book, Vec<Asked>);

fn bar_harness(pets: Vec<ShownPet>) -> Harness<'static, State> {
    let class: wanderdelve_rules::combat::Class = serde_json::from_value(serde_json::json!({
        "id": "hunter",
        "abilities": [{"id": "bite", "name": "Bite", "target": "enemy"}]
    }))
    .unwrap();
    let book = Book::of(&[Arc::new(class)]);
    let mut harness = Harness::new_ui_state(
        |ui, (pets, book, asked): &mut State| {
            crate::theme::install(ui.ctx());
            asked.extend(crate::pets::bar(ui, pets, book, "hunter", 9));
        },
        (pets, book, Vec::new()),
    );
    harness.run();
    harness
}

#[test]
fn the_bar_changes_the_pets_order_and_stance_at_once() {
    let mut harness = bar_harness(vec![wolf()]);
    harness.get_by_label("Stay").click();
    harness.run();
    harness.get_by_label("Defensive").click();
    harness.run();
    harness.get_by_label("Move To").click();
    harness.run();
    let (pets, _, asked) = harness.state();
    assert_eq!(
        (pets[0].order.as_str(), pets[0].stance.as_str()),
        ("stay", "defensive")
    );
    assert_eq!(asked.len(), 3);
    assert_eq!(asked[2], Asked::PickSpot);
}

#[test]
fn a_pets_abilities_are_used_by_a_click_and_used_on_their_own_by_a_right_click() {
    let mut harness = bar_harness(vec![ShownPet {
        abilities: vec!["bite".into()],
        ..wolf()
    }]);
    harness.get_by_label("Bite").click();
    harness.run();
    harness.get_by_label("Bite").click_secondary();
    harness.run();
    let (pets, _, asked) = harness.state();
    assert_eq!(
        asked,
        &[
            Asked::Send(
                message(
                    &Button::Ability {
                        id: "bite".into(),
                        aimed: true
                    },
                    9
                )
                .unwrap()
            ),
            Asked::Send(crate::pets::autocast("bite", true)),
        ]
    );
    assert_eq!(pets[0].autocast, ["bite"]);
    harness.get_by_label("Bite").click_secondary();
    harness.run();
    assert_eq!(
        harness.state().2.last(),
        Some(&Asked::Send(crate::pets::autocast("bite", false)))
    );
    assert!(harness.state().0[0].autocast.is_empty());
}

#[test]
fn no_pet_no_bar() {
    let harness = bar_harness(Vec::new());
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

#[test]
fn breath_runs_out_and_fills_between_what_the_server_says_and_goes_once_full() {
    use wanderdelve_protocol::messages::BreathFromServer;
    let breath = |left, rate| {
        ServerMessage::Breath(BreathFromServer {
            kind: "breath".into(),
            left,
            most: 60.0,
            rate,
        })
    };
    let mut scene = crate::scene::Scene::default();
    scene.advance(10.0);
    scene.hear(&breath(60.0, -1.0));
    scene.advance(25.0);
    assert_eq!(scene.breath_bars(), [("breath", 0.75)]);
    scene.advance(100.0);
    assert_eq!(scene.breath_bars(), [("breath", 0.0)], "it runs out, no further");
    scene.hear(&breath(0.0, 10.0));
    scene.advance(103.0);
    assert_eq!(scene.breath_bars(), [("breath", 0.5)]);
    scene.hear(&breath(60.0, 0.0));
    assert!(scene.breath_bars().is_empty());
}

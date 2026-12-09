use std::sync::Arc;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use wanderdelve_protocol::messages::{
    Character, ClientMessage, GridSpotsFromClient, ServerMessage, WelcomeFromServer,
};

use crate::grid_spots_view::SpotsWindow;
use crate::hud::Book;
use crate::scene::Scene;

type State = (SpotsWindow, Scene, Book, Vec<ClientMessage>);

fn harness(class: serde_json::Value) -> Harness<'static, State> {
    let class: wanderdelve_rules::combat::Class = serde_json::from_value(class).unwrap();
    let book = Book::of(&[Arc::new(class)]);
    let mut scene = Scene::default();
    scene.hear(&ServerMessage::Welcome(WelcomeFromServer {
        you: Character {
            id: 1,
            class: "cleric".into(),
            ..Default::default()
        },
        ..Default::default()
    }));
    let window = SpotsWindow { open: true };
    let mut harness = Harness::builder()
        .with_size(egui::vec2(700.0, 500.0))
        .build_ui_state(
            |ui, (window, scene, book, sent): &mut State| {
                crate::theme::install(ui.ctx());
                sent.extend(window.show(ui.ctx(), scene, book));
            },
            (window, scene, book, Vec::new()),
        );
    harness.run();
    harness
}

#[test]
fn picking_a_status_for_a_spot_keeps_it() {
    let mut harness = harness(serde_json::json!({
        "id": "cleric",
        "abilities": [
            {"id": "mend", "target": "ally", "effects": [{"type": "status", "affects": "target", "status": "mending"}]}
        ],
        "statuses": [{"id": "mending", "name": "Mending"}]
    }));
    harness
        .get_by_role_and_label(egui::accesskit::Role::ComboBox, "Top")
        .click();
    harness.run();
    harness.get_by_label("Mending").click();
    harness.run();
    let (_, scene, _, sent) = harness.state();
    assert_eq!(scene.grid_spots.len(), 1);
    assert_eq!(
        (
            scene.grid_spots[0].spot.as_str(),
            scene.grid_spots[0].status.as_str()
        ),
        ("top", "mending")
    );
    assert_eq!(
        sent,
        &[ClientMessage::GridSpots(GridSpotsFromClient {
            spots: scene.grid_spots.clone()
        })]
    );
    // It now shows in seconds left.
    harness.query_all_by_label("Seconds left").next().unwrap().click();
    harness.run();
    assert_eq!(harness.state().1.grid_spots[0].show, "number");
}

#[test]
fn a_class_that_puts_no_statuses_on_others_has_none_to_pick() {
    let harness = harness(serde_json::json!({"id": "cleric"}));
    assert!(
        harness
            .query_by_label("Your class puts no statuses on others to show.")
            .is_some()
    );
}

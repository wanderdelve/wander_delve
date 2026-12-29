use std::sync::Arc;

use egui::Color32;
use wanderdelve_protocol::messages::{
    Character, PartyFromServer, PartyMember, PartyStatusFromServer, ServerMessage, ShownStatus,
};
use wanderdelve_rules::combat::Class;

use crate::grid::{Border, Seen, cell_view, cells, cure_kinds, cures_held};
use crate::hud::Book;
use crate::looks::Looks;
use crate::scene::Scene;

fn member(id: i64, name: &str, online: bool) -> PartyMember {
    PartyMember {
        id,
        name: name.into(),
        online,
        ..PartyMember::default()
    }
}

fn cleric() -> Class {
    serde_json::from_value(serde_json::json!({
        "id": "cleric",
        "abilities": [
            {"id": "purify", "target": "ally", "effects": [{"type": "dispel", "affects": "target", "dispels": ["magic", "disease"]}]},
            {"id": "cleanse", "target": "self", "effects": [{"type": "dispel", "affects": "self", "dispels": ["poison"]}]},
            {"id": "strip", "target": "enemy", "effects": [{"type": "dispel", "affects": "target", "dispels": ["curse"]}]}
        ],
        "statuses": [{"id": "plague", "name": "Plague", "dispel": "disease"}]
    }))
    .unwrap()
}

#[test]
fn a_cell_shows_health_in_class_colour_and_its_members_state() {
    let status = PartyStatusFromServer {
        health: 30.0,
        max_health: 120.0,
        ..Default::default()
    };
    let green = Color32::from_rgb(0, 200, 0);
    let cell = cell_view(
        &member(2, "Bobbin", true),
        Seen {
            status: Some(&status),
            distance: Some(20.0),
            targeted: true,
            color: Some(green),
            ..Default::default()
        },
    );
    assert_eq!(
        (cell.name.as_str(), cell.health, cell.color),
        ("Bob", 0.25, green)
    );
    assert_eq!(
        (cell.far, cell.border, cell.text.as_str()),
        (false, Border::Targeted, "")
    );

    let away = cell_view(&member(3, "Cy", false), Seen::default());
    assert_eq!(
        (away.state.as_str(), away.text.as_str(), away.far),
        ("away", "Away", true)
    );
    assert_eq!(
        away.color,
        Color32::from_rgb(0x8a, 0x8a, 0x8a),
        "grey till its class is known"
    );

    let dead = PartyStatusFromServer {
        health: 50.0,
        max_health: 100.0,
        death: "dead".into(),
        ..Default::default()
    };
    let cell = cell_view(
        &member(4, "Dee", true),
        Seen {
            status: Some(&dead),
            distance: Some(60.0),
            attacked: true,
            targeted: true,
            cures: &["magic"],
            ..Default::default()
        },
    );
    assert_eq!((cell.health, cell.text.as_str(), cell.far), (0.0, "Dead", true));
    assert_eq!(
        cell.border,
        Border::Attacked,
        "being attacked shows over being targeted"
    );
    assert!(cell.cures.is_empty(), "there's nothing to cure on the dead");
}

#[test]
fn cure_dots_show_what_you_can_take_off_them() {
    let class = cleric();
    let kinds = cure_kinds(&class);
    assert_eq!(kinds.into_iter().collect::<Vec<_>>(), ["disease", "magic"]);
    let book = Book::of(&[Arc::new(class.clone())]);
    let sick = Character {
        statuses: vec![ShownStatus {
            status: "plague".into(),
            class: "cleric".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    assert_eq!(cures_held(&sick, &book, &cure_kinds(&class)), ["disease"]);
}

#[test]
fn the_grid_has_a_cell_for_each_member_you_included_once_youre_grouped() {
    let mut scene = Scene::default();
    scene.you = Some(Character {
        id: 1,
        class: "cleric".into(),
        health: 50.0,
        max_health: 100.0,
        ..Default::default()
    });
    let book = Book::of(&[Arc::new(cleric())]);
    let looks = Looks::of(&[serde_json::json!({"id": "cleric", "colors": {"major": "#2b3a6b"}})]);
    assert!(cells(&scene, &book, &looks).is_empty(), "no party, no grid");
    scene.hear(&ServerMessage::Party(PartyFromServer {
        members: vec![member(1, "Ada", true), member(2, "Bob", true)],
        ..Default::default()
    }));
    scene.near.insert(
        2,
        Character {
            id: 2,
            class: "cleric".into(),
            at: [10.0, 0.0, 0.0],
            health: 80.0,
            max_health: 80.0,
            ..Default::default()
        },
    );
    scene.near.insert(
        -9,
        Character {
            id: -9,
            target: 2,
            ..Default::default()
        },
    );
    let shown = cells(&scene, &book, &looks);
    assert_eq!(shown.len(), 2);
    assert_eq!(
        (shown[0].health, shown[0].far, shown[0].border),
        (0.5, false, Border::None)
    );
    assert_eq!(shown[0].color, Color32::from_rgb(0x2b, 0x3a, 0x6b));
    assert_eq!(
        (shown[1].health, shown[1].far, shown[1].border),
        (1.0, false, Border::Attacked)
    );
}

#[test]
fn a_big_party_s_grid_goes_five_to_a_row_or_a_column() {
    use crate::grid::{CELL_H, CELL_W, CellView, GROUP, draw};
    let cells: Vec<CellView> = (1..=7)
        .map(|id| CellView {
            id,
            ..Default::default()
        })
        .collect();
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(Default::default(), |ui| {
        let painter = ui.painter();
        let at = egui::Pos2::ZERO;
        let flat = draw(painter, at, &cells, false);
        assert_eq!(flat.len(), 7);
        assert_eq!(flat[GROUP - 1].0.top(), 0.0, "the first five in a row");
        assert_eq!(flat[GROUP].0.left(), 0.0, "the sixth starts the next row");
        assert!(flat[GROUP].0.top() >= CELL_H);
        let tall = draw(painter, at, &cells, true);
        assert_eq!(tall[GROUP - 1].0.left(), 0.0, "the first five in a column");
        assert_eq!(tall[GROUP].0.top(), 0.0, "the sixth starts the next column");
        assert!(tall[GROUP].0.left() >= CELL_W);
    });
    out.textures_delta.clear();
}

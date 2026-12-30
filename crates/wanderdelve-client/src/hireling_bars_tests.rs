//! A hireling's bar: what each button asks, which light, what a pick sends, and that a dead
//! hireling's bar is Revive alone.

use egui::{Rect, pos2, vec2};
use wanderdelve_protocol::messages::{ClientMessage, HirelingFromClient};

use crate::hireling_bars::{Asked, BarView, Button, Pick, draw, lit, order, picked, press};

fn wren() -> BarView {
    BarView {
        id: 7,
        holds: "moon".into(),
        ..BarView::default()
    }
}

fn sends(m: HirelingFromClient) -> Asked {
    Asked::Send(ClientMessage::Hireling(m))
}

#[test]
fn stop_sends_at_once_and_the_rest_arm_a_pick_for_their_hireling() {
    let v = wren();
    assert_eq!(press(Button::Stop, &v), sends(order(7, "stop")));
    assert_eq!(press(Button::GoThere, &v), Asked::Pick(Pick::Spot(7)));
    assert_eq!(press(Button::Use, &v), Asked::Pick(Pick::Use(7)));
    assert_eq!(press(Button::Attack, &v), Asked::Pick(Pick::Attack(7)));
    assert_eq!(press(Button::Cc, &v), Asked::Pick(Pick::Cc(7)));
    assert_eq!(press(Button::Revive, &v), sends(order(7, "revive")));
}

#[test]
fn a_lit_button_lets_its_hireling_go() {
    for (order_now, button) in [
        ("stop", Button::Stop),
        ("goThere", Button::GoThere),
        ("use", Button::Use),
    ] {
        let v = BarView {
            order: order_now.into(),
            ..wren()
        };
        assert!(lit(button, &v), "{order_now}");
        assert_eq!(press(button, &v), sends(order(7, "follow")), "{order_now}");
        let others = [Button::Stop, Button::GoThere, Button::Use]
            .into_iter()
            .filter(|b| *b != button);
        assert!(others.into_iter().all(|b| !lit(b, &v)));
    }
    let attacking = BarView {
        attacking: -3,
        ..wren()
    };
    assert!(lit(Button::Attack, &attacking));
    assert_eq!(
        press(Button::Attack, &attacking),
        sends(order(7, "attack")),
        "target 0 calls it off"
    );
    assert!(!lit(Button::Cc, &attacking));
}

#[test]
fn a_pick_sends_what_it_picked() {
    let spot = [1.0, 2.0, 3.0];
    let m = |m: HirelingFromClient| ClientMessage::Hireling(m);
    assert_eq!(
        picked(Pick::Spot(7), spot, "", 0),
        m(HirelingFromClient {
            spot,
            ..order(7, "goThere")
        })
    );
    assert_eq!(
        picked(Pick::Use(7), spot, "lever", 0),
        m(HirelingFromClient {
            spot,
            key: "lever".into(),
            ..order(7, "use")
        })
    );
    for (pick, what) in [(Pick::Attack(7), "attack"), (Pick::Cc(7), "cc")] {
        assert_eq!(
            picked(pick, [0.0; 3], "", -4),
            m(HirelingFromClient {
                target: -4,
                ..order(7, what)
            })
        );
    }
}

#[test]
fn the_bar_sits_right_of_its_frame_and_a_dead_hirelings_is_revive_alone() {
    let ctx = egui::Context::default();
    let frame = Rect::from_min_size(pos2(10.0, 50.0), vec2(150.0, 40.0));
    let mut alive = Vec::new();
    let mut dead = Vec::new();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        let painter = ui.painter().clone();
        alive = draw(&painter, frame, &wren());
        let fallen = BarView {
            revive_cost: 4500,
            ..wren()
        };
        dead = draw(&painter, frame, &fallen);
    });
    out.textures_delta.clear();
    let buttons: Vec<Button> = alive.iter().map(|b| b.1).collect();
    assert_eq!(
        buttons,
        [
            Button::Stop,
            Button::GoThere,
            Button::Use,
            Button::Attack,
            Button::Cc
        ]
    );
    assert!(
        alive
            .iter()
            .all(|b| b.0.left() > frame.right() && b.0.top() == frame.top())
    );
    assert!(alive.windows(2).all(|w| w[0].0.right() < w[1].0.left()));
    assert_eq!(dead.len(), 1);
    assert_eq!(dead[0].1, Button::Revive);
    assert!(dead[0].2.contains("45s"), "says what it costs: {}", dead[0].2);
}

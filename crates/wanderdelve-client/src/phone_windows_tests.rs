use std::cell::Cell;
use std::rc::Rc;

use egui::{Event, PointerButton, Pos2, Rect, TouchDeviceId, TouchId, TouchPhase};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::*;

/// A Pixel 4a 5G's, in points.
const SCREEN: egui::Vec2 = egui::vec2(851.0, 393.0);

fn phone<S: 'static>(
    state: S,
    mut show: impl FnMut(&egui::Context, &mut S) + 'static,
) -> Harness<'static, S> {
    let mut harness = Harness::builder()
        .with_size(SCREEN)
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            move |ui, state: &mut S| {
                crate::theme::install(ui.ctx());
                set(ui.ctx(), true);
                show(ui.ctx(), state);
            },
            state,
        );
    harness.run_steps(4);
    harness
}

/// A finger going down or up at `at`, as the phone tells egui.
fn touch<S>(harness: &mut Harness<'static, S>, phase: TouchPhase, at: Pos2) {
    harness.event(Event::Touch {
        device_id: TouchDeviceId(0),
        id: TouchId(1),
        phase,
        pos: at,
        force: None,
    });
    if phase == TouchPhase::Start {
        harness.event(Event::PointerMoved(at));
    }
    harness.event(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed: phase == TouchPhase::Start,
        modifiers: egui::Modifiers::NONE,
    });
    if phase == TouchPhase::End {
        harness.event(Event::PointerGone);
    }
    harness.step();
}

#[test]
fn a_held_finger_shows_a_tooltip_and_only_a_quick_tap_uses_what_its_on() {
    let used = Rc::new(Cell::new(0));
    let seen = used.clone();
    let mut harness = phone((), move |ctx, ()| {
        egui::Window::new("Things")
            .on_phone(ctx, Side::Middle)
            .show(ctx, |ui| {
                if ui.button("Potion").on_hover_text("Heals you").clicked() {
                    seen.set(seen.get() + 1);
                }
            });
    });
    let at = harness.get_by_label("Potion").rect().center();
    touch(&mut harness, TouchPhase::Start, at);
    harness.run_steps(6);
    assert!(harness.query_by_label("Heals you").is_none(), "not yet held");
    touch(&mut harness, TouchPhase::End, at);
    assert_eq!(used.get(), 1, "a quick tap uses it");

    harness.run_steps(60);
    touch(&mut harness, TouchPhase::Start, at);
    harness.run_steps(40);
    assert!(harness.query_by_label("Heals you").is_some(), "held");
    touch(&mut harness, TouchPhase::End, at);
    harness.run_steps(2);
    assert!(harness.query_by_label("Heals you").is_none(), "lifted");
    assert_eq!(used.get(), 1, "a hold doesn't use it");
}

#[test]
fn windows_keep_clear_of_the_controls_and_the_screens_edges() {
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)),
            ..Default::default()
        },
        |ui| {
            set(ui.ctx(), true);
            let layout = Layout::in_window(ui.ctx());
            let middle = part(ui.ctx(), Side::Middle);
            assert!(middle.left() > layout.stick_right());
            assert!(middle.right() < layout.registers_left());
            assert!(middle.width() > 520.0, "{middle:?}");
            let (left, right) = (part(ui.ctx(), Side::Left), part(ui.ctx(), Side::Right));
            assert!(left.right() < right.left());
            assert!(left.left() >= crate::touch::SIDE);
            assert!(right.right() <= SCREEN.x - crate::touch::SIDE);
            assert!(left.bottom() <= SCREEN.y - EDGE);
            assert!(part(ui.ctx(), Side::ByBars).right() < layout.slot(0, 0).left());
            let chat = layout.chat_button();
            for side in [Side::Middle, Side::Left, Side::Right, Side::ByBars] {
                let part = part(ui.ctx(), side);
                assert!(
                    !part.intersects(chat),
                    "{side:?} {part:?} under the chat button {chat:?}"
                );
            }
            assert!(right.top() > chat.bottom(), "the right one starts below it");
        },
    );
    out.textures_delta.clear();
}

#[test]
fn a_window_too_tall_for_a_phone_stays_on_it() {
    let harness = phone((), |ctx, ()| {
        let shown = egui::Window::new("Long")
            .default_pos([700.0, 300.0])
            .on_phone(ctx, Side::Middle)
            .show(ctx, |ui| {
                for k in 0..60 {
                    ui.label(format!("Line {k}"));
                }
            });
        let rect = shown.expect("it's open").response.rect;
        ctx.data_mut(|d| d.insert_temp(Id::unique("rect"), rect));
    });
    let rect: Rect = harness
        .ctx
        .data(|d| d.get_temp(Id::unique("rect")))
        .expect("it drew");
    let part = part(&harness.ctx, Side::Middle);
    assert!(part.expand(1.0).contains_rect(rect), "{rect:?} in {part:?}");
    assert!(rect.height() > 200.0, "{rect:?}");
}

#[test]
fn off_a_phone_nothing_changes() {
    let ctx = egui::Context::default();
    set(&ctx, false);
    let usual = InputOptions::default().max_click_duration;
    assert!(!on(&ctx));
    set(&ctx, true);
    assert_eq!(ctx.options(|o| o.input_options.max_click_duration), HOLD_SECS);
    set(&ctx, false);
    assert_eq!(ctx.options(|o| o.input_options.max_click_duration), usual);
    let delay = egui::style::Interaction::default().tooltip_delay;
    assert_eq!(ctx.global_style().interaction.tooltip_delay, delay);
}

#[test]
fn in_a_phones_bags_a_hold_only_reads_and_move_to_takes_the_next_place_tapped() {
    use crate::items_view::{ItemsWindows, Open, Wearer};
    use wanderdelve_protocol::messages::{ClientMessage, InventoryFromServer, ServerMessage, ShownItem};
    let mut inv = crate::items::Inventory::default();
    inv.hear(&ServerMessage::Inventory(InventoryFromServer {
        items: vec![ShownItem {
            at: "bag:0".into(),
            name: "Copper Ring".into(),
            slot: "finger".into(),
            sell_price: 40,
            count: 1,
            ..Default::default()
        }],
        gold: 0,
    }));
    let mut windows = ItemsWindows::default();
    windows.bags_open = true;
    let sent: Vec<ClientMessage> = Vec::new();
    let mut harness = phone((windows, sent), move |ctx, (windows, sent)| {
        let open = Open {
            shop: Some(5),
            mail: false,
        };
        sent.extend(windows.show(ctx, &inv, &Wearer::default(), 0, open));
    });
    let at = harness.get_by_label("Copper Ring").rect().center();
    touch(&mut harness, TouchPhase::Start, at);
    harness.run_steps(40);
    assert!(
        harness.query_all_by_label("Copper Ring").count() > 1,
        "a hold shows its tooltip"
    );
    touch(&mut harness, TouchPhase::End, at);
    assert!(harness.state().1.is_empty(), "a hold doesn't sell it");

    let ring = harness.get_by_label("Copper Ring").rect();
    harness.get_by_label("Copper Ring").click();
    harness.run_steps(40);
    // What you can do with it sits against the window's side, out of the bags' scrolling.
    let sell = harness.get_by_label_contains("Sell for").rect();
    assert!(
        sell.right() <= ring.left(),
        "{sell:?} isn't beside the bags at {ring:?}"
    );
    harness.get_by_label("Move to…").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Tap where it goes.").is_some());
    // The last, which shows however far the bags have scrolled.
    let empty = harness.get_all_by_label("Empty slot").count();
    harness.get_all_by_label("Empty slot").last().unwrap().click();
    harness.run_steps(3);
    let sent: Vec<_> = harness
        .state()
        .1
        .iter()
        .map(|m| serde_json::to_value(m).unwrap())
        .collect();
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(
        (&sent[0]["from"], &sent[0]["to"]),
        (&"bag:0".into(), &format!("bag:{empty}").into())
    );
    assert!(harness.query_by_label("Tap where it goes.").is_none());
}

#[test]
fn answers_sit_beside_whats_said_on_a_phone() {
    let harness = phone((), |ctx, ()| {
        egui::Window::new("Talk")
            .on_phone(ctx, Side::Middle)
            .show(ctx, |ui| {
                beside(
                    ui,
                    &mut (),
                    |ui, ()| {
                        ui.label("Well met. ".repeat(60));
                    },
                    |ui, ()| ui.button("Goodbye."),
                );
            });
    });
    let answer = harness.get_by_label("Goodbye.").rect();
    assert!(
        answer.left() > SCREEN.x / 2.0 && answer.top() < 100.0,
        "{answer:?}"
    );
}

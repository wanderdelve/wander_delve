//! The front screens on a phone held sideways.

use std::sync::Arc;

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use crate::App;
use crate::play_screen_tests::knight_world;
use crate::screen::Screen;
use crate::screens::join::JoinScreen;
use crate::screens::play::PlayScreen;
use crate::screens::start::Start;
use crate::testing::{Server, click, fresh, on_a_phone, wait_for, wait_until_shows};
use crate::touch::EDGE;

fn phone(screen: impl Screen + 'static, shared: crate::Shared) -> Harness<'static, App> {
    on_a_phone(Harness::builder(), screen, shared)
}

/// Checks the button `label` is all on the screen, clear of the back swipe, and big enough to
/// touch.
fn touchable(harness: &Harness<'_, App>, label: &str) {
    let rect = harness.get_by_role_and_label(Role::Button, label).rect();
    let screen = harness.ctx.content_rect();
    assert!(screen.contains_rect(rect), "{label} is at {rect:?} in {screen:?}");
    assert!(rect.left() >= screen.left() + EDGE, "{label} is at {rect:?}");
    assert!(rect.right() <= screen.right() - EDGE, "{label} is at {rect:?}");
    assert!(rect.height() >= 30.0, "{label} is {} tall", rect.height());
}

#[test]
fn start_shows_what_a_phone_can_do_at_full_size() {
    let (_dir, shared) = fresh();
    let mut harness = phone(Start::default(), shared);
    harness.run();
    assert_eq!(harness.ctx.zoom_factor(), 1.0);
    for label in ["Join", "Manage", "Options"] {
        touchable(&harness, label);
    }
    assert!(harness.query_by_label("Build").is_none());
    assert!(harness.query_by_label("Quit").is_none());
}

/// A screen that isn't laid out for a phone.
struct Roomy;

impl Screen for Roomy {
    fn title(&self) -> &str {
        "Roomy"
    }

    fn fits_a_phone(&self) -> bool {
        false
    }

    fn ui(&mut self, _: &mut egui::Ui, _: &mut crate::Shared) -> crate::Nav {
        crate::Nav::Stay
    }
}

#[test]
fn a_screen_not_laid_out_for_a_phone_shrinks_to_fit() {
    let (_dir, shared) = fresh();
    let mut harness = phone(Start::default(), shared);
    harness.run();
    harness.state_mut().open(Roomy);
    harness.run();
    assert!(harness.ctx.zoom_factor() < 0.7);
    click(&mut harness, "‹ Back");
    assert_eq!(harness.ctx.zoom_factor(), 1.0);
}

#[test]
fn options_has_no_keys_or_window_on_a_phone() {
    let (_dir, shared) = fresh();
    let mut harness = phone(Start::default(), shared);
    harness.run();
    click(&mut harness, "Options");
    touchable(&harness, "‹ Back");
    for label in ["Graphics", "Audio", "Interface", "Storage"] {
        touchable(&harness, label);
    }
    assert!(harness.query_by_label("Keybindings").is_none());
    click(&mut harness, "Graphics");
    assert!(harness.query_by_label("Resolution").is_none());
    click(&mut harness, "Interface");
    assert!(harness.query_by_label("Flick to cast").is_some());
    assert!(harness.query_by_label("Lock bars").is_none());
}

#[test]
fn play_fits_a_phone_with_enter_in_reach() {
    let worlds = knight_world();
    worlds.names.lock().unwrap().insert("ember".into(), "Nev".into());
    let (_dir, mut shared) = fresh();
    shared.worlds = Arc::new(worlds);
    let mut harness = phone(PlayScreen::default(), shared);
    wait_for(&mut harness, "Emberwake");
    click(&mut harness, "Emberwake");
    wait_for(&mut harness, "Knight · Praesidium · level 24");
    for label in [
        "Get a World…",
        "Knight · Praesidium · level 24",
        "New character",
        "Enter",
    ] {
        touchable(&harness, label);
    }
    assert!(harness.query_by_label("Look again").is_none());
}

#[test]
fn what_you_type_in_slides_over_the_keyboard_and_back() {
    let server = Server::at_sea();
    let (_dir, mut shared) = fresh();
    shared.server = Some(server.addr.clone());
    let mut harness = phone(JoinScreen::default(), shared);
    touchable(&harness, "Add server");
    touchable(&harness, "Connect to address");
    wait_until_shows(&mut harness, "Password");
    harness
        .get_all_by_role(Role::TextInput)
        .next()
        .expect("there's a field for your name")
        .focus();
    // It asks the server how it is for as long as it shows, so it's never still.
    harness.run_steps(10);
    let shown = |h: &Harness<'_, App>| {
        let id = h.ctx.memory(|m| m.focused()).expect("it's being typed in");
        let field = h.ctx.read_response(id).unwrap();
        let moved = h
            .ctx
            .layer_transform_to_global(field.layer_id)
            .unwrap_or_default();
        (field.rect, moved * field.rect)
    };
    let (at, seen) = shown(&harness);
    assert_eq!(at, seen, "with no keyboard nothing moves");

    // As much as a keyboard leaves of a small phone held sideways.
    let top = harness.ctx.content_rect().height() * 0.28;
    assert!(at.bottom() > top, "it's where the keyboard goes");
    harness.state_mut().shared_mut().keyboard_top = Some(top * harness.ctx.pixels_per_point());
    harness.run_steps(10);
    let (_, seen) = shown(&harness);
    assert!(seen.top() >= 0.0 && seen.bottom() <= top, "it's at {seen:?}");

    harness.state_mut().shared_mut().keyboard_top = None;
    harness.run_steps(10);
    let (at, seen) = shown(&harness);
    assert_eq!(at, seen, "it's back");
}

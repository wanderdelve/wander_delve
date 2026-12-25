use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use wanderdelve_render::Settings;

use crate::options::Quality;
use crate::screens::start::Start;
use crate::testing::{self, click};
use crate::{App, Folders, Options, Shared};

fn harness(dir: &tempfile::TempDir) -> Harness<'static, App> {
    let folders = Folders::at(dir.path());
    folders.create().unwrap();
    let shared = Shared::new(folders, Options::default());
    let mut harness = testing::harness(App::new(Start::default(), shared));
    click(&mut harness, "Options");
    harness
}

fn saved(dir: &tempfile::TempDir) -> Options {
    let loaded = Options::load(&dir.path().join("options.toml"));
    assert_eq!(loaded.problem, None);
    loaded.options
}

#[test]
fn a_change_saves_to_the_options_file() {
    let dir = tempfile::tempdir().unwrap();
    let mut harness = harness(&dir);
    assert_eq!(harness.state().titles(), ["WanderDelve", "Options"]);

    harness.get_by_label("Low").click();
    harness.run();
    assert_eq!(harness.state().shared().options.graphics.quality, Quality::Low);
    assert_eq!(saved(&dir).graphics.quality, Quality::Low);
    // Picking a quality sets what's drawn to its settings.
    assert_eq!(saved(&dir).graphics.detail, Settings::LOW);
}

#[test]
fn what_a_quality_draws_can_be_changed_after_picking_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut harness = harness(&dir);
    click(&mut harness, "Sight distance");
    click(&mut harness, "2500 ft");
    let graphics = saved(&dir).graphics;
    assert_eq!(graphics.quality, Quality::High);
    assert_eq!(
        graphics.detail,
        Settings {
            sight_ft: 2500.0,
            ..Settings::HIGH
        }
    );
}

#[test]
fn characters_drawn_faceted_stay_so_whatever_quality_is_picked() {
    let dir = tempfile::tempdir().unwrap();
    let mut harness = harness(&dir);
    assert!(
        !saved_or_default(&dir).graphics.detail.faceted,
        "smoothed at first"
    );
    click(&mut harness, "Faceted characters");
    assert!(saved(&dir).graphics.detail.faceted);
    click(&mut harness, "Low");
    assert_eq!(
        saved(&dir).graphics.detail,
        Settings {
            faceted: true,
            ..Settings::LOW
        }
    );
}

/// The options saved, or the defaults where none are yet.
fn saved_or_default(dir: &tempfile::TempDir) -> Options {
    if dir.path().join("options.toml").exists() {
        saved(dir)
    } else {
        Options::default()
    }
}

#[test]
fn a_key_is_rebound_by_pressing_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut harness = harness(&dir);
    harness.get_by_label("Keybindings").click();
    harness.run();

    harness.get_by_label("W").click();
    harness.run();
    assert!(harness.query_by_label("Press a key…").is_some());
    harness.key_press(egui::Key::F);
    harness.run();
    assert_eq!(harness.state().shared().options.keys.key_of("forward"), "KeyF");
    assert_eq!(saved(&dir).keys.key_of("forward"), "KeyF");

    // Taking the backpack's key leaves it with none, and says so.
    harness.get_by_label("F").click();
    harness.run();
    harness.key_press(egui::Key::B);
    harness.run();
    assert_eq!(saved(&dir).keys.key_of("bags"), "");
    assert!(
        harness
            .query_by_label("B was Backpack's key, so Backpack has none now.")
            .is_some()
    );

    harness.get_by_label("Reset all to defaults").click();
    harness.run();
    assert!(saved(&dir).keys.changes().is_empty());
}

#[test]
fn a_modifier_waits_for_the_key_held_with_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut harness = harness(&dir);
    harness.get_by_label("Keybindings").click();
    harness.run();
    harness.get_by_label("Space").click();
    harness.run();

    harness.key_down_modifiers(egui::Modifiers::SHIFT, egui::Key::ShiftLeft);
    harness.run();
    assert!(harness.query_by_label("Press a key…").is_some());
    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Num1);
    harness.run();
    assert_eq!(saved(&dir).keys.key_of("jump"), "Shift+Digit1");
}

#[test]
fn escape_while_waiting_for_a_key_stops_waiting_and_stays() {
    let dir = tempfile::tempdir().unwrap();
    let mut harness = harness(&dir);
    harness.get_by_label("Keybindings").click();
    harness.run();
    harness.get_by_label("Space").click();
    harness.run();

    harness.key_press(egui::Key::Escape);
    harness.run();
    assert_eq!(harness.state().titles(), ["WanderDelve", "Options"]);
    assert_eq!(harness.state().shared().options.keys.key_of("jump"), "Space");
    assert!(harness.query_by_label("Press a key…").is_none());

    harness.key_press(egui::Key::Escape);
    harness.run();
    assert_eq!(harness.state().titles(), ["WanderDelve"]);
}

#[test]
fn the_frames_and_party_grid_are_interface_options() {
    let dir = tempfile::tempdir().unwrap();
    let mut harness = harness(&dir);
    assert_eq!(
        harness.state().shared().options.interface,
        crate::options::Interface::default()
    );
    click(&mut harness, "Interface");
    for label in [
        "Minimal frames",
        "Party grid",
        "Grid in a column",
        "Hide party frames",
        "Lock bars",
        "Pause on leaving the window",
        "Frame rate and Measure",
    ] {
        harness
            .get_by_role_and_label(egui::accesskit::Role::CheckBox, label)
            .click();
        harness.run();
    }
    let interface = saved(&dir).interface;
    assert!(interface.minimal_frames && interface.grid_frames);
    assert!(interface.grid_vertical && interface.hide_party_frames);
    assert!(interface.lock_bars && !interface.pause_on_leaving);
    assert!(interface.readout);
}

#[test]
fn camera_drag_speed_shows_in_phone_mode() {
    let dir = tempfile::tempdir().unwrap();
    let mut harness = harness(&dir);
    click(&mut harness, "Interface");
    assert!(harness.query_by_label("Camera drag speed").is_none());
    harness
        .get_by_role_and_label(egui::accesskit::Role::CheckBox, "Phone mode")
        .click();
    harness.run();
    assert!(harness.query_all_by_label("Camera drag speed").count() > 0);
    assert_eq!(harness.state().shared().options.interface.drag_speed, 1.0);
}

#[test]
fn flicking_the_party_grid_is_a_phone_option_off_till_you_pick_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut harness = harness(&dir);
    click(&mut harness, "Interface");
    assert!(harness.query_by_label("Flick to cast").is_none());
    for label in ["Phone mode", "Flick to cast"] {
        assert!(!saved(&dir).interface.grid_flicks);
        harness
            .get_by_role_and_label(egui::accesskit::Role::CheckBox, label)
            .click();
        harness.run();
    }
    assert!(saved(&dir).interface.grid_flicks);
}

#[test]
fn storage_shows_the_derived_data_cache_and_clears_it() {
    let dir = tempfile::tempdir().unwrap();
    let cache = crate::manage::cache_in(dir.path());
    let kind = wanderdelve_ground::derived::PLATE_MESH;
    cache.put("abc", kind, "main_0_0", &vec![7u8; 3 << 20]).unwrap();
    let mut harness = harness(&dir);
    click(&mut harness, "Storage");
    assert!(harness.query_by_label("3.0 MB").is_some());
    click(&mut harness, "Clear cache");
    assert!(harness.query_by_label("0.0 MB").is_some());
    assert!(cache.get::<Vec<u8>>("abc", kind, "main_0_0").is_none());
}

#[test]
fn a_volume_mutes_and_keeps_its_level() {
    let dir = tempfile::tempdir().unwrap();
    let mut harness = harness(&dir);
    harness.get_by_label("Audio").click();
    harness.run();
    harness.get_all_by_label("Mute").nth(1).unwrap().click();
    harness.run();
    let audio = saved(&dir).audio;
    assert!(audio.music_muted && !audio.master_muted);
    assert_eq!(audio.music, 60, "it keeps its level");
}

#[test]
fn picking_phone_quality_turns_off_what_a_phone_cant_draw_and_each_can_be_turned_back_on() {
    let dir = tempfile::tempdir().unwrap();
    let mut harness = harness(&dir);
    click(&mut harness, "Phone");
    assert_eq!(saved(&dir).graphics.detail, Settings::PHONE);
    click(&mut harness, "Lamp and fire light");
    let detail = saved(&dir).graphics.detail;
    assert!(detail.placed_lights);
    assert!(detail.baked_ground, "the rest stay as they were");
}

#[test]
fn a_window_too_short_for_the_graphics_options_scrolls_to_the_last() {
    let dir = tempfile::tempdir().unwrap();
    let folders = Folders::at(dir.path());
    folders.create().unwrap();
    let shared = Shared::new(folders, Options::default());
    let builder = Harness::builder().with_size(egui::vec2(1000.0, 400.0));
    let mut harness = testing::harness_from(builder, App::new(Start::default(), shared));
    click(&mut harness, "Options");
    let before = harness.get_by_label("Frame rate cap").rect();
    harness.get_by_label("Frame rate cap").scroll_to_me();
    harness.run_steps(30);
    let cap = harness.get_by_label("Frame rate cap").rect();
    let screen = harness.ctx.content_rect();
    assert!(cap.bottom() <= screen.bottom(), "{before:?} {cap:?} {screen:?}");
}

#[test]
fn phone_mode_can_be_turned_on_on_a_desktop() {
    let dir = tempfile::tempdir().unwrap();
    let mut harness = harness(&dir);
    harness.get_by_label("Interface").click();
    harness.run();
    click(&mut harness, "Phone mode");
    assert!(saved(&dir).interface.phone);
    assert!(saved(&dir).interface.phone_mode());
}

#[test]
fn gameplay_keeps_walk_to_a_click_and_auto_loot() {
    let dir = tempfile::tempdir().unwrap();
    let mut harness = harness(&dir);
    let gameplay = &harness.state().shared().options.gameplay;
    assert!(!gameplay.walk_to_click && gameplay.auto_loot);
    click(&mut harness, "Gameplay");
    for label in ["Walk to a click", "Auto-loot"] {
        harness
            .get_by_role_and_label(egui::accesskit::Role::CheckBox, label)
            .click();
        harness.run();
    }
    let gameplay = saved(&dir).gameplay;
    assert!(gameplay.walk_to_click && !gameplay.auto_loot);
}

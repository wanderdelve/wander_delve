use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, HarnessBuilder};
use serde_json::{Value, json};
use wanderdelve_edit::Editing;
use wanderdelve_source::Package;

use super::*;
use crate::Shared;
use crate::folders::Folders;
use crate::screens::edit::caves::tests::{Window, press, window};

/// The caves tests' Land looked straight down on, with zone "vale" over it, hubs Mill, Ford and
/// Camp on its flat, and `more` on it.
pub(super) fn vale(
    builder: HarnessBuilder<(EditScreen, Shared)>,
    more: &[(&str, Value)],
) -> (tempfile::TempDir, Window) {
    let (dir, mut h) = window(builder);
    let hills = dir.path().join("hills");
    let mut package = Package::read(&hills).unwrap();
    let guide = json!({"name": "Guide"});
    package
        .records
        .insert("npcs", "guide", guide.as_object().unwrap().clone())
        .unwrap();
    let land = package.lands.get_mut("main").unwrap();
    let outline = json!([[600, 700], [840, 700], [840, 900], [600, 900]]);
    let mut records = vec![
        ("zones", json!({"id": "vale", "name": "Vale", "points": outline})),
        (
            "hubs",
            json!({"id": "mill", "name": "Mill", "type": "town", "at": [670, 840], "levels": [1, 3], "reach": 30}),
        ),
        (
            "hubs",
            json!({"id": "ford", "name": "Ford", "type": "town", "at": [720, 790]}),
        ),
        (
            "hubs",
            json!({"id": "camp", "name": "Camp", "type": "town", "at": [775, 830]}),
        ),
    ];
    records.extend(more.iter().cloned());
    for (kind, r) in records {
        let id = r["id"].as_str().unwrap().to_string();
        // A force is kept under its zone.
        let (kind, id) = match kind.split_once('/') {
            Some((zone, kind)) => (kind, format!("{zone}/{id}")),
            None => (kind, id),
        };
        land.records
            .insert(kind, &id, r.as_object().unwrap().clone())
            .unwrap();
    }
    package.write(&hills).unwrap();
    let mut editing = Editing::open(&hills, None).unwrap();
    // The packages it needs, where the app looks for them.
    let folders = Folders::at(dir.path().join("home"));
    std::fs::create_dir(dir.path().join("home")).unwrap();
    std::fs::rename(dir.path().join("installed"), folders.packages()).unwrap();
    editing.read_biomes(&[folders.packages()]).unwrap();
    h.state_mut().0 = EditScreen::of(editing);
    h.state_mut().1.folders = folders;
    h.run_ok();
    let fly = h.state_mut().0.fly.as_mut().unwrap();
    (fly.at, fly.heading, fly.tilt) = (glam::Vec3::new(715.0, 210.0, 805.0), 0.0, -89.0);
    h.run_ok();
    (dir, h)
}

pub(super) fn editing(h: &mut Window) -> &mut Editing {
    h.state_mut().0.editing.as_mut().unwrap()
}

/// Where the flat at `p` shows.
pub(super) fn shows(h: &Window, p: [f64; 2]) -> egui::Pos2 {
    let screen = &h.state().0;
    let rect = screen.view_rect.unwrap();
    let camera = screen.fly.as_ref().unwrap().camera(rect.width() / rect.height());
    let view = Seen::of(&camera, rect, screen.editing.as_ref().unwrap());
    view.spot(p).unwrap()
}

fn button(h: &mut Window, pos: egui::Pos2, pressed: bool) {
    h.event(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_ok();
}

/// Drags over the flat through `points`, or clicks it at the only one.
pub(super) fn drag(h: &mut Window, points: &[[f64; 2]]) {
    let spots: Vec<_> = points.iter().map(|&p| shows(h, p)).collect();
    h.event(egui::Event::PointerMoved(spots[0]));
    h.run_ok();
    button(h, spots[0], true);
    for &to in &spots[1..] {
        h.event(egui::Event::PointerMoved(to));
        h.run_ok();
    }
    button(h, *spots.last().unwrap(), false);
}

/// Moves the pointer to `p`, with the button as it is.
pub(super) fn hover(h: &mut Window, p: [f64; 2]) {
    let at = shows(h, p);
    h.event(egui::Event::PointerMoved(at));
    h.run_ok();
}

/// Presses at `p` and keeps holding.
pub(super) fn hold(h: &mut Window, p: [f64; 2]) {
    hover(h, p);
    let at = shows(h, p);
    button(h, at, true);
}

pub(super) fn let_go(h: &mut Window, p: [f64; 2]) {
    let at = shows(h, p);
    button(h, at, false);
}

/// Presses and lets go at `p` within one frame.
pub(super) fn tap(h: &mut Window, p: [f64; 2]) {
    hover(h, p);
    let pos = shows(h, p);
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    h.run_ok();
}

pub(super) fn click(h: &mut Window, p: [f64; 2]) {
    drag(h, &[p]);
}

/// Types `text` in place of what's in the field called `label`, and leaves it.
pub(super) fn fill(h: &mut Window, label: &str, text: &str) {
    h.get_by_label(label).focus();
    h.run_ok();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_ok();
    h.get_by_label(label).type_text(text);
    h.run_ok();
    h.key_press(egui::Key::Tab);
    h.run_ok();
}

pub(super) fn key(h: &mut Window, key: egui::Key) {
    h.key_press(key);
    h.run_ok();
}

#[test]
fn the_tools_share_a_zone_and_say_so_where_theres_none() {
    let (_dir, mut h) = window(Harness::builder());
    press(&mut h, "Adventure path");
    let none = "Draw a zone with the Zones tool, then plan it here.";
    assert!(h.query_by_label(none).is_some());
    h.run_ok();

    let other = json!({"id": "far", "name": "Far", "points": [[100, 100], [300, 100], [300, 300]]});
    let (_dir, mut h) = vale(Harness::builder(), &[("zones", other)]);
    press(&mut h, "Adventure path");
    assert_eq!(
        h.state().0.planning.zone.as_deref(),
        Some("vale"),
        "the one under you"
    );
    click(&mut h, [670.0, 840.0]);
    assert!(h.state().0.planning.path.hub.is_some());
    h.get_by_label("Zone").click();
    h.run_ok();
    press(&mut h, "Far");
    let planning = &h.state().0.planning;
    assert_eq!(
        (planning.zone.as_deref(), &planning.path.hub),
        (Some("far"), &None)
    );
    press(&mut h, "Look over it");
    let at = h.state().0.fly.unwrap().at;
    assert!(at.x > 100.0 && at.x < 300.0, "{at}");
}

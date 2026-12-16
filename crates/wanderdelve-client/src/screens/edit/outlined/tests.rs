use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use wanderdelve_edit::Editing;
use wanderdelve_source::Package;

use super::*;
use crate::screens::edit::caves::tests::{Window, click_at, picture, press, window};

/// Outlines on the flat before the camera: a yard, and a smaller one within it.
const YARD: [[f64; 2]; 4] = [[745.0, 780.0], [785.0, 780.0], [785.0, 820.0], [745.0, 820.0]];
const WITHIN: [[f64; 2]; 3] = [[755.0, 790.0], [775.0, 790.0], [775.0, 810.0]];

/// Clicks the flat at (x, z).
fn click_flat(h: &mut Window, [x, z]: [f64; 2]) {
    click_at(h, [x, 10.0, z]);
}

/// Draws and keeps an outline round `points`.
fn draw(h: &mut Window, points: &[[f64; 2]]) {
    press(h, "Draw outline");
    for &p in points {
        click_flat(h, p);
    }
    press(h, "Keep outline (Enter)");
}

fn key(h: &mut Window, key: Key) {
    h.key_press(key);
    h.run_ok();
}

fn editing(h: &mut Window) -> &mut Editing {
    h.state_mut().0.editing.as_mut().unwrap()
}

/// How far `at` is from `to`, the further of x and z.
fn off(at: [f64; 2], to: [f64; 2]) -> f64 {
    (at[0] - to[0]).abs().max((at[1] - to[1]).abs())
}

#[test]
fn areas_are_drawn_noted_picked_one_under_another_reshaped_and_removed() {
    let (_dir, mut h) = window(Harness::builder());
    press(&mut h, "Areas");
    assert!(h.query_by_label("No areas yet").is_some());
    draw(&mut h, &YARD);
    let yard = editing(&mut h).areas().remove(0);
    assert!(
        yard.points.iter().zip(YARD).all(|(&p, q)| off(p, q) < 0.5),
        "{yard:?}"
    );
    assert_eq!(h.state().0.areas.picked.as_ref(), Some(&yard.id));
    assert!(h.query_by_label("Nothing names it yet").is_some());

    h.get_by_label("Notes").click();
    h.run_ok();
    h.get_by_label("Notes").type_text("Where the wolves den");
    key(&mut h, Key::Tab);
    let notes = editing(&mut h).area(&yard.id).unwrap().notes;
    assert_eq!(notes.as_deref(), Some("Where the wolves den"));

    // One within it's picked first, then the one under it, then the first again.
    draw(&mut h, &WITHIN);
    let within = h.state().0.areas.picked.clone().unwrap();
    key(&mut h, Key::Escape);
    assert!(h.state().0.areas.picked.is_none());
    for id in [&within, &yard.id, &within] {
        click_flat(&mut h, [770.0, 795.0]);
        assert_eq!(h.state().0.areas.picked.as_ref(), Some(id));
    }

    // Escape leaves one being reshaped as it was; an edge takes a corner more.
    press(&mut h, "Reshape");
    key(&mut h, Key::Escape);
    assert!(h.state().0.areas.drawing.is_none());
    press(&mut h, "Reshape");
    click_flat(&mut h, [765.0, 790.0]);
    key(&mut h, Key::Enter);
    assert_eq!(editing(&mut h).area(&within).unwrap().points.len(), 4);

    key(&mut h, Key::Delete);
    assert_eq!(editing(&mut h).areas().len(), 1);
    press(&mut h, "Undo (Ctrl+Z)");
    assert_eq!(editing(&mut h).areas().len(), 2);
}

#[test]
fn notes_are_kept_when_a_click_on_the_land_picks_another() {
    let (_dir, mut h) = window(Harness::builder());
    press(&mut h, "Areas");
    draw(&mut h, &YARD);
    let yard = h.state().0.areas.picked.clone().unwrap();
    h.get_by_label("Notes").click();
    h.run_ok();
    h.get_by_label("Notes").type_text("Where the wolves den");
    h.run_ok();
    click_flat(&mut h, [770.0, 770.0]);
    assert!(h.state().0.areas.picked.is_none());
    let notes = editing(&mut h).area(&yard).unwrap().notes;
    assert_eq!(notes.as_deref(), Some("Where the wolves den"));
}

#[test]
fn an_area_something_names_says_so_and_asks_before_its_removed() {
    let (dir, mut h) = window(Harness::builder());
    press(&mut h, "Areas");
    draw(&mut h, &YARD);
    let id = h.state().0.areas.picked.clone().unwrap();
    let serde_json::Value::Object(quest) = json!({"id": "wolves", "objectives": [{"area": id}]}) else {
        unreachable!("an object")
    };
    editing(&mut h).save().unwrap();
    let hills = dir.path().join("hills");
    let mut package = Package::read(&hills).unwrap();
    let land = package.lands.get_mut("main").unwrap();
    land.records.insert("quests", "wolves", quest).unwrap();
    package.write(&hills).unwrap();
    let fly = h.state().0.fly;
    h.state_mut().0 = EditScreen::of(Editing::open(&hills, None).unwrap());
    h.state_mut().0.fly = fly;
    h.run_ok();
    press(&mut h, "Areas");
    click_flat(&mut h, [765.0, 800.0]);
    assert!(h.query_by_label("· quest wolves").is_some());

    press(&mut h, "Remove (Delete)");
    let why = "These name it, and would point at nothing: quest wolves.";
    assert!(h.query_by_label(why).is_some());
    press(&mut h, "Cancel");
    assert_eq!(editing(&mut h).areas().len(), 1);
    key(&mut h, Key::Delete);
    press(&mut h, "Remove it anyway");
    assert!(editing(&mut h).areas().is_empty());
}

#[test]
fn an_outline_refused_stays_to_put_right() {
    let (_dir, mut h) = window(Harness::builder());
    press(&mut h, "Areas");
    draw(&mut h, &[YARD[0], YARD[2], YARD[1], YARD[3]]);
    assert!(
        h.state()
            .0
            .problem
            .as_ref()
            .unwrap()
            .contains("edges not crossing")
    );
    assert!(editing(&mut h).areas().is_empty());
    key(&mut h, Key::Escape);
    let (polygon, _) = h.state().0.areas.drawing.as_ref().unwrap();
    assert_eq!(polygon.points.len(), 3, "its last corner taken back");
    press(&mut h, "Cancel");
    assert!(h.state().0.areas.drawing.is_none());
}

#[test]
fn worn_ground_is_drawn_in_a_surface_changed_frayed_and_removed() {
    let (_dir, mut h) = window(Harness::builder());
    press(&mut h, "Roads");
    press(&mut h, "Worn ground");
    assert!(h.query_by_label("No worn ground yet").is_some());
    h.get_by_label("Draw it in").click();
    h.run_ok();
    press(&mut h, "Cobbles");
    draw(&mut h, &YARD);
    let w = editing(&mut h).worn().remove(0);
    assert_eq!((w.surface.as_str(), w.outline.len()), ("cobbles", 4));
    let cells = editing(&mut h).terrain().tile_road(1, 1);
    assert!(cells.is_some(), "the ground's worn at once");

    press(&mut h, "Trodden grass");
    assert_eq!(editing(&mut h).worn()[0].surface, "trodden");
    h.get_by_role_and_label(egui::accesskit::Role::Slider, "Its edge wanders (ft)")
        .focus();
    h.run_ok();
    key(&mut h, Key::ArrowRight);
    let frayed = editing(&mut h).worn()[0].rest["fray"].as_f64().unwrap();
    assert!(frayed > FRAY_FT && frayed <= FRAY_MAX_FT, "{frayed}");
    press(&mut h, "Undo (Ctrl+Z)");
    assert!(editing(&mut h).worn()[0].rest.is_empty());

    // What's drawn within goes over it, till it's put on top.
    assert!(h.query_by_label("Put on top").is_none());
    draw(&mut h, &WITHIN);
    let within = h.state().0.wearing.picked.clone().unwrap();
    assert!(h.query_by_label("Put on top").is_none());
    click_flat(&mut h, [750.0, 785.0]);
    press(&mut h, "Put on top");
    let on_top = h.state().0.wearing.picked.clone().unwrap();
    assert!(on_top > within);
    assert_eq!(editing(&mut h).worn_ground(&on_top).unwrap().surface, "trodden");

    press(&mut h, "Remove (Delete)");
    assert_eq!(editing(&mut h).worn().len(), 1);
    assert!(h.state().0.wearing.picked.is_none());
}

#[test]
fn what_names_an_area_is_said_in_words() {
    assert_eq!(user_name("spawns/innkeeper"), "mob or NPC innkeeper");
    assert_eq!(user_name("spawn-areas/den"), "spawn area den");
    assert_eq!(user_name("factions/guards"), "faction guards");
    assert_eq!(user_name("far/quests/wolves"), "quest wolves on far");
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_areas_and_worn_ground() {
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let (_dir, mut h) = window(Harness::builder());
    press(&mut h, "Areas");
    draw(&mut h, &YARD);
    draw(&mut h, &WITHIN);
    picture(&mut h, &gpu, "editor-areas.png");
    press(&mut h, "Roads");
    press(&mut h, "Worn ground");
    draw(&mut h, &YARD);
    key(&mut h, Key::Escape);
    h.get_by_label("Draw it in").click();
    h.run_ok();
    press(&mut h, "Cobbles");
    draw(&mut h, &WITHIN);
    picture(&mut h, &gpu, "editor-worn.png");
}

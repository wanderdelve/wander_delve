use serde_json::json;
use wanderdelve_edit::Editing;
use wanderdelve_source::Package;

use super::*;
use crate::screens::edit::EditScreen;
use crate::screens::edit::caves::tests::{Window, click_at, press, window};
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, HarnessBuilder};

/// The caves tests' Land, flat west of x 800 and a steep hill east of it, with zone "vale" over it,
/// level 1 to 5, a hub in it with no levels, a wolf too high for it, and a shark on dry ground.
fn vale(builder: HarnessBuilder<(EditScreen, crate::Shared)>) -> (tempfile::TempDir, Window) {
    let (dir, mut h) = window(builder);
    let hills = dir.path().join("hills");
    let mut package = Package::read(&hills).unwrap();
    let fields = |v: serde_json::Value| v.as_object().unwrap().clone();
    for (id, r) in [
        ("wolf", json!({"name": "Wolf"})),
        ("shark", json!({"name": "Shark", "water": "aquatic"})),
    ] {
        package.records.insert("creatures", id, fields(r)).unwrap();
    }
    let land = package.lands.get_mut("main").unwrap();
    let outline = json!([[100, 100], [2000, 100], [2000, 2000], [100, 2000]]);
    for (kind, id, r) in [
        (
            "zones",
            "vale",
            json!({"id": "vale", "name": "Vale", "points": outline, "levels": [1, 5]}),
        ),
        (
            "hubs",
            "mill",
            json!({"id": "mill", "name": "Mill", "at": [760, 840]}),
        ),
        (
            "spawns",
            "w1",
            json!({"id": "w1", "creature": "wolf", "at": [740, null, 780], "levels": [20, 20]}),
        ),
        (
            "spawns",
            "s1",
            json!({"id": "s1", "creature": "shark", "at": [750, null, 800], "levels": [3, 3]}),
        ),
    ] {
        land.records.insert(kind, id, fields(r)).unwrap();
    }
    package.write(&hills).unwrap();
    let mut editing = Editing::open(&hills, None).unwrap();
    editing.read_biomes(&[dir.path().join("installed")]).unwrap();
    let fly = h.state().0.fly;
    h.state_mut().0 = EditScreen::of(editing);
    h.run_ok();
    h.state_mut().0.fly = fly;
    h.run_ok();
    (dir, h)
}

/// Runs frames till `done`, for work on another thread.
fn wait(h: &mut Window, what: &str, done: impl Fn(&EditScreen) -> bool) {
    for _ in 0..400 {
        if done(&h.state().0) {
            h.run_ok();
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.step();
    }
    panic!("never {what}: {}", h.state().0.ways.says());
}

fn ready(h: &mut Window) {
    wait(h, "checked", |s| {
        let edits = s.editing.as_ref().unwrap().edits();
        s.ready.found.is_for(&edits)
    });
}

#[test]
fn the_button_counts_what_isnt_ready_lists_it_and_goes_there() {
    let (_dir, mut h) = vale(Harness::builder());
    ready(&mut h);
    // The shark's on dry ground, and the zone has no locations.
    press(&mut h, "2 not ready");
    let Some(Ok(found)) = h.state().0.ready.found.have() else {
        panic!("not checked");
    };
    let kinds: Vec<_> = found.iter().map(|f| f.kind).collect();
    assert_eq!(kinds, ["unit", "zone"]);
    let shark = super::super::ready::said(&found[0]);
    let before = h.state().0.fly.unwrap().at;
    press(&mut h, &shark);
    assert_ne!(h.state().0.fly.unwrap().at, before);
    // Taking the shark away leaves one.
    let editing = h.state_mut().0.editing.as_mut().unwrap();
    editing.remove_units(&["s1".to_string()]).unwrap();
    editing.end_stroke();
    ready(&mut h);
    assert!(h.query_by_label("1 not ready").is_some());
}

#[test]
fn a_zones_review_says_whats_wrong_by_check_and_keeps_up_with_changes() {
    let (_dir, mut h) = vale(Harness::builder());
    press(&mut h, "Review");
    wait(&mut h, "reviewed", |s| s.reviewing.zone_check().is_some());
    assert_eq!(h.state().0.reviewing.zone.as_deref(), Some("vale"));
    assert!(h.query_by_label("Hubs: 1 to fix").is_some());
    assert!(h.state().0.reviewing.hides_marks());
    press(&mut h, "Mob levels (1)");
    let before = h.state().0.fly.unwrap().at;
    press(&mut h, "Go to");
    assert_ne!(h.state().0.fly.unwrap().at, before);
    let editing = h.state_mut().0.editing.as_mut().unwrap();
    editing.remove_units(&["w1".to_string()]).unwrap();
    editing.end_stroke();
    wait(&mut h, "reviewed again", |s| {
        s.reviewing.zone_check().is_some_and(|z| z.mobs.len() == 1)
    });
    assert!(h.query_by_label("Mob levels: nothing to fix").is_some());
    press(&mut h, "Water");
    assert!(h.query_by_label("Water: nothing to fix").is_some());
    press(&mut h, "Paths");
    assert!(!h.state().0.reviewing.hides_marks());
    press(&mut h, "Traps…");
    assert!(h.query_by_label("Check zone").is_some());
}

#[test]
fn professions_are_worked_out_on_a_click_and_say_when_theyre_old() {
    let (_dir, mut h) = vale(Harness::builder());
    press(&mut h, "Review");
    wait(&mut h, "reviewed", |s| s.reviewing.zone_check().is_some());
    press(&mut h, "Professions");
    press(&mut h, "Work out professions");
    wait(&mut h, "worked out", |s| s.reviewing.skilling.is_some());
    let (_, done) = h.state().0.reviewing.skilling.as_ref().unwrap();
    assert!(done.is_ok(), "{done:?}");
    assert!(h.query_by_label("Work out professions").is_none());
    let editing = h.state_mut().0.editing.as_mut().unwrap();
    editing.remove_units(&["w1".to_string()]).unwrap();
    editing.end_stroke();
    h.run_ok();
    assert!(
        h.query_by_label("The Land's changed since this was worked out.")
            .is_some()
    );
}

#[test]
fn two_clicks_find_a_way_and_a_third_starts_again() {
    let (_dir, mut h) = window(Harness::builder());
    press(&mut h, "Review");
    press(&mut h, "Find a way");
    h.state_mut().0.ways.miles = 0.25;
    assert!(h.query_by_label("Click where to start.").is_some());
    click_at(&mut h, [740.0, 10.0, 800.0]);
    assert!(h.query_by_label("Click where to go.").is_some());
    click_at(&mut h, [780.0, 10.0, 830.0]);
    wait(&mut h, "found", |s| s.ways.says().contains("on the way"));
    assert!(!h.state().0.shapes.lock().unwrap().is_empty());
    // Up the steep hillside there's none.
    click_at(&mut h, [740.0, 10.0, 800.0]);
    click_at(&mut h, [804.0, 25.0, 800.0]);
    wait(&mut h, "given up", |s| s.ways.says().starts_with("No way within"));
    h.key_press(egui::Key::Escape);
    h.run_ok();
    assert!(h.query_by_label("Click where to start.").is_some());
}

#[test]
fn a_drag_measures_a_line_or_a_circle() {
    let (_dir, mut h) = window(Harness::builder());
    press(&mut h, "Review");
    press(&mut h, "Measure");
    click_at(&mut h, [740.0, 10.0, 800.0]);
    let laid = h.state().0.measuring.laid.unwrap();
    assert!((laid[0][0] - 740.0).abs() < 1.0, "{laid:?}");
    h.state_mut().0.measuring.laid = Some([[740.0, 800.0], [740.0, 1000.0]]);
    h.run_ok();
    assert!(h.query_by_label("200 ft · 0.04 mi").is_some());
    press(&mut h, "Circle");
    assert!(h.query_by_label_contains("acres").is_some());
    h.key_press(egui::Key::Escape);
    h.run_ok();
    assert!(h.state().0.measuring.laid.is_none());
}

#[test]
fn walking_about_is_at_eye_height_as_fast_as_play_till_you_stop() {
    let (_dir, mut h) = window(Harness::builder());
    press(&mut h, "Walk about");
    let start = h.state().0.fly.unwrap();
    assert!((start.at.y - 15.5).abs() < 0.01, "{:?}", start.at);
    h.key_down(egui::Key::W);
    h.run_steps(30);
    h.key_up(egui::Key::W);
    h.run_ok();
    let on = h.state().0.fly.unwrap();
    assert!(
        on.at.x > start.at.x + 5.0 && (on.at.y - 15.5).abs() < 0.01,
        "{:?}",
        on.at
    );
    h.key_down(egui::Key::D);
    h.run_steps(5);
    h.key_up(egui::Key::D);
    h.run_ok();
    assert!(h.state().0.fly.unwrap().heading < on.heading, "turned right");
    h.key_press(egui::Key::Escape);
    h.run_ok();
    assert!(h.state().0.walking.is_none());
    // Going somewhere else stops it too.
    press(&mut h, "Walk about");
    h.state_mut().0.fly.as_mut().unwrap().at.x += 100.0;
    h.run_ok();
    assert!(h.state().0.walking.is_none());
}

#[test]
fn walking_about_goes_up_onto_slabs_and_into_caves_but_not_through_rock() {
    let (_dir, mut h) = window(Harness::builder());
    // At the foot of the cliff, its floor 2 ft over the ground, with a slab for a doorstep.
    press(&mut h, "Caves");
    press(&mut h, "Cave entrance");
    click_at(&mut h, [800.2, 10.75, 800.0]);
    assert_eq!(h.state().0.drawn_caves().len(), 1, "{}", h.state().0.caves.says);
    let step = serde_json::from_value(json!({
        "at": [790, 12, 800], "outline": [[-10, -20], [10.5, -20], [10.5, 20], [-10, 20]],
        "thickness": 2, "surface": {"color": "#808080"}, "turn": [0, 0, 0]
    }))
    .unwrap();
    let editing = h.state_mut().0.editing.as_mut().unwrap();
    editing.add_slabs(vec![step]).unwrap();
    editing.end_stroke();
    press(&mut h, "Walk about");
    let mut highest: f32 = 0.0;
    h.key_down(egui::Key::W);
    for _ in 0..300 {
        h.step();
        let at = h.state().0.fly.unwrap().at;
        if at.x < 798.0 {
            highest = highest.max(at.y);
        }
    }
    h.key_up(egui::Key::W);
    h.run_ok();
    let at = h.state().0.fly.unwrap().at;
    assert!((highest - 17.5).abs() < 0.1, "over the slab: {highest}");
    let ground = h
        .state()
        .0
        .editing
        .as_ref()
        .unwrap()
        .terrain()
        .height_at(830.0, 800.0);
    assert!(at.x > 825.0, "in the cave: {at:?}");
    assert!(f64::from(at.y) < ground.unwrap(), "under the hill: {at:?}");
    assert!(at.x < 900.0, "its end stops you: {at:?}");
}

/// Walks on from where you are for `frames` frames, and gives where you end up.
fn walk(h: &mut Window, frames: usize) -> glam::Vec3 {
    h.key_down(egui::Key::W);
    h.run_steps(frames);
    h.key_up(egui::Key::W);
    h.run_ok();
    h.state().0.fly.unwrap().at
}

#[test]
fn objects_stop_you_walking_about_as_they_do_in_play_as_soon_as_theyre_placed() {
    let (dir, mut h) = window(Harness::builder());
    let folder = dir.path().join("installed/bio/assets/objects");
    std::fs::create_dir_all(&folder).unwrap();
    let solid = |through: bool| json!({"pieces": [{"type": "box", "size": [10, 6, 10], "at": [0, 3, 0]}], "walkThrough": through});
    for (id, definition) in [
        (
            "crate",
            json!({"footprint": {"rect": [10, 10]}, "height": 6, "solid": solid(false)}),
        ),
        (
            "reeds",
            json!({"footprint": {"rect": [10, 10]}, "height": 6, "solid": solid(true)}),
        ),
        ("fir", json!({"footprint": {"circle": 2}, "height": 20})),
    ] {
        let file = format!("{id}.object.json");
        let meta = json!({"name": id, "file": file});
        std::fs::write(folder.join(format!("{id}.json")), meta.to_string()).unwrap();
        std::fs::write(folder.join(&file), definition.to_string()).unwrap();
    }
    let editing = h.state_mut().0.editing.as_mut().unwrap();
    editing.read_biomes(&[dir.path().join("installed")]).unwrap();
    press(&mut h, "Walk about");
    let place = |h: &mut Window, kind: &str, x: f64| {
        let editing = h.state_mut().0.editing.as_mut().unwrap();
        let p = wanderdelve_source::Placement::new(kind, x, 800.0);
        let p = editing.place_object(p).unwrap();
        editing.end_stroke();
        p
    };
    place(&mut h, "bio:reeds", 715.0);
    let stood = place(&mut h, "bio:crate", 750.0);
    let at = walk(&mut h, 200);
    assert!(
        (743.0..746.0).contains(&at.x),
        "past the reeds, up to the crate: {at:?}"
    );
    let editing = h.state_mut().0.editing.as_mut().unwrap();
    editing.remove_objects(&[stood]).unwrap();
    editing.end_stroke();
    place(&mut h, "bio:fir", 790.0);
    let at = walk(&mut h, 200);
    assert!(
        at.x > 795.0 && (at.z - 800.0).abs() > 1.5,
        "through where it was, and round the trunk: {at:?}"
    );
}

#[test]
fn pressing_the_buttons_over_the_view_doesnt_use_the_tool_under_them() {
    let (_dir, mut h) = vale(Harness::builder());
    ready(&mut h);
    let before = h.state().0.editing.as_ref().unwrap().edits();
    press(&mut h, "2 not ready");
    press(&mut h, "Walk about");
    assert!(h.state().0.walking.is_some());
    assert_eq!(h.state().0.editing.as_ref().unwrap().edits(), before);
}

#[test]
fn a_mobs_colour_says_how_far_its_levels_are_from_its_zones() {
    let zone = Some([10, 14]);
    assert_eq!(mob_colour([12, 13], zone), GREEN);
    assert_eq!(mob_colour([8, 11], zone), GREEN);
    assert_eq!(mob_colour([25, 25], zone), RED);
    assert_eq!(mob_colour([1, 2], zone), BLUE);
    assert_eq!(mob_colour([12, 13], None), GREY);
    assert_eq!((past([16, 17], [10, 14]), past([8, 8], [10, 14])), (3, -2));
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_reviewing_and_walking() {
    use crate::screens::edit::caves::tests::picture;
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let (_dir, mut h) = vale(Harness::builder().wgpu());
    let over = |h: &mut Window, at: [f32; 3], heading: f32, tilt: f32| {
        let fly = h.state_mut().0.fly.as_mut().unwrap();
        (fly.at, fly.heading, fly.tilt) = (at.into(), heading, tilt);
        h.run_ok();
    };
    ready(&mut h);
    over(&mut h, [560.0, 190.0, 800.0], 90.0, -35.0);
    press(&mut h, "2 not ready");
    h.event(egui::Event::PointerMoved(egui::pos2(500.0, 600.0)));
    h.run_ok();
    picture(&mut h, &gpu, "editor-not-ready.png");
    press(&mut h, "2 not ready");
    press(&mut h, "Review");
    wait(&mut h, "reviewed", |s| s.reviewing.zone_check().is_some());
    over(&mut h, [300.0, 420.0, 840.0], 90.0, -40.0);
    picture(&mut h, &gpu, "editor-review-hubs.png");
    press(&mut h, "Mob levels (1)");
    picture(&mut h, &gpu, "editor-review-mobs.png");
    press(&mut h, "Find a way");
    over(&mut h, [560.0, 190.0, 800.0], 90.0, -35.0);
    click_at(&mut h, [700.0, 10.0, 740.0]);
    click_at(&mut h, [780.0, 10.0, 880.0]);
    wait(&mut h, "found", |s| s.ways.says().contains("on the way"));
    picture(&mut h, &gpu, "editor-way.png");
    press(&mut h, "Measure");
    h.state_mut().0.measuring.laid = Some([[640.0, 720.0], [900.0, 860.0]]);
    h.run_ok();
    picture(&mut h, &gpu, "editor-ruler.png");
    press(&mut h, "Circle");
    h.state_mut().0.measuring.laid = Some([[720.0, 800.0], [780.0, 800.0]]);
    h.run_ok();
    picture(&mut h, &gpu, "editor-circle.png");
    press(&mut h, "Walk about");
    picture(&mut h, &gpu, "editor-walk.png");
}

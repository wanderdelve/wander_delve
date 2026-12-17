use egui::{Key, Modifiers, PointerButton};
use egui_kittest::Harness;
use serde_json::json;

use crate::editor::view::View;
use crate::screens::edit::Seen;
use crate::screens::edit::caves::tests::{Window, click_at, picture, press, window};

/// Where your feet are.
fn feet(h: &Window) -> [f64; 3] {
    h.state().0.you.as_ref().unwrap().builder.walker.at
}

fn flying(h: &Window) -> bool {
    h.state().0.you.as_ref().unwrap().builder.flying
}

/// Holds `key` for `frames` frames.
fn hold(h: &mut Window, key: Key, frames: usize) {
    h.key_down(key);
    h.run_steps(frames);
    h.key_up(key);
    h.run_ok();
}

/// Stands you at (x, z), facing east.
fn stand(h: &mut Window, x: f32, z: f32) {
    let fly = h.state_mut().0.fly.as_mut().unwrap();
    (fly.at, fly.heading, fly.tilt) = (glam::Vec3::new(x, 15.5, z), 90.0, 0.0);
    h.run_ok();
    hold(h, Key::F, 10);
    assert!(!flying(h), "{:?}", feet(h));
}

fn button(pos: egui::Pos2, button: PointerButton, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// Drags `with` from `from` by `by` in a few moves.
fn drag(h: &mut Window, with: PointerButton, from: egui::Pos2, by: egui::Vec2) {
    h.event(egui::Event::PointerMoved(from));
    h.run_ok();
    h.event(button(from, with, true));
    h.run_steps(1);
    for k in 1..=5 {
        h.event(egui::Event::PointerMoved(from + by * (k as f32 / 5.0)));
        h.run_steps(1);
    }
    h.event(button(from + by, with, false));
    h.run_ok();
}

/// Where (x, y, z) shows.
fn shows(h: &Window, [x, y, z]: [f64; 3]) -> egui::Pos2 {
    let screen = &h.state().0;
    let rect = screen.view_rect.unwrap();
    let camera = screen.fly.unwrap().camera(rect.width() / rect.height());
    let view = Seen::of(&camera, rect, screen.editing.as_ref().unwrap());
    let [x, y] = view.screen([x, z], y).unwrap();
    egui::pos2(x, y)
}

#[test]
fn the_keys_walk_turn_and_fly_you_with_the_camera_over_your_shoulder() {
    let (_dir, mut h) = window(Harness::builder());
    assert!(flying(&h), "you start where the camera looks");
    stand(&mut h, 600.0, 800.0);
    let start = feet(&h);
    hold(&mut h, Key::W, 30);
    let on = feet(&h);
    assert!(on[0] > start[0] + 5.0 && on[1] == 10.0, "{on:?}");
    let camera = h.state().0.fly.unwrap();
    assert!(f64::from(camera.at.x) < on[0] - 10.0, "behind you: {camera:?}");
    hold(&mut h, Key::E, 30);
    let aside = feet(&h);
    assert!(
        aside[2] > on[2] + 5.0 && (aside[0] - on[0]).abs() < 0.1,
        "{aside:?}"
    );
    hold(&mut h, Key::D, 5);
    assert!(h.state().0.fly.unwrap().heading < camera.heading, "turned right");
    hold(&mut h, Key::Space, 20);
    assert!(flying(&h) && feet(&h)[1] > 15.0);
    hold(&mut h, Key::F, 200);
    assert!(!flying(&h) && feet(&h)[1] == 10.0);
    // Saving isn't backing away.
    let was = feet(&h);
    h.key_press_modifiers(Modifiers::COMMAND, Key::S);
    h.run_ok();
    assert_eq!(feet(&h), was);
}

#[test]
fn you_go_up_onto_slabs_and_into_caves_but_not_through_rock() {
    let (_dir, mut h) = window(Harness::builder());
    // Into the cliff, its foot eased so the way up to the mouth can be walked, with a slab on the
    // way there.
    let terrain = h.state().0.editing.as_ref().unwrap().terrain().clone();
    let raise = |to: i32| {
        terrain.edit(|g| {
            let corners = (98..=100).flat_map(|gx| (94..=106).map(move |gz| (gx, gz)));
            let corners: Vec<_> = corners.collect();
            for &(gx, gz) in &corners {
                g.set_height(gx, gz, to);
                g.set_height(101, gz, 80);
            }
            let eased = (94..=106).map(|gz| (101, gz));
            corners.into_iter().chain(eased).collect()
        });
    };
    raise(48);
    press(&mut h, "Pick entrances");
    press(&mut h, "Cave entrance");
    click_at(&mut h, [800.2, 12.75, 800.0]);
    assert_eq!(h.state().0.drawn_caves().len(), 1, "{}", h.state().0.caves.says);
    let step = serde_json::from_value(json!({
        "at": [750, 12, 800], "outline": [[-10, -20], [10, -20], [10, 20], [-10, 20]],
        "thickness": 2, "surface": {"color": "#808080"}, "turn": [0, 0, 0]
    }))
    .unwrap();
    let editing = h.state_mut().0.editing.as_mut().unwrap();
    editing.add_slabs(vec![step]).unwrap();
    editing.end_stroke();
    stand(&mut h, 700.0, 800.0);
    let mut highest: f64 = 0.0;
    h.key_down(Key::W);
    for _ in 0..300 {
        h.step();
        let [x, y, _] = feet(&h);
        if x < 762.0 {
            highest = highest.max(y);
        }
    }
    h.key_up(Key::W);
    h.run_ok();
    let at = feet(&h);
    assert!((highest - 12.0).abs() < 0.1, "over the slab: {highest}");
    let ground = terrain.height_at(830.0, 800.0);
    assert!(at[0] > 825.0, "in the cave: {at:?}");
    assert!(at[1] < ground.unwrap(), "under the hill: {at:?}");
    assert!(at[0] < 900.0, "its end stops you: {at:?}");
    let camera = h.state().0.fly.unwrap();
    assert!(
        camera.in_cave(&terrain),
        "the camera's in there with you: {camera:?}"
    );
}

#[test]
fn objects_stop_you_as_they_do_in_play_as_soon_as_theyre_placed() {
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
    stand(&mut h, 700.0, 800.0);
    let place = |h: &mut Window, kind: &str, x: f64| {
        let editing = h.state_mut().0.editing.as_mut().unwrap();
        let p = wanderdelve_source::Placement::new(kind, x, 800.0);
        let p = editing.place_object(p).unwrap();
        editing.end_stroke();
        p
    };
    place(&mut h, "bio:reeds", 725.0);
    let stood = place(&mut h, "bio:crate", 750.0);
    hold(&mut h, Key::W, 200);
    let at = feet(&h);
    assert!(
        (743.0..746.0).contains(&at[0]),
        "past the reeds, up to the crate: {at:?}"
    );
    let editing = h.state_mut().0.editing.as_mut().unwrap();
    editing.remove_objects(&[stood]).unwrap();
    editing.end_stroke();
    place(&mut h, "bio:fir", 790.0);
    hold(&mut h, Key::W, 200);
    let at = feet(&h);
    assert!(
        at[0] > 795.0 && (at[2] - 800.0).abs() > 1.5,
        "through where it was, and round the trunk: {at:?}"
    );
}

#[test]
fn a_left_drag_swings_the_camera_unless_its_the_tools_or_on_something_to_drag() {
    let (_dir, mut h) = window(Harness::builder());
    let over = |h: &mut Window| {
        let fly = h.state_mut().0.fly.as_mut().unwrap();
        (fly.at, fly.heading, fly.tilt) = (glam::Vec3::new(600.0, 100.0, 800.0), 90.0, -40.0);
        h.run_ok();
    };
    let heading = |h: &Window| h.state().0.fly.unwrap().heading;
    let yaw = |h: &Window| h.state().0.you.as_ref().unwrap().builder.walker.yaw;
    let edits = |h: &Window| h.state().0.editing.as_ref().unwrap().edits();
    let graveyards = |h: &Window| h.state().0.markers().len();
    let spot = [700.0, 10.0, 800.0];

    // Between graveyards, it swings round you and adds none.
    press(&mut h, "Graveyards");
    over(&mut h);
    let (at, facing, before) = (shows(&h, spot), yaw(&h), edits(&h));
    drag(&mut h, PointerButton::Primary, at, egui::vec2(60.0, 0.0));
    assert!((heading(&h) - 90.0).abs() > 10.0, "{}", heading(&h));
    assert_eq!((yaw(&h), edits(&h), graveyards(&h)), (facing, before, 0));
    // A right drag turns you too.
    drag(&mut h, PointerButton::Secondary, at, egui::vec2(60.0, 0.0));
    assert_ne!(yaw(&h), facing);
    // A click adds one, and a drag on it moves it and not the camera.
    over(&mut h);
    click_at(&mut h, spot);
    assert_eq!(graveyards(&h), 1);
    let (at, before) = (shows(&h, spot), heading(&h));
    drag(&mut h, PointerButton::Primary, at, egui::vec2(60.0, 0.0));
    let moved = h.state().0.markers()[0].at;
    assert_eq!((heading(&h), graveyards(&h)), (before, 1));
    assert!((moved[1] - 800.0).abs() > 2.0, "{moved:?}");

    // The brushes paint with it.
    press(&mut h, "Raise");
    over(&mut h);
    let before = heading(&h);
    let terrain = h.state().0.editing.as_ref().unwrap().terrain().clone();
    let at = shows(&h, [660.0, 10.0, 800.0]);
    drag(&mut h, PointerButton::Primary, at, egui::vec2(10.0, 0.0));
    assert_eq!(heading(&h), before);
    assert!(terrain.height_at(660.0, 800.0).unwrap() > 10.0);
    // But not up in the sky, where there's nothing to paint.
    let sky = h.state().0.view_rect.unwrap().center_top() + egui::vec2(0.0, 20.0);
    h.state_mut().0.fly.as_mut().unwrap().tilt = 10.0;
    h.run_ok();
    drag(&mut h, PointerButton::Primary, sky, egui::vec2(60.0, 0.0));
    assert!((heading(&h) - before).abs() > 10.0);
}

#[test]
fn a_polygons_corners_are_laid_by_clicks_and_moved_by_drags() {
    let (_dir, mut h) = window(Harness::builder());
    press(&mut h, "Erode");
    let fly = h.state_mut().0.fly.as_mut().unwrap();
    (fly.at, fly.heading, fly.tilt) = (glam::Vec3::new(500.0, 250.0, 800.0), 90.0, -50.0);
    h.run_ok();
    for p in [[680.0, 10.0, 760.0], [740.0, 10.0, 760.0], [740.0, 10.0, 840.0]] {
        click_at(&mut h, p);
    }
    let points = |h: &Window| h.state().0.area.points.clone();
    assert_eq!(points(&h).len(), 3);
    let corner = shows(&h, [680.0, 10.0, 760.0]);
    let before = h.state().0.fly;
    drag(&mut h, PointerButton::Primary, corner, egui::vec2(-40.0, 0.0));
    assert_eq!((points(&h).len(), h.state().0.fly), (3, before));
    assert!((points(&h)[0][1] - 760.0).abs() > 2.0, "{:?}", points(&h));
    // Off it, the camera turns and no corner's laid.
    let off = shows(&h, [640.0, 10.0, 800.0]);
    drag(&mut h, PointerButton::Primary, off, egui::vec2(60.0, 0.0));
    assert_eq!(points(&h).len(), 3);
    assert_ne!(h.state().0.fly, before);
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_you() {
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let (_dir, mut h) = window(Harness::builder().wgpu());
    let read = |h: &mut Window| {
        for _ in 0..500 {
            h.run_ok();
            if h.state().0.body.read.is_some() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("your body wasn't read");
    };
    read(&mut h);
    stand(&mut h, 600.0, 800.0);
    hold(&mut h, Key::W, 10);
    h.run_steps(60);
    picture(&mut h, &gpu, "editor-you-standing.png");
    h.key_down(Key::W);
    h.run_steps(20);
    picture(&mut h, &gpu, "editor-you-running.png");
    h.key_up(Key::W);
    hold(&mut h, Key::Space, 30);
    h.run_steps(60);
    picture(&mut h, &gpu, "editor-you-hanging.png");
    h.key_down(Key::W);
    h.run_steps(12);
    picture(&mut h, &gpu, "editor-you-flying.png");
    h.key_up(Key::W);

    press(&mut h, "Pick entrances");
    press(&mut h, "Cave entrance");
    let fly = h.state_mut().0.fly.as_mut().unwrap();
    (fly.at, fly.heading, fly.tilt) = (glam::Vec3::new(700.0, 40.0, 800.0), 90.0, -10.0);
    h.run_ok();
    click_at(&mut h, [800.2, 10.75, 800.0]);
    let fly = h.state_mut().0.fly.as_mut().unwrap();
    (fly.at, fly.heading, fly.tilt) = (glam::Vec3::new(808.0, 17.5, 800.0), 90.0, -5.0);
    h.run_ok();
    h.run_steps(60);
    assert!(!flying(&h), "{:?}", feet(&h));
    picture(&mut h, &gpu, "editor-you-in-a-cave.png");
}

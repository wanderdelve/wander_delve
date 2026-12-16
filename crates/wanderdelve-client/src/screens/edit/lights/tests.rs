use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use wanderdelve_edit::Editing;
use wanderdelve_edit::catalog::Catalog;
use wanderdelve_edit::catalog_definitions::Definition;
use wanderdelve_source::placements::Placement;

use super::*;
use crate::screens::edit::caves::tests::{Window, picture, press, window};

/// The caves tests' Land with `n` lamps on the flat 60 ft before the camera, 3 ft apart, each of a
/// colour of its own and the later the dimmer.
fn lamps(n: usize) -> (tempfile::TempDir, Window) {
    let (dir, mut h) = window(Harness::builder());
    let hills = dir.path().join("hills");
    let mut catalog = Catalog::open(&hills).unwrap();
    let kinds: Vec<String> = (0..n)
        .map(|k| {
            let fields = json!({
                "palette": [{"color": "#ffffff"}],
                "pieces": [{"type": "box", "at": [0, 4, 0], "turn": [0, 0, 0], "size": [1, 8, 1], "color": 0}],
                "light": {"at": [0, 7, 0], "color": format!("#{k}0aa11"), "strength": 1.0 - k as f64 * 0.05, "radius": 20},
            });
            let made = catalog.add_definition(Definition::Object, &format!("Lamp {k}"), fields.as_object().unwrap());
            made.unwrap()["id"].as_str().unwrap().to_string()
        })
        .collect();
    catalog.save().unwrap();
    let installed = dir.path().join("installed");
    let mut editing = Editing::open(&hills, None).unwrap();
    editing.read_biomes(std::slice::from_ref(&installed)).unwrap();
    for (k, kind) in kinds.iter().enumerate() {
        let lamp = Placement::new(&format!("hills:{kind}"), 760.0, 788.0 + k as f64 * 3.0);
        editing.place_object(lamp).unwrap();
        editing.end_stroke();
    }
    let drawn = super::super::drawn_objects(&mut editing, &hills, &installed).unwrap();
    let fly = h.state().0.fly;
    h.state_mut().0 = EditScreen::of(editing);
    h.state().0.tiles.as_ref().unwrap().set_objects(drawn);
    h.state_mut().0.fly = fly;
    h.run_ok();
    looked(&mut h);
    (dir, h)
}

/// Runs frames till the lights have been looked for in the Land as it is.
fn looked(h: &mut Window) {
    for _ in 0..400 {
        let s = &h.state().0;
        if s.lights.found.is_for(&s.lit_round().unwrap()) {
            h.run_ok();
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.step();
    }
    panic!("never looked for lights");
}

const ONE: &str = "1 light ringed in red looks like another: more than 8 different lights reach its area";

#[test]
fn the_dimmest_of_nine_lights_is_ringed_and_says_why_till_one_goes() {
    let (_dir, mut h) = lamps(9);
    h.get_by_label(ONE);
    let at = h.state().0.crowded_lights()[0].source.at;
    assert_eq!([at[0], at[2]], [760.0, 812.0]);

    // It says why by the pointer, and only there.
    {
        let s = &h.state().0;
        let rect = s.view_rect.unwrap();
        let camera = s.fly.unwrap().camera(rect.width() / rect.height());
        let view = Seen::of(&camera, rect, s.editing.as_ref().unwrap());
        let spot = view.spot_at([at[0], at[2]], at[1]).unwrap();
        assert_eq!(s.light_at(&view, spot), Some(9));
        assert_eq!(s.light_at(&view, spot + egui::vec2(200.0, 0.0)), None);
    }

    // Undoing the last lamp leaves eight, each with a light of its own.
    press(&mut h, "Undo (Ctrl+Z)");
    looked(&mut h);
    assert!(h.query_by_label(ONE).is_none());
}

#[test]
fn lights_are_looked_for_again_once_the_view_has_moved_a_good_way() {
    let (_dir, mut h) = lamps(9);
    let was = h.state().0.lit_round();
    let fly = |h: &mut Window, x: f32| {
        h.state_mut().0.fly.as_mut().unwrap().at.x = x;
        h.step();
    };
    fly(&mut h, 720.0);
    assert_eq!(h.state().0.lit_round(), was);
    fly(&mut h, 3000.0);
    assert_ne!(h.state().0.lit_round(), was);
    looked(&mut h);
    assert!(h.query_by_label(ONE).is_none(), "too far off to be drawn");
}

#[test]
fn night_is_shown_whatever_the_tool_till_its_unticked() {
    let (_dir, mut h) = window(Harness::builder());
    let sky = |h: &Window| h.state().1.view.as_ref().unwrap().sky;
    let midnight = Sky::at(&sky_at(MIDNIGHT));
    assert_eq!(sky(&h), Sky::day());
    press(&mut h, "Show night");
    assert_eq!(sky(&h), midnight);
    press(&mut h, "Object");
    assert_eq!(sky(&h), midnight);
    press(&mut h, "Show night");
    assert_eq!(sky(&h), Sky::day());
}

#[test]
fn several_lights_are_counted_together() {
    assert_eq!(says(0), None);
    assert_eq!(
        says(3).unwrap(),
        "3 lights ringed in red look like others: more than 8 different lights reach their area"
    );
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_crowded_lights_by_day_and_night() {
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let (_dir, mut h) = lamps(10);
    picture(&mut h, &gpu, "editor-lights-day.png");
    press(&mut h, "Show night");
    picture(&mut h, &gpu, "editor-lights-night.png");
}

use std::sync::Arc;

use egui::{Pos2, pos2};
use wanderdelve_protocol::messages::{Character, MarksFromServer, ServerMessage, TargetMark};

use super::{MARKS, SYMBOLS, crescent, name_of, paint};
use crate::hud::{Book, frame_view};
use crate::scene::Scene;

#[test]
fn every_mark_has_a_name_and_the_symbols_are_marks() {
    assert_eq!(name_of("attack"), Some("Attack"));
    assert_eq!(name_of("7"), Some("7"));
    assert_eq!(name_of("banana"), None);
    assert!(SYMBOLS.iter().all(|s| name_of(s).is_some()));
}

#[test]
fn a_crescent_is_the_circle_less_its_bite_its_arcs_meeting_at_its_horns() {
    let center = pos2(0.0, 0.0);
    let (outer, inner) = crescent(center, 10.0);
    assert_eq!(outer.len(), inner.len());
    for ends in [
        (outer[0], inner[0]),
        (*outer.last().unwrap(), *inner.last().unwrap()),
    ] {
        assert!(ends.0.distance(ends.1) < 1e-3, "{ends:?}");
    }
    let bite = pos2(5.0, 0.0);
    for p in &outer {
        assert!((p.distance(center) - 10.0).abs() < 1e-3);
        assert!(p.distance(bite) >= 7.8 - 1e-3, "outside the bite: {p:?}");
    }
    for p in &inner {
        assert!(p.distance(center) <= 10.0 + 1e-3, "inside the circle: {p:?}");
    }
    let left = |ps: &[Pos2]| ps.iter().map(|p| p.x).fold(f32::MAX, f32::min);
    assert!(
        left(&outer) < -9.9 && left(&inner) < -2.0,
        "both arcs go round by the left"
    );
}

#[test]
fn every_mark_draws_and_what_isnt_one_draws_nothing() {
    let ctx = egui::Context::default();
    let drawn = |id: &str| {
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let painter = egui::Painter::new(
                ui.ctx().clone(),
                egui::LayerId::background(),
                egui::Rect::EVERYTHING,
            );
            paint(&painter, pos2(50.0, 50.0), 10.0, id);
        });
        out.textures_delta.clear();
        out.shapes.len()
    };
    let nothing = drawn("banana");
    for (id, _) in MARKS {
        assert!(drawn(id) > nothing, "{id}");
    }
    assert_eq!(drawn("0"), nothing);
}

#[test]
fn the_scene_keeps_the_marks_it_hears_whole_and_a_frame_shows_its_units() {
    let mut scene = Scene::default();
    let marks = |list: &[(i64, &str)]| {
        ServerMessage::Marks(MarksFromServer {
            marks: list
                .iter()
                .map(|(target, mark)| TargetMark {
                    target: *target,
                    mark: mark.to_string(),
                })
                .collect(),
        })
    };
    scene.hear(&marks(&[(-9, "1"), (3, "skull")]));
    assert_eq!(scene.marks.get(&-9).map(String::as_str), Some("1"));
    let unit = |id| Character {
        id,
        ..Default::default()
    };
    let book = Book::of(&[Arc::default()]);
    assert_eq!(
        frame_view(&scene, &book, &unit(3), 1).target_mark.as_deref(),
        Some("skull")
    );
    assert_eq!(frame_view(&scene, &book, &unit(4), 1).target_mark, None);
    scene.hear(&marks(&[]));
    assert!(scene.marks.is_empty());
}

#[test]
#[ignore = "needs a GPU; run by hand to look the marks over"]
fn picture_of_target_marks() {
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(8.0 * 56.0 + 16.0, 2.0 * 3.0 * 56.0 + 16.0))
        .wgpu()
        .build_ui(|ui| {
            crate::theme::install(ui.ctx());
            let painter = ui.painter();
            let full = ui.max_rect();
            let (top, bottom) = full.split_top_bottom_at_fraction(0.5);
            painter.rect_filled(top, 0.0, egui::Color32::from_rgb(0x4a, 0x5a, 0x3a));
            painter.rect_filled(bottom, 0.0, egui::Color32::from_rgb(0xc8, 0xc0, 0xa8));
            for (band, rect) in [top, bottom].iter().enumerate() {
                for (k, (id, _)) in MARKS.iter().enumerate() {
                    let (row, col) = (k / 8, k % 8);
                    let at = rect.min + egui::vec2(36.0 + col as f32 * 56.0, 36.0 + row as f32 * 56.0);
                    let r = if band == 0 { 18.0 } else { 9.0 + row as f32 * 3.0 };
                    paint(painter, at, r, id);
                }
            }
        });
    harness.run();
    let image = harness.render().expect("the GPU draws the marks");
    image
        .save(crate::testing::pictures_dir().join("target-marks.png"))
        .unwrap();
}

#[test]
fn marking_keys_ask_for_the_menu_a_mark_or_clearing_and_their_keys_are_their_own() {
    use super::{KeyAsk, key_ask};
    assert_eq!(key_ask("markMenu"), Some(KeyAsk::Menu));
    assert_eq!(key_ask("mark.3"), Some(KeyAsk::Set("3")));
    assert_eq!(key_ask("mark.moon"), Some(KeyAsk::Set("moon")));
    assert_eq!(key_ask("mark.attack"), Some(KeyAsk::Set("attack")));
    assert_eq!(key_ask("markClear"), Some(KeyAsk::Clear));
    assert_eq!(key_ask("markClearAll"), Some(KeyAsk::ClearAll));
    assert_eq!((key_ask("mark.banana"), key_ask("forward")), (None, None));
    let mut seen = std::collections::BTreeSet::new();
    for action in crate::keys::ACTIONS.iter().filter(|a| !a.default.is_empty()) {
        assert!(
            seen.insert(action.default.as_str()),
            "{} is taken twice",
            action.default
        );
    }
}

use std::collections::HashMap;

use egui::{Rect, pos2, vec2};

use super::{Notice, cooling, target_strip, your_strip};

#[test]
fn cooldowns_show_soonest_ready_first_those_ending_together_as_one() {
    let waits: HashMap<String, crate::bars::Wait> = [
        ("bolt", (0.0, 18.0)),
        ("nova", (0.0, 12.0)),
        ("shield", (0.0, 12.05)),
        ("done", (0.0, 9.0)),
    ]
    .into_iter()
    .map(|(id, w)| (id.to_string(), w))
    .collect();
    let got = cooling(&waits, 10.0);
    let ids: Vec<&str> = got.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, ["nova", "bolt"]);
    assert!((got[0].1 - 2.0).abs() < 1e-9);
}

#[test]
fn the_rows_keep_clear_of_the_controls_and_the_frames() {
    let view = Rect::from_min_size(pos2(0.0, 0.0), vec2(851.0, 393.0));
    assert_eq!(your_strip(view), (pos2(256.0, 371.0), 655.0));
    // Your target's start past the frames, or 452 in, and stop short of the registers.
    assert_eq!(target_strip(view, 300.0), (pos2(452.0, 14.0), 561.0));
    assert_eq!(target_strip(view, 470.0).0.x, 482.0);
}

#[test]
fn a_notice_shows_for_two_seconds_the_last_in_place_of_the_one_before() {
    let mut notice = Notice::default();
    assert_eq!(notice.text(0.0), None);
    notice.show("Rend: bleeds.".into(), 10.0);
    assert_eq!(notice.text(11.9), Some("Rend: bleeds."));
    notice.show("Shield: absorbs.".into(), 11.0);
    assert_eq!(notice.text(12.5), Some("Shield: absorbs."));
    assert_eq!(notice.text(13.0), None);
}

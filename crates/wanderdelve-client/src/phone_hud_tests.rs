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
fn a_register_rings_its_two_soonest_ready_waits_under_a_minute() {
    let waits: HashMap<&str, crate::bars::Wait> = [
        ("bolt", (0.0, 30.0)),
        ("nova", (10.0, 20.0)),
        ("shield", (0.0, 25.0)),
        ("long", (0.0, 300.0)),
        ("done", (0.0, 5.0)),
    ]
    .into_iter()
    .collect();
    let wait = |id: &str| waits.get(id).copied().unwrap_or_default();
    let ids: Vec<String> = ["", "bolt", "long", "shield", "nova", "nova", "done", "heal"]
        .map(String::from)
        .into();
    let at = |now| super::waits_of(&ids, wait, now);
    // Nova, 5 s to go, then shield's 10, as shares of a minute; bolt is third; long is past a
    // minute.
    assert_eq!(at(15.0).rings, [5.0 / 60.0, 10.0 / 60.0]);
    assert!(at(200.0).rings.is_empty(), "none under a minute");
    assert_eq!(at(241.0).rings.len(), 1, "long, under a minute left");
}

#[test]
fn a_register_flashes_a_moment_as_a_wait_ends_but_not_for_one_as_short_as_the_global() {
    let waits: HashMap<&str, crate::bars::Wait> = [("nova", (10.0, 20.0)), ("quick", (28.5, 30.0))]
        .into_iter()
        .collect();
    let wait = |id: &str| waits.get(id).copied().unwrap_or_default();
    let ids: Vec<String> = ["nova", "quick", "heal"].map(String::from).into();
    let at = |now| super::waits_of(&ids, wait, now).flash;
    assert_eq!(at(19.9), None, "still waiting");
    assert_eq!(at(20.25), Some(0.5), "halfway through its flash");
    assert_eq!(at(20.6), None, "over");
    assert_eq!(at(30.1), None, "a wait a global cooldown long");
}

#[test]
fn the_rows_keep_clear_of_the_controls_and_the_frames() {
    let view = Rect::from_min_size(pos2(0.0, 0.0), vec2(851.0, 393.0));
    assert_eq!(your_strip(view), (pos2(256.0, 365.0), 655.0));
    // Your experience under them, clear of their tiles, 18 tall from 366.
    let xp = super::xp_rect(view);
    assert_eq!(
        (xp.left(), xp.right(), xp.top(), xp.bottom()),
        (256.0, 655.0, 385.0, 390.0)
    );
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

#[test]
fn what_others_say_shows_two_lines_at_a_time_for_a_moment() {
    let line = |text: &str, kind: &'static str, who: &str| crate::log::Line {
        text: text.into(),
        kind,
        who: who.into(),
    };
    let mut announce = super::Announce::default();
    announce.hear(&line("Bob says: hi", "say", "Bob"), 0.0);
    // Your own lines, combat and the world's chat stay in the log.
    announce.hear(&line("You say: hi", "say", ""), 0.1);
    announce.hear(&line("Bob hits you", "combat", "Bob"), 0.2);
    announce.hear(&line("Ann: lfg", "world", "Ann"), 0.3);
    assert_eq!(announce.shown(0.5), ["Bob says: hi"]);
    announce.hear(&line("Cy whispers: psst", "whisper", "Cy"), 1.0);
    announce.hear(&line("Dee yells: RUN", "yell", "Dee"), 2.0);
    assert_eq!(announce.shown(2.1), ["Cy whispers: psst", "Dee yells: RUN"]);
    assert_eq!(announce.shown(4.0), ["Dee yells: RUN"]);
}

#[test]
fn a_phone_s_alerts_stack_each_under_the_last() {
    let mut column = 100.0;
    super::took(
        Some(&mut column),
        Rect::from_min_size(pos2(300.0, 100.0), vec2(220.0, 16.0)),
    );
    assert_eq!(column, 122.0);
    super::took(None, Rect::from_min_size(pos2(0.0, 0.0), vec2(10.0, 900.0)));
    assert_eq!(column, 122.0, "a desktop has no column");
}

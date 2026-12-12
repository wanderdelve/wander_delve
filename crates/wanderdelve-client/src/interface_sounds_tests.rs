//! The interface's sounds: which plays, and when.

use std::time::{Duration, Instant};

use egui_kittest::Harness;

use crate::App;
use crate::interface_sounds::{Cue, Cues, TOGETHER};
use crate::screens::start::Start;
use crate::testing;

#[test]
fn each_cue_plays_its_sound_quietly() {
    assert_eq!(Cue::Click.sound().sound, "ui-click");
    assert_eq!(Cue::Open.sound().sound, "ui-open");
    assert_eq!(Cue::Close.sound().sound, "ui-close");
    assert_eq!(Cue::Error.sound().sound, "ui-error");
    assert!(Cue::Click.sound().volume < Cue::Error.sound().volume);
}

#[test]
fn the_interfaces_sounds_are_built_in_and_each_reads() {
    for cue in [Cue::Click, Cue::Open, Cue::Close, Cue::Error] {
        let sound = cue.sound();
        assert!(sound.built_in, "{cue:?}");
        assert_eq!(crate::sounds::built_in(&sound.sound).len(), 1, "{cue:?}");
    }
    assert!(crate::sounds::built_in("whoosh").is_empty());
}

#[test]
fn windows_opening_turn_a_page_and_closing_shut_a_book() {
    assert_eq!(Cue::windows(0, 1), Some(Cue::Open));
    assert_eq!(Cue::windows(2, 1), Some(Cue::Close));
    assert_eq!(Cue::windows(1, 1), None);
}

#[test]
fn what_one_press_sets_off_plays_once_at_its_most_telling() {
    let at = Instant::now();
    let mut cues = Cues::default();
    assert_eq!(cues.hear(Cue::Click, at), None);
    assert_eq!(cues.hear(Cue::Open, at + Duration::from_millis(10)), None);
    assert_eq!(cues.hear(Cue::Close, at + Duration::from_millis(20)), None);
    assert!(cues.waiting());
    assert_eq!(cues.due(at + Duration::from_millis(20)), None);
    assert_eq!(cues.due(at + TOGETHER), Some(Cue::Open));
    assert!(!cues.waiting());
    assert_eq!(cues.due(at + TOGETHER * 2), None);
}

#[test]
fn an_error_says_no_at_once() {
    let mut cues = Cues::default();
    assert_eq!(cues.hear(Cue::Error, Instant::now()), Some(Cue::Error));
    assert!(!cues.waiting());
}

#[test]
fn a_button_clicks() {
    let mut harness: Harness<'static, App> =
        testing::harness(App::new(Start::default(), testing::fileless()));
    harness.run();
    assert!(harness.state().shared().audio.asked().is_empty());
    testing::click(&mut harness, "Options");
    let until = Instant::now() + Duration::from_secs(2);
    while !harness.state().shared().audio.asked().contains(&"ui-click") && Instant::now() < until {
        std::thread::sleep(TOGETHER / 3);
        harness.step();
    }
    assert_eq!(harness.state().shared().audio.asked(), ["ui-click"]);
}

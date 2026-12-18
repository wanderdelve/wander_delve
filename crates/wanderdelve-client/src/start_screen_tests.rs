use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::screens::start::Start;
use crate::testing::{self, disabled};
use crate::worlds_tests::game_in;
use crate::{App, Folders, Options, Shared};

fn harness(folders: Folders) -> Harness<'static, App> {
    testing::harness(App::new(
        Start::default(),
        Shared::new(folders, Options::default()),
    ))
}

#[test]
fn play_waits_for_a_game_and_till_then_there_s_getting_a_world() {
    let dir = tempfile::tempdir().unwrap();
    let folders = Folders::at(dir.path());
    folders.create().unwrap();
    let mut harness = harness(folders.clone());
    assert!(harness.query_by_label("WanderDelve").is_some());
    assert!(harness.query_by_label("Play").is_none());
    assert!(!disabled(&harness, "Get a World"));
    assert!(!disabled(&harness, "Join"));
    assert!(!disabled(&harness, "Manage"));
    assert!(!disabled(&harness, "Build"));
    assert!(!disabled(&harness, "Options"));
    assert!(!disabled(&harness, "Quit"));

    // A Game made while Options is open shows when the start screen comes back.
    harness.get_by_label("Options").click();
    testing::settle(&mut harness);
    game_in(folders.root(), "mine", "My game");
    harness.get_by_label("‹ Back").click();
    testing::settle(&mut harness);
    assert!(!disabled(&harness, "Play"));

    // Play goes on looking for worlds on another thread, so the screen doesn't settle yet.
    harness.get_by_label("Play").click();
    harness.run_steps(2);
    assert_eq!(harness.state().titles(), ["WanderDelve", "Play"]);
}

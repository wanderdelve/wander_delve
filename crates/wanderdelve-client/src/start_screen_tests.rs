use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::screens::start::Start;
use crate::testing::{self, disabled};
use crate::worlds_tests::{game_in, zip_world};
use crate::{App, Folders, Options, Shared};

fn harness(folders: Folders) -> Harness<'static, App> {
    testing::harness(App::new(
        Start::default(),
        Shared::new(folders, Options::default()),
    ))
}

#[test]
fn play_waits_for_a_game_join_is_ready_and_the_rest_are_coming() {
    let dir = tempfile::tempdir().unwrap();
    let folders = Folders::at(dir.path());
    folders.create().unwrap();
    let mut harness = harness(folders.clone());
    assert!(harness.query_by_label("WanderDelve").is_some());
    assert!(disabled(&harness, "Play"));
    assert!(!disabled(&harness, "Join"));
    assert!(!disabled(&harness, "Manage"));
    assert!(disabled(&harness, "Build"));
    assert!(!disabled(&harness, "Options"));
    assert!(!disabled(&harness, "Quit"));

    // A Game made while Options is open shows when the start screen comes back.
    harness.get_by_label("Options").click();
    harness.run();
    game_in(folders.root(), "mine", "My game");
    harness.get_by_label("‹ Back").click();
    harness.run();
    assert!(!disabled(&harness, "Play"));

    // Play goes on looking for worlds on another thread, so the screen doesn't settle yet.
    harness.get_by_label("Play").click();
    harness.run_steps(2);
    assert_eq!(harness.state().titles(), ["WanderDelve", "Play"]);
}

#[test]
fn a_world_zip_isnt_a_game_so_play_waits_for_one() {
    let dir = tempfile::tempdir().unwrap();
    let folders = Folders::at(dir.path());
    folders.create().unwrap();
    let mut harness = harness(folders.clone());
    zip_world(&folders.worlds(), "fixture", &[]);
    harness.get_by_label("Options").click();
    harness.run();
    harness.get_by_label("‹ Back").click();
    harness.run();
    assert!(disabled(&harness, "Play"));
}

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::screens::start::Start;
use crate::testing::{self, disabled};
use crate::worlds_tests::zip_world;
use crate::{App, Folders, Options, Shared};

fn harness(folders: Folders) -> Harness<'static, App> {
    testing::harness(App::new(
        Start::default(),
        Shared::new(folders, Options::default()),
    ))
}

#[test]
fn play_waits_for_a_world_join_is_ready_and_the_rest_are_coming() {
    let dir = tempfile::tempdir().unwrap();
    let folders = Folders::at(dir.path());
    folders.create().unwrap();
    let mut harness = harness(folders.clone());
    assert!(harness.query_by_label("WanderDelve").is_some());
    assert!(disabled(&harness, "Play"));
    assert!(!disabled(&harness, "Join"));
    for coming in ["Manage", "Build"] {
        assert!(disabled(&harness, coming), "{coming}");
    }
    assert!(!disabled(&harness, "Options"));
    assert!(!disabled(&harness, "Quit"));

    // A world added while Options is open shows when the start screen comes back.
    harness.get_by_label("Options").click();
    harness.run();
    zip_world(&folders.worlds(), "fixture", &[]);
    harness.get_by_label("‹ Back").click();
    harness.run();
    assert!(!disabled(&harness, "Play"));

    // Play goes on looking for worlds on another thread, so the screen doesn't settle yet.
    harness.get_by_label("Play").click();
    harness.run_steps(2);
    assert_eq!(harness.state().titles(), ["WanderDelve", "Play"]);
}

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::screens::start::Start;
use crate::worlds_tests::zip_world;
use crate::{App, Folders, Options, Shared};

fn harness(folders: Folders) -> Harness<'static, App> {
    Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_ui_state(
            |ui, app: &mut App| {
                crate::theme::install(ui.ctx());
                app.ui(ui);
            },
            App::new(Start::default(), Shared::new(folders, Options::default())),
        )
}

fn disabled(harness: &Harness<'_, App>, label: &str) -> bool {
    harness.get_by_label(label).accesskit_node().is_disabled()
}

#[test]
fn play_waits_for_a_world_and_the_rest_are_coming() {
    let dir = tempfile::tempdir().unwrap();
    let folders = Folders::at(dir.path());
    folders.create().unwrap();
    let mut harness = harness(folders.clone());
    assert!(harness.query_by_label("WanderDelve").is_some());
    assert!(disabled(&harness, "Play"));
    for coming in ["Join", "Manage", "Build"] {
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

    harness.get_by_label("Play").click();
    harness.run();
    assert_eq!(harness.state().titles(), ["WanderDelve", "Play"]);
}

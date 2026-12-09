//! What the screen tests share: an app in a test window, and ways to drive it.

use std::time::{Duration, Instant};

use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, HarnessBuilder};

use crate::{App, Folders, Options, Shared};

/// The test window's size, a laptop's.
const SIZE: egui::Vec2 = egui::vec2(1280.0, 800.0);

/// The app in a test window, in the game's look.
pub fn harness(app: App) -> Harness<'static, App> {
    harness_from(Harness::builder(), app)
}

/// The app in a test window `builder` makes, such as one drawn on the GPU.
pub fn harness_from(builder: HarnessBuilder<App>, app: App) -> Harness<'static, App> {
    builder.with_size(SIZE).build_ui_state(
        |ui, app: &mut App| {
            crate::theme::install(ui.ctx());
            app.ui(ui);
        },
        app,
    )
}

/// What the screens share, with the files in a folder that's thrown away.
pub fn fresh() -> (tempfile::TempDir, Shared) {
    let dir = tempfile::tempdir().unwrap();
    let folders = Folders::at(dir.path());
    folders.create().unwrap();
    (dir, Shared::new(folders, Options::default()))
}

/// What the screens share, for tests that never touch a file.
pub fn fileless() -> Shared {
    Shared::new(Folders::at("unused"), Options::default())
}

/// Clicks what's labelled `label`.
pub fn click(harness: &mut Harness<'_, App>, label: &str) {
    harness.get_by_label(label).click();
    harness.run();
}

/// Whether what's labelled `label` is greyed out.
pub fn disabled(harness: &Harness<'_, App>, label: &str) -> bool {
    harness.get_by_label(label).accesskit_node().is_disabled()
}

/// Runs frames until `label` shows, as work on other threads finishes.
pub fn wait_for(harness: &mut Harness<'_, App>, label: &str) {
    wait_until(harness, label, "showed", |h| h.query_by_label(label).is_some());
}

/// Runs frames until `label` shows and can be used.
pub fn wait_for_enabled(harness: &mut Harness<'_, App>, label: &str) {
    wait_until(harness, label, "was enabled", |h| {
        h.query_by_label(label)
            .is_some_and(|node| !node.accesskit_node().is_disabled())
    });
}

fn wait_until(
    harness: &mut Harness<'_, App>,
    label: &str,
    what: &str,
    done: impl Fn(&Harness<'_, App>) -> bool,
) {
    let start = Instant::now();
    while !done(harness) {
        assert!(start.elapsed() < Duration::from_secs(5), "{label:?} never {what}");
        std::thread::sleep(Duration::from_millis(5));
        // A frame at a time: the work it waits for asks for frames of its own as it ends.
        harness.step();
    }
}

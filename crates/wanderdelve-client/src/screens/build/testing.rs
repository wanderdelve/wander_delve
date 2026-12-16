//! What the tests of Build's editors share: a package to make things in, its library in a test
//! window, and a way to press what's in it.

use egui_kittest::{Harness, HarnessBuilder, kittest::Queryable};
use wanderdelve_source::{Manifest, Package};

use super::{Kind, Library};
use crate::{Shared, testing};

pub type Window = Harness<'static, (Library, Shared)>;

/// The library of `kind` of an empty package, "workshop".
pub fn workshop(kind: Kind) -> (tempfile::TempDir, Library, Shared) {
    let dir = tempfile::tempdir().unwrap();
    Package::new(Manifest::new("workshop", "Workshop"))
        .write(dir.path())
        .unwrap();
    let mut shared = testing::fileless();
    shared.folders = crate::folders::Folders::at(dir.path().join("app"));
    std::fs::create_dir_all(shared.folders.packages()).unwrap();
    let lib = Library::open(dir.path(), kind, &shared).unwrap();
    (dir, lib, shared)
}

/// `lib` in a test window `builder` makes.
pub fn window_of(builder: HarnessBuilder<(Library, Shared)>, lib: Library, shared: Shared) -> Window {
    builder.with_size(testing::SIZE).build_ui_state(
        |ui, (lib, shared): &mut (Library, Shared)| {
            crate::theme::install(ui.ctx());
            let done = lib.draw(ui, shared);
            lib.error = done.err().or(lib.error.take());
        },
        (lib, shared),
    )
}

/// Runs a few frames: a 3D view's repainted as long as it's shown, so it's never done.
pub fn run(h: &mut Window) {
    h.run_steps(4);
}

/// Scrolls to what's labelled `label` and clicks it.
pub fn press(h: &mut Window, label: &str) {
    h.get_by_label(label).scroll_to_me();
    run(h);
    h.get_by_label(label).click();
    run(h);
}

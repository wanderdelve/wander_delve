//! Pictures of the screens, for a person to look over. They need a GPU, so they're ignored
//! unless asked for: `cargo test -p wanderdelve-client -- --ignored pictures`. They land in
//! `target/screens/`.

use std::path::PathBuf;

use egui_kittest::Harness;

use crate::screens::start::Start;
use crate::{App, Folders, Screen, Shared};

/// Draws `screen` in a 1280 by 800 window and saves it as `<name>.png`.
pub fn picture(name: &str, screen: impl Screen + 'static, shared: Shared) {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .wgpu()
        .build_ui_state(
            |ui, app: &mut App| {
                crate::theme::install(ui.ctx());
                app.ui(ui);
            },
            App::new(screen, shared),
        );
    harness.run();
    let image = harness.render().expect("the GPU draws the screen");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/screens");
    std::fs::create_dir_all(&dir).unwrap();
    image.save(dir.join(format!("{name}.png"))).unwrap();
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_the_start_screen() {
    picture("start", Start, Shared::new(Folders::at("unused")));
}

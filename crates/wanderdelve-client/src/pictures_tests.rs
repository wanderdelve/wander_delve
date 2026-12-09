//! Pictures of the screens, for a person to look over. They need a GPU, so they're ignored
//! unless asked for: `cargo test -p wanderdelve-client -- --ignored pictures`. They land in
//! `target/screens/`.

use std::path::PathBuf;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::screens::start::Start;
use crate::{App, Folders, Options, Screen, Shared};

/// Draws `screen` in a 1280 by 800 window, after `steps` have clicked through it, and saves it
/// as `<name>.png`.
pub fn picture(
    name: &str,
    screen: impl Screen + 'static,
    shared: Shared,
    steps: impl FnOnce(&mut Harness<'_, App>),
) {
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
    steps(&mut harness);
    harness.run();
    let image = harness.render().expect("the GPU draws the screen");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/screens");
    std::fs::create_dir_all(&dir).unwrap();
    image.save(dir.join(format!("{name}.png"))).unwrap();
}

/// What the screens share, with the files in a folder that's thrown away.
pub fn fresh() -> (tempfile::TempDir, Shared) {
    let dir = tempfile::tempdir().unwrap();
    let folders = Folders::at(dir.path());
    folders.create().unwrap();
    (dir, Shared::new(folders, Options::default()))
}

/// Clicks what's labelled `label`.
pub fn click(harness: &mut Harness<'_, App>, label: &str) {
    harness.get_by_label(label).click();
    harness.run();
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_the_start_screen() {
    let (_dir, shared) = fresh();
    picture("start", Start, shared, |_| {});
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_the_options_screen() {
    let (_dir, shared) = fresh();
    picture("options-graphics", Start, shared, |h| click(h, "Options"));
    let (_dir, shared) = fresh();
    picture("options-audio", Start, shared, |h| {
        click(h, "Options");
        click(h, "Audio");
    });
    let (_dir, shared) = fresh();
    picture("options-keys", Start, shared, |h| {
        click(h, "Options");
        click(h, "Keybindings");
        click(h, "W");
    });
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_the_play_screen() {
    use crate::play_screen_tests::{knight_world, world};
    use crate::screens::play::PlayScreen;
    use std::sync::Arc;

    let mut cover = Vec::new();
    image::RgbaImage::from_fn(320, 180, |x, y| {
        image::Rgba([(40 + x / 4) as u8, (50 + y / 3) as u8, 70, 255])
    })
    .write_to(&mut std::io::Cursor::new(&mut cover), image::ImageFormat::Png)
    .unwrap();
    let mut worlds = knight_world();
    worlds.worlds[0].cover = Some(cover.into());
    worlds.worlds.push(world("testbed", "Testbed"));
    let mut broken = world("old", "Old World");
    broken.problem = Some("it's a version 1 world".into());
    worlds.worlds.push(broken);
    worlds.names.lock().unwrap().insert("ember".into(), "Nev".into());

    let (_dir, mut shared) = fresh();
    shared.worlds = Arc::new(worlds);
    picture("play", PlayScreen::default(), shared, |h| {
        crate::play_screen_tests::wait_for(h, "Emberwake");
        click(h, "Emberwake");
        std::thread::sleep(std::time::Duration::from_millis(50));
        h.run();
        click(h, "Knight · Praesidium · level 24");
    });
    let (_dir, shared) = fresh();
    picture("play-empty", PlayScreen::default(), shared, |_| {});
}

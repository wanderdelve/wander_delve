use egui_kittest::kittest::Queryable;
use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::{Manifest, Package};

use crate::App;
use crate::screens::edit::{EditScreen, HINT};
use crate::screens::start::Start;
use crate::testing::{self, click, disabled, fileless, wait_for};
use wanderdelve_edit::Editing;

/// A package's source folder in a temp dir, with Land `main`, one flat chunk.
fn package() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    dir
}

fn app_with(screen: EditScreen) -> App {
    let mut app = App::new(Start::default(), fileless());
    app.open(screen);
    app
}

#[test]
fn it_opens_a_land_and_draws_its_terrain_over_its_middle() {
    let dir = package();
    let mut harness = testing::harness(app_with(EditScreen::open(dir.path(), None)));
    wait_for(&mut harness, "Edit hills · main");
    harness.run();
    assert!(harness.query_by_label(HINT).is_some());
    assert!(disabled(&harness, "Undo (Ctrl+Z)"));
    assert!(disabled(&harness, "Redo (Ctrl+Shift+Z)"));
    assert!(disabled(&harness, "Save (Ctrl+S)"));
    let view = harness
        .state()
        .shared()
        .view
        .as_ref()
        .expect("a view of the terrain");
    assert!(view.ground.is_some() && view.figures.is_none());
    assert_eq!((view.camera.at.x, view.camera.at.z), (2048.0, 2048.0));
}

#[test]
fn a_folder_that_isnt_a_package_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let mut harness = testing::harness(app_with(EditScreen::open(dir.path(), None)));
    testing::wait_until_shows(&mut harness, "package.json");
}

#[test]
fn flying_forward_moves_the_camera_the_way_it_heads() {
    let dir = package();
    let mut harness = testing::harness(app_with(EditScreen::open(dir.path(), None)));
    wait_for(&mut harness, "Edit hills · main");
    harness.run();
    let before = harness.state().shared().view.as_ref().unwrap().camera.at;
    harness.key_down(egui::Key::W);
    harness.run_steps(5);
    harness.key_up(egui::Key::W);
    harness.run();
    let after = harness.state().shared().view.as_ref().unwrap().camera.at;
    assert!(after.z > before.z, "{before:?} to {after:?}");
}

#[test]
fn changes_undo_and_save_from_the_bar_and_back_asks_before_leaving_them() {
    let dir = package();
    let mut editing = Editing::open(dir.path(), None).unwrap();
    editing.set_height((10, 10), 80);
    let mut harness = testing::harness(app_with(EditScreen::of(editing)));
    harness.run();
    wait_for(&mut harness, "Not saved");

    click(&mut harness, "‹ Back");
    wait_for(&mut harness, "Leave without saving?");
    click(&mut harness, "Stay");
    assert!(harness.query_by_label("Leave without saving?").is_none());

    click(&mut harness, "Undo (Ctrl+Z)");
    assert!(!disabled(&harness, "Redo (Ctrl+Shift+Z)"));
    click(&mut harness, "Redo (Ctrl+Shift+Z)");
    click(&mut harness, "Save (Ctrl+S)");
    wait_for(&mut harness, "Saved");
    let read = Package::read(dir.path()).unwrap();
    assert_eq!(read.lands["main"].ground.height(10, 10), Some(80));

    click(&mut harness, "‹ Back");
    assert!(
        harness.query_by_label("Edit hills · main").is_none(),
        "nothing to save, so it left"
    );
}

#[test]
fn leaving_without_saving_leaves_the_folder_as_it_was() {
    let dir = package();
    let mut editing = Editing::open(dir.path(), None).unwrap();
    editing.set_height((10, 10), 80);
    let mut harness = testing::harness(app_with(EditScreen::of(editing)));
    harness.run();
    harness.key_press(egui::Key::Escape);
    harness.run();
    wait_for(&mut harness, "Leave without saving?");
    click(&mut harness, "Leave without saving");
    assert!(harness.query_by_label("Edit hills · main").is_none());
    let read = Package::read(dir.path()).unwrap();
    assert_eq!(read.lands["main"].ground.height(10, 10), Some(40));
}

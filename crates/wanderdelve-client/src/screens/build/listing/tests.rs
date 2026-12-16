use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use wanderdelve_source::{Manifest, Package};

use crate::screens::start::Start;
use crate::testing::{self, click, wait_for, wait_until};
use crate::{App, projects};

/// Clicks the button, or the tile, labelled `label`.
fn press(h: &mut egui_kittest::Harness<'_, App>, label: &str) {
    h.get_by_role_and_label(Role::Button, label).click();
    h.run();
}

#[test]
fn a_new_package_opens_and_is_listed_from_then_on() {
    let (_dir, shared) = testing::fresh();
    let folders = shared.folders.clone();
    let mut h = testing::harness(App::new(Start::default(), shared));
    click(&mut h, "Build");
    wait_for(&mut h, "YOURS");
    click(&mut h, "New package");
    assert!(testing::disabled(&h, "Create"), "it has no name yet");
    h.get_by_label("Name").click();
    h.run();
    h.get_by_label("Name").type_text("My Keep");
    h.run();
    assert_eq!(h.get_by_label("Id").value().as_deref(), Some("my-keep"));
    click(&mut h, "Create");
    h.get_by_label("My Keep");
    h.get_by_label("Creatures");
    assert!(folders.projects().join("my-keep/package.json").is_file());

    click(&mut h, "‹ Back");
    wait_for(&mut h, "0.1.0");
    press(&mut h, "My Keep");
    h.get_by_label("Creatures");
    click(&mut h, "‹ Back");

    // Its id is taken now.
    wait_for(&mut h, "0.1.0");
    click(&mut h, "New package");
    h.get_by_label("Name").click();
    h.run();
    h.get_by_label("Name").type_text("My keep");
    h.run();
    click(&mut h, "Create");
    h.get_by_label("You already have a package with the id my-keep.");
    click(&mut h, "Cancel");
    assert!(h.query_by_label("Create").is_none());
}

#[test]
fn a_folder_elsewhere_can_be_taken_off_the_list_and_one_thats_gone_wont_open() {
    let (_dir, shared) = testing::fresh();
    let folders = shared.folders.clone();
    let at = tempfile::tempdir().unwrap();
    let source = at.path().join("props");
    Package::new(Manifest::new("props", "Props"))
        .write(&source)
        .unwrap();
    projects::add(&folders, &source).unwrap();
    let mut h = testing::harness(App::new(Start::default(), shared));
    click(&mut h, "Build");
    wait_for(&mut h, "0.1.0");
    std::fs::remove_dir_all(&source).unwrap();
    press(&mut h, "Props");
    h.get_by_label("Package");
    click(&mut h, "‹ Back");
    wait_for(&mut h, "can't be opened");
    click(&mut h, "Take off the list");
    wait_until(&mut h, "props", "went", |h| {
        h.query_by_label("can't be opened").is_none()
    });
    assert_eq!(projects::list(&folders).0, []);
}

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use wanderdelve_source::{Manifest, Package};

use crate::screens::start::Start;
use crate::testing::{self, click, press, wait_for, wait_until};
use crate::{App, projects};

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
    testing::settle(&mut h);
    h.get_by_label("Name").type_text("My Keep");
    testing::settle(&mut h);
    assert_eq!(h.get_by_label("Id").value().as_deref(), Some("my-keep"));
    click(&mut h, "Create");
    h.get_by_label("My Keep");
    wait_for(&mut h, "ADD");
    assert!(folders.projects().join("my-keep/package.json").is_file());

    click(&mut h, "‹ Back");
    wait_for(&mut h, "0.1");
    press(&mut h, "My Keep");
    wait_for(&mut h, "ADD");
    click(&mut h, "‹ Back");

    // Its id is taken now.
    wait_for(&mut h, "0.1");
    click(&mut h, "New package");
    h.get_by_label("Name").click();
    testing::settle(&mut h);
    h.get_by_label("Name").type_text("My keep");
    testing::settle(&mut h);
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
    wait_for(&mut h, "0.1");
    std::fs::remove_dir_all(&source).unwrap();
    press(&mut h, "Props");
    testing::wait_until_shows(&mut h, "props");
    click(&mut h, "‹ Back");
    wait_for(&mut h, "can't be opened");
    click(&mut h, "Take off the list");
    wait_until(&mut h, "props", "went", |h| {
        h.query_by_label("can't be opened").is_none()
    });
    assert_eq!(projects::list(&folders).0, []);
}

#[test]
fn an_installed_package_is_listed_once_and_copied_to_edit() {
    let (dir, shared) = testing::fresh();
    let folders = shared.folders.clone();
    for version in ["1.1", "1.2"] {
        let source = dir.path().join("source");
        let mut manifest = Manifest::new("props", "Props");
        manifest.version = version.parse().unwrap();
        Package::new(manifest).write(&source).unwrap();
        let release = wanderdelve_source::release::build(&source).unwrap();
        release.write_to(&folders.packages()).unwrap();
        std::fs::remove_dir_all(&source).unwrap();
    }
    let mut h = testing::harness(App::new(Start::default(), shared));
    click(&mut h, "Build");
    wait_for(&mut h, "Installed (1)");
    h.get_by_label("1.2");
    assert!(h.query_by_label("1.1").is_none(), "only the newest shows");

    // Its id is taken.
    click(&mut h, "New package");
    h.get_by_label("Name").click();
    testing::settle(&mut h);
    h.get_by_label("Name").type_text("Props");
    testing::settle(&mut h);
    click(&mut h, "Create");
    h.get_by_label_contains("There's a package with the id props installed.");
    click(&mut h, "Cancel");

    click(&mut h, "Copy to edit");
    wait_for(&mut h, "ADD");
    let copy = Package::read(&folders.projects().join("props")).unwrap();
    assert_eq!(copy.manifest.version.to_string(), "1.2");
    click(&mut h, "‹ Back");
    wait_for(&mut h, "YOURS");
    wait_until(&mut h, "Copy to edit", "was greyed out", |h| {
        h.query_by_label("Copy to edit")
            .is_some_and(|n| n.accesskit_node().is_disabled())
    });
}

/// Writes a package of yours, or installs it, holding a record of each of `kinds` and building on
/// `on`.
fn package(folders: &crate::Folders, mine: bool, slug: &str, kinds: &[&str], on: &[&str]) {
    let at = tempfile::tempdir().unwrap();
    let source = match mine {
        true => folders.projects().join(slug),
        false => at.path().join(slug),
    };
    let mut manifest = Manifest::new(slug, &slug.to_uppercase());
    manifest.dependencies = on
        .iter()
        .map(|slug| wanderdelve_source::manifest::Dependency {
            slug: slug.to_string(),
            version: Some("0.1".parse().unwrap()),
            hash: None,
        })
        .collect();
    Package::new(manifest).write(&source).unwrap();
    for kind in kinds {
        let dir = source.join("records").join(kind);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("one.json"), "{}").unwrap();
    }
    if !mine {
        let release = wanderdelve_source::release::build(&source).unwrap();
        release.write_to(&folders.packages()).unwrap();
    }
}

#[test]
fn yours_come_in_groups_worlds_first_and_a_world_lists_what_it_uses() {
    let (_dir, shared) = testing::fresh();
    let folders = shared.folders.clone();
    package(&folders, true, "beasts", &["creatures"], &[]);
    package(&folders, true, "ours", &["world"], &["beasts", "rules"]);
    package(&folders, false, "rules", &["classes"], &["gone"]);
    let mut h = testing::harness(App::new(Start::default(), shared));
    click(&mut h, "Build");
    wait_for(&mut h, "Worlds");
    let top = |h: &egui_kittest::Harness<'_, App>, label: &str| h.get_by_label(label).rect().top();
    assert!(top(&h, "Worlds") < top(&h, "Creatures and items"));
    assert!(
        h.query_by_label("RULES").is_none(),
        "installed ones are folded away"
    );

    click(&mut h, "OURS uses 3 packages");
    testing::settle(&mut h);
    h.get_by_label("gone isn't installed");
    h.get_by_label("yours");
    assert_eq!(
        h.get_all_by_label("BEASTS").count(),
        2,
        "among yours, and under its World"
    );
    click(&mut h, "RULES");
    wait_for(&mut h, "This one's installed, so it can't be changed.");
    click(&mut h, "‹ Back");

    wait_for(&mut h, "Installed (1)");
    click(&mut h, "Installed (1)");
    testing::settle(&mut h);
    h.get_by_label("Classes and rules");
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_build() {
    use crate::pictures_tests::picture;
    use crate::testing::wait_for_enabled_button;
    use wanderdelve_source::testing::fixture_path;

    let (dir, shared) = testing::fresh();
    for (slug, name) in [("my-keep", "My Keep"), ("props", "Props for the harbour")] {
        wanderdelve_edit::packages::new_package(&shared.folders.projects(), slug, name).unwrap();
    }
    projects::add(&shared.folders, &fixture_path()).unwrap();
    wanderdelve_source::release::build(&fixture_path())
        .unwrap()
        .write_to(&shared.folders.packages())
        .unwrap();
    let build = super::Build::default;
    let name = Package::read(&fixture_path()).unwrap().manifest.name;
    let again = || {
        let mut shared = testing::fileless();
        shared.folders = crate::Folders::at(dir.path());
        shared
    };
    picture("build", build(), again(), |h| {
        wait_for_enabled_button(h, "My Keep");
    });
    picture("build-package", build(), again(), |h| {
        wait_for_enabled_button(h, "My Keep");
        h.get_all_by_role_and_label(Role::Button, &name)
            .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
            .unwrap()
            .click();
        testing::settle(h);
        wait_for(h, "ADD");
        press(h, "Validate");
        testing::wait_until_shows(h, "when it was last checked");
    });
}

#[test]
fn a_listed_package_s_details_link_opens_its_credits() {
    let (dir, shared) = testing::fresh();
    let source = dir.path().join("source");
    Package::new(Manifest::new("props", "Props"))
        .write(&source)
        .unwrap();
    std::fs::write(
        source.join("attributions.md"),
        "# Attributions\n\nCarved by Ada.\n",
    )
    .unwrap();
    let release = wanderdelve_source::release::build(&source).unwrap();
    release.write_to(&shared.folders.packages()).unwrap();
    std::fs::remove_dir_all(&source).unwrap();
    let mut h = testing::harness(App::new(Start::default(), shared));
    click(&mut h, "Build");
    wait_for(&mut h, "Installed (1)");
    click(&mut h, "details");
    assert_eq!(h.state().titles().last(), Some(&"Props 0.1"));
    h.get_by_label_contains("Carved by Ada.");
}

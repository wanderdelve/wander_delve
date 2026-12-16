use std::path::Path;

use wanderdelve_source::{Manifest, Package};

use crate::projects::{add, forget, list};
use crate::testing::fresh;

fn package(at: &Path, slug: &str) {
    Package::new(Manifest::new(slug, slug)).write(at).unwrap();
}

fn slugs(folders: &crate::Folders) -> Vec<(String, bool)> {
    let (list, problem) = list(folders);
    assert_eq!(problem, None);
    list.into_iter()
        .map(|p| (p.found.unwrap().0.slug, p.added))
        .collect()
}

#[test]
fn your_packages_are_those_in_projects_and_the_folders_youve_added() {
    let (_dir, shared) = fresh();
    let folders = &shared.folders;
    assert_eq!(slugs(folders), []);
    package(&folders.projects().join("keep"), "keep");
    package(&folders.projects().join(".part"), "half-made");
    std::fs::create_dir_all(folders.projects().join("notes")).unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    package(elsewhere.path(), "props");

    add(folders, elsewhere.path()).unwrap();
    add(folders, elsewhere.path()).unwrap();
    add(folders, &folders.projects().join("keep")).unwrap();
    let both = [("keep".to_string(), false), ("props".to_string(), true)];
    assert_eq!(slugs(folders), both, "each is there once");

    let at = list(folders).0[1].folder.clone();
    forget(folders, &at).unwrap();
    assert_eq!(slugs(folders), both[..1]);
    assert!(elsewhere.path().join("package.json").is_file());
}

#[test]
fn only_a_packages_source_folder_can_be_added() {
    let (dir, shared) = fresh();
    let err = add(&shared.folders, dir.path()).unwrap_err();
    assert!(err.contains("no package.json"), "{err}");
    assert!(add(&shared.folders, &dir.path().join("nowhere")).is_err());
    let source = dir.path().join("source");
    package(&source, "props");
    let zip = wanderdelve_source::release::build(&source)
        .unwrap()
        .write_to(dir.path())
        .unwrap();
    assert!(add(&shared.folders, &zip).is_err(), "a release can't be edited");
    assert!(!shared.folders.projects_file().exists());
}

#[test]
fn a_folder_thats_gone_stays_listed_and_a_list_that_doesnt_read_is_left_alone() {
    let (dir, shared) = fresh();
    let source = dir.path().join("source");
    package(&source, "props");
    add(&shared.folders, &source).unwrap();
    std::fs::remove_dir_all(&source).unwrap();
    let (gone, _) = list(&shared.folders);
    assert!(gone[0].found.is_err());

    package(&source, "props");
    std::fs::write(shared.folders.projects_file(), "folders = 3").unwrap();
    assert!(list(&shared.folders).1.unwrap().contains("doesn't read"));
    assert!(add(&shared.folders, &source).is_err());
    let kept = std::fs::read_to_string(shared.folders.projects_file()).unwrap();
    assert_eq!(kept, "folders = 3");
}

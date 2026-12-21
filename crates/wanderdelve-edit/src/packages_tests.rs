use super::*;

#[test]
fn a_slug_is_made_of_a_names_words() {
    for (name, slug) in [
        ("My Dungeon", "my-dungeon"),
        ("  Nev's  2nd Keep! ", "nev-s-2nd-keep"),
        ("3 Towers", "towers"),
        ("!!", ""),
    ] {
        assert_eq!(slug_for(name), slug);
        assert_eq!(is_slug(slug), !slug.is_empty(), "{slug}");
    }
}

#[test]
fn a_new_package_is_empty_in_a_folder_of_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let at = new_package(dir.path(), "my-keep", " My Keep ").unwrap();
    assert_eq!(at, dir.path().join("my-keep"));
    let back = Package::read(&at).unwrap();
    assert_eq!(back, Package::new(Manifest::new("my-keep", "My Keep")));

    let again = new_package(dir.path(), "my-keep", "Another").unwrap_err();
    assert!(again.contains("there already"), "{again}");
    assert_eq!(Package::read(&at).unwrap().manifest.name, "My Keep");
    assert!(new_package(dir.path(), "My Keep", "x").is_err());
    assert!(new_package(dir.path(), "keep", "  ").is_err(), "it needs a name");
    assert!(!dir.path().join("keep").exists());
}

#[test]
fn what_a_package_holds_is_the_same_from_its_source_and_its_release() {
    let dir = tempfile::tempdir().unwrap();
    let source = wanderdelve_source::testing::fixture_path();
    let of = |path: &Path| {
        let folder = Folder::open(path).unwrap();
        let manifest = Manifest::read(&folder).unwrap();
        holds(&folder, &manifest).unwrap()
    };
    let release = wanderdelve_source::release::build(&source).unwrap();
    let zip = release.write_to(dir.path()).unwrap();
    assert_eq!(of(&source), of(&zip));
    assert!(of(&source).records.iter().any(|k| k == "world"));
}

#[test]
fn contents_are_counted_alike_in_a_source_and_its_release() {
    let dir = tempfile::tempdir().unwrap();
    let source = wanderdelve_source::testing::fixture_path();
    let zip = wanderdelve_source::release::build(&source)
        .unwrap()
        .write_to(dir.path())
        .unwrap();
    let (own, released) = (contents(&source).unwrap(), contents(&zip).unwrap());
    assert_eq!(own.counts, released.counts);
    assert_eq!(own.lands, released.lands);
    let package = Package::read(&source).unwrap();
    assert_eq!(own.counts["creatures"], package.records.of("creatures").count());
    assert_eq!(own.lands.len(), package.lands.len());
}

#[test]
fn a_structures_old_versions_arent_counted() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Package::new(Manifest::new("keep", "Keep"));
    for (id, json) in [
        ("inn", serde_json::json!({"id": "inn"})),
        ("inn-1", serde_json::json!({"id": "inn-1", "revisionOf": "inn"})),
    ] {
        let record = json.as_object().unwrap().clone();
        p.records.insert("structures", id, record).unwrap();
    }
    p.write(dir.path()).unwrap();
    assert_eq!(contents(dir.path()).unwrap().counts["structures"], 1);
}

#[test]
fn a_new_land_is_flat_ground_the_land_editor_opens() {
    let dir = tempfile::tempdir().unwrap();
    let at = new_package(dir.path(), "keep", "Keep").unwrap();
    assert_eq!(new_land(&at, " North Isle ", [3, 2]).unwrap(), "north-isle");
    let found = contents(&at).unwrap();
    assert_eq!(found.lands, [("north-isle".into(), "North Isle".into())]);

    let editing = crate::Editing::open(&at, Some("north-isle")).unwrap();
    let edges = editing.terrain().bounds().unwrap();
    assert_eq!(edges[2] - edges[0], 3.0 * SQUARE_FT);
    assert_eq!(edges[3] - edges[1], 2.0 * SQUARE_FT);
    assert_eq!(editing.terrain().height_at(0.0, 0.0), Some(10.0));

    for (name, squares) in [
        ("North isle", [1, 1]),
        ("!", [1, 1]),
        ("South", [0, 1]),
        ("South", [9, 1]),
    ] {
        assert!(new_land(&at, name, squares).is_err(), "{name} {squares:?}");
    }
    assert_eq!(contents(&at).unwrap().lands.len(), 1);
}

#[test]
fn a_manifest_is_changed_only_to_one_that_will_do() {
    let dir = tempfile::tempdir().unwrap();
    let at = new_package(dir.path(), "keep", "Keep").unwrap();
    let changed = change_manifest(&at, |m| {
        m.name = "The Keep".into();
        m.version = "1.2".parse().unwrap();
        depend_on(m, "props", "0.4".parse().unwrap(), None);
    })
    .unwrap();
    assert_eq!(Package::read(&at).unwrap().manifest, changed);
    assert_eq!(changed.version.to_string(), "1.2");

    let hash = "ab".repeat(32);
    let pin = |m: &mut Manifest| depend_on(m, "props", "0.4".parse().unwrap(), Some(hash.clone()));
    let refused = change_manifest(&at, pin).unwrap_err();
    assert!(refused.contains("only a World does that"), "{refused}");
    let mut world = Package::read(&at).unwrap();
    let settings = serde_json::json!({"name": "Keep"}).as_object().unwrap().clone();
    world.records.insert("world", "settings", settings).unwrap();
    world.write(&at).unwrap();
    let pinned = change_manifest(&at, pin).unwrap();
    assert_eq!(pinned.dependencies.len(), 1, "it's said once");
    assert_eq!(pinned.dependencies[0].hash, Some(hash));

    assert!(change_manifest(&at, |m| m.name = " ".into()).is_err());
    assert!(change_manifest(&at, |m| m.slug = "other".into()).is_err());
    let itself = |m: &mut Manifest| depend_on(m, "keep", "0.1".parse().unwrap(), None);
    assert!(change_manifest(&at, itself).is_err());
    assert_eq!(Package::read(&at).unwrap().manifest, pinned);
}

#[test]
fn installed_packages_are_the_folders_and_zips_that_read() {
    let dir = tempfile::tempdir().unwrap();
    let source = tempfile::tempdir().unwrap();
    for (slug, version) in [("props", "1.10"), ("props", "1.9"), ("inns", "2.0")] {
        let at = new_package(source.path(), slug, slug).unwrap();
        change_manifest(&at, |m| m.version = version.parse().unwrap()).unwrap();
        let release = wanderdelve_source::release::build(&at).unwrap();
        release.write_to(dir.path()).unwrap();
        std::fs::remove_dir_all(&at).unwrap();
    }
    new_package(dir.path(), "a-folder", "A folder").unwrap();
    std::fs::write(dir.path().join("broken.zip"), "no").unwrap();
    let found: Vec<String> = installed(dir.path())
        .iter()
        .map(|(m, _)| format!("{} {}", m.slug, m.version))
        .collect();
    assert_eq!(found, ["a-folder 0.1", "inns 2.0", "props 1.9", "props 1.10"]);
    assert!(installed(&dir.path().join("nowhere")).is_empty());
}

#[test]
fn an_installed_package_is_copied_whole_from_its_release_or_its_folder() {
    let dir = tempfile::tempdir().unwrap();
    let source = wanderdelve_source::testing::fixture_path();
    let zip = wanderdelve_source::release::build(&source)
        .unwrap()
        .write_to(&dir.path().join("packages"))
        .unwrap();
    let package = Package::read(&source).unwrap();
    for (from, to) in [(&zip, "from-zip"), (&source, "from-folder")] {
        let to = dir.path().join(to);
        // One cut short before doesn't get in the way.
        let part = to.join(format!(".{}.part", package.manifest.slug));
        std::fs::create_dir_all(&part).unwrap();
        std::fs::write(part.join("old.json"), "{}").unwrap();
        let at = copy_to_edit(from, &to).unwrap();
        assert_eq!(at, to.join(&package.manifest.slug));
        let copy = Package::read(&at).unwrap();
        assert_eq!(copy.manifest, package.manifest);
        assert_eq!(copy.records, package.records);
        assert_eq!(contents(&at).unwrap(), contents(&source).unwrap());
        assert!(!at.join("old.json").exists());
        assert!(!part.exists());
        assert!(copy_to_edit(from, &to).unwrap_err().contains("there already"));
    }
}

#[test]
fn a_copy_that_fails_leaves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    assert!(copy_to_edit(&dir.path().join("nowhere.zip"), dir.path()).is_err());
    std::fs::write(dir.path().join("broken.zip"), "no").unwrap();
    assert!(copy_to_edit(&dir.path().join("broken.zip"), dir.path()).is_err());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

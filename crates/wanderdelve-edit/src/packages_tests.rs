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

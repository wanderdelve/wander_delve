use crate::Folders;
use crate::folders::FOLDER_NAME;

#[test]
fn a_chosen_root_holds_the_cache_and_logs_too() {
    let dir = tempfile::tempdir().unwrap();
    let folders = Folders::at(dir.path().join("portable"));
    folders.create().unwrap();

    assert_eq!(folders.root(), dir.path().join("portable"));
    assert_eq!(folders.cache(), dir.path().join("portable/cache"));
    assert!(folders.cache().is_dir());
    assert!(folders.logs().is_dir());

    // Making them again leaves them be.
    folders.create().unwrap();
}

#[test]
fn the_standard_root_is_named_by_us_in_the_os_data_folder() {
    let folders = Folders::standard().expect("the tests run with a home folder");
    assert!(folders.root().ends_with(FOLDER_NAME));
    assert!(folders.cache().ends_with(FOLDER_NAME) || folders.cache().ends_with("cache"));
    assert_ne!(folders.root(), folders.cache());
    if cfg!(target_os = "macos") {
        assert!(
            folders
                .root()
                .ends_with("Library/Application Support/WanderDelve")
        );
        assert!(folders.cache().ends_with("Library/Caches/WanderDelve"));
    }
    if cfg!(windows) {
        assert_eq!(folders.cache(), folders.root().join("cache"));
    }
}

#[test]
fn bundled_packages_are_beside_the_program_or_where_delve_bundled_says() {
    let dir = tempfile::tempdir().unwrap();
    let program = dir.path().join("MacOS/wanderdelve");
    std::fs::create_dir_all(dir.path().join("MacOS")).unwrap();
    assert_eq!(crate::folders::bundled(None, &program), None);
    std::fs::create_dir_all(dir.path().join("Resources/bundled")).unwrap();
    assert_eq!(
        crate::folders::bundled(None, &program)
            .unwrap()
            .canonicalize()
            .unwrap(),
        dir.path().join("Resources/bundled").canonicalize().unwrap()
    );
    std::fs::create_dir_all(dir.path().join("MacOS/bundled")).unwrap();
    assert_eq!(
        crate::folders::bundled(None, &program),
        Some(dir.path().join("MacOS/bundled"))
    );
    let mine = std::path::PathBuf::from("/elsewhere");
    assert_eq!(crate::folders::bundled(Some(mine.clone()), &program), Some(mine));
}

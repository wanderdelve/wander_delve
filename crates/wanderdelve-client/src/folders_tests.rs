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

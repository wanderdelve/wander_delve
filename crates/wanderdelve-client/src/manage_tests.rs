use crate::Folders;
use crate::manage;
use crate::worlds_tests::game_in;

#[test]
fn manage_lists_the_games_with_their_worlds_and_whether_they_run() {
    let dir = tempfile::tempdir().unwrap();
    let folders = Folders::at(dir.path());
    assert!(manage::games(&folders).is_empty());
    game_in(dir.path(), "b", "Bravo");
    game_in(dir.path(), "a", "alpha");
    std::fs::create_dir_all(dir.path().join("games/broken")).unwrap();
    std::fs::write(dir.path().join("games/broken/game.toml"), "nonsense").unwrap();

    let rows = manage::games(&folders);
    let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["alpha", "Bravo", "broken"]);
    assert_eq!(rows[0].summary(), "Stopped · small 0.1.0");
    assert_eq!(rows[0].missing(), 0);
    assert_eq!(rows[2].summary(), "Doesn't read");

    let game = rows[0].game.clone().unwrap();
    let _running = game.lock().unwrap();
    let row = manage::row(&folders, &rows[0].folder);
    assert!(row.running);
    assert_eq!(row.summary(), "Running · small 0.1.0");
}

#[test]
fn a_game_is_made_of_an_installed_world() {
    let dir = tempfile::tempdir().unwrap();
    let folders = Folders::at(dir.path());
    let world = game_in(dir.path(), "first", "First");
    let worlds = manage::worlds(&folders);
    assert_eq!(worlds.len(), 1);
    assert_eq!(worlds[0].path, world);

    assert!(manage::make(&folders, "  ", &world).is_err());
    let game = manage::make(&folders, "Second try", &world).unwrap();
    assert_eq!(game.folder, dir.path().join("games/second-try"));
    assert_eq!(manage::games(&folders).len(), 2);
}

#[test]
fn a_missing_package_is_supplied_by_its_zip_but_not_while_the_game_runs() {
    let dir = tempfile::tempdir().unwrap();
    let folders = Folders::at(dir.path());
    let world = game_in(dir.path(), "mine", "Mine");
    let kept = dir.path().join("kept.zip");
    std::fs::copy(&world, &kept).unwrap();
    let mut writable = std::fs::metadata(&world).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    writable.set_readonly(false);
    std::fs::set_permissions(&world, writable).unwrap();
    std::fs::remove_file(&world).unwrap();
    let folder = dir.path().join("games/mine");
    assert_eq!(manage::row(&folders, &folder).missing(), 1);

    let game = wanderdelve_game::Game::read(&folder).unwrap();
    let running = game.lock().unwrap();
    assert!(
        manage::supply(&folders, &folder, &kept)
            .unwrap_err()
            .contains("running")
    );
    drop(running);
    assert!(manage::supply(&folders, &folder, &dir.path().join("none.zip")).is_err());
    manage::supply(&folders, &folder, &kept).unwrap();
    assert_eq!(manage::row(&folders, &folder).missing(), 0);
}

//! The `game` and `players` commands, run as typed on a data folder.

mod support;

use clap::Parser;
use support::game_in;
use wanderdelve_server::cli::{Cli, Command};
use wanderdelve_server::manage_cli;

/// Runs a command as typed, in data folder `root`.
fn run(root: &std::path::Path, args: &[&str]) -> Result<String, String> {
    let root = root.to_str().unwrap();
    let mut words = vec!["wanderdelve-server", args[0], "--root", root];
    words.extend(&args[1..]);
    match Cli::try_parse_from(words).map_err(|e| e.to_string())?.command {
        Command::Game(game) => manage_cli::game(&game),
        other => panic!("not a manage command: {other:?}"),
    }
}

#[test]
fn game_lists_makes_and_shows_the_games() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    assert!(run(root, &["game", "list"]).unwrap().starts_with("No Games in "));
    let world = game_in(root, "first", "First");

    assert_eq!(
        run(root, &["game", "list"]).unwrap(),
        "first: First · Stopped · small 0.1.0"
    );
    let made = run(root, &["game", "new", "Second try", "--world", "small"]).unwrap();
    assert!(made.starts_with("Made Second try in "), "{made}");
    run(
        root,
        &["game", "new", "Third", "--world", world.to_str().unwrap()],
    )
    .unwrap();
    let none = run(root, &["game", "new", "Fourth", "--world", "nowhere"]).unwrap_err();
    assert!(none.starts_with("There's no World nowhere installed"), "{none}");
    assert_eq!(
        run(root, &["game", "list"])
            .unwrap()
            .lines()
            .map(|l| l.split(':').next().unwrap())
            .collect::<Vec<_>>(),
        ["first", "second-try", "third"]
    );

    let shown = run(root, &["game", "show", "first"]).unwrap();
    let lines: Vec<&str> = shown.lines().collect();
    assert_eq!((lines[0], lines[2]), ("First", "Stopped · small 0.1.0"));
    assert!(
        lines[3].starts_with("  small 0.1.0 ") && lines[3].ends_with(" installed"),
        "{shown}"
    );
    let missing = run(root, &["game", "show", "../first"]).unwrap_err();
    assert_eq!(
        missing,
        "There's no Game ../first. The Games are: first, second-try, third."
    );
}

#[test]
fn game_supply_installs_a_missing_package_while_the_game_is_stopped() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let world = game_in(root, "mine", "Mine");
    let kept = root.join("kept.zip");
    std::fs::copy(&world, &kept).unwrap();
    let mut writable = std::fs::metadata(&world).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    writable.set_readonly(false);
    std::fs::set_permissions(&world, writable).unwrap();
    std::fs::remove_file(&world).unwrap();
    assert!(
        run(root, &["game", "list"])
            .unwrap()
            .ends_with(" · missing 1 package")
    );
    assert!(
        run(root, &["game", "show", "mine"])
            .unwrap()
            .ends_with(" MISSING")
    );

    let game = wanderdelve_game::Game::read(&root.join("games/mine")).unwrap();
    let running = game.lock().unwrap();
    let refused = run(root, &["game", "supply", "mine", kept.to_str().unwrap()]).unwrap_err();
    assert!(refused.contains("running"), "{refused}");
    drop(running);
    let supplied = run(root, &["game", "supply", "mine", kept.to_str().unwrap()]).unwrap();
    assert_eq!(supplied, "Supplied it. Stopped · small 0.1.0");
}

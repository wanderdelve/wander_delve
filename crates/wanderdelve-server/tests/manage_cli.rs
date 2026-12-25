//! The `game` and `players` commands, run as typed on a data folder.

mod support;

use clap::Parser;
use support::{game_in, players_in};
use wanderdelve_server::cli::{Cli, Command};
use wanderdelve_server::manage_cli;

/// Runs a command as typed, in data folder `root`.
fn run(root: &std::path::Path, args: &[&str]) -> Result<String, String> {
    let root = root.to_str().unwrap();
    let mut words = vec!["wanderdelve-server", args[0], "--root", root];
    words.extend(&args[1..]);
    match Cli::try_parse_from(words).map_err(|e| e.to_string())?.command {
        Command::Game(game) => manage_cli::game(&game),
        Command::Players(players) => manage_cli::players(&players),
        Command::Cache(cache) => manage_cli::cache(&cache),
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
        "first: First · Stopped · small 0.1"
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
    assert_eq!((lines[0], lines[2]), ("First", "Stopped · small 0.1"));
    assert!(
        lines[3].starts_with("  small 0.1 ") && lines[3].ends_with(" installed"),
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
    std::fs::write(&kept, wanderdelve_game::testing::take_away(&world)).unwrap();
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
    assert_eq!(supplied, "Supplied it. Stopped · small 0.1");
}

#[test]
fn players_lists_bans_deletes_and_restores_a_games_players_and_characters() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    game_in(root, "mine", "Mine");
    assert_eq!(
        run(root, &["players", "list", "mine"]).unwrap(),
        "Joining: trusted, by name alone\nNo one has played yet."
    );
    players_in(
        &root.join("games/mine"),
        &[
            ("Ada", "stock-gameplay:warrior"),
            ("Ada", "stock-gameplay:mage"),
            ("Bob", "stock/mage"),
        ],
    );
    assert_eq!(
        run(root, &["players", "list", "mine"]).unwrap(),
        "Joining: trusted, by name alone\nAda · 2 characters · no password\nBob · 1 character · no password"
    );

    assert_eq!(
        run(root, &["players", "ban", "mine", "bob"]).unwrap(),
        "Bob is banned."
    );
    assert_eq!(
        run(root, &["players", "delete", "mine", "Ada"]).unwrap(),
        "Ada is deleted."
    );
    let listed = run(root, &["players", "list", "mine"]).unwrap();
    assert!(
        listed.contains("Ada · 2 characters · deleted") && listed.contains("Bob · 1 character · banned"),
        "{listed}"
    );
    run(root, &["players", "restore", "mine", "Ada"]).unwrap();
    run(root, &["players", "unban", "mine", "Bob"]).unwrap();
    assert!(!run(root, &["players", "list", "mine"]).unwrap().contains("ed ·"));
    let nobody = run(root, &["players", "ban", "mine", "Cy"]).unwrap_err();
    assert_eq!(nobody, "There's no player Cy in this Game.");

    let characters = run(root, &["players", "characters", "mine", "Ada"]).unwrap();
    let first = characters.lines().next().unwrap();
    assert!(
        first.ends_with(": Warrior · level 1 · not entered yet · 0c · 0 items"),
        "{characters}"
    );
    let id = first.split(':').next().unwrap();
    assert_eq!(
        run(root, &["players", "delete-character", "mine", id]).unwrap(),
        format!("Character {id} is deleted.")
    );
    assert!(
        run(root, &["players", "characters", "mine", "Ada"])
            .unwrap()
            .lines()
            .next()
            .unwrap()
            .ends_with(" · deleted")
    );
    run(root, &["players", "restore-character", "mine", id]).unwrap();
    run(root, &["players", "reset-password", "mine", "Ada"]).unwrap();

    let game = wanderdelve_game::Game::read(&root.join("games/mine")).unwrap();
    let running = game.lock().unwrap();
    assert!(
        run(root, &["players", "ban", "mine", "Bob"])
            .unwrap_err()
            .contains("running")
    );
    drop(running);
}

#[test]
fn players_admin_makes_an_admin_who_has_a_password() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let folder = root.join("games/mine");
    game_in(root, "mine", "Mine");
    players_in(&folder, &[("Ada", "stock-gameplay:warrior")]);
    let made = run(root, &["players", "admin", "mine", "Ada"]).unwrap();
    let password = made
        .strip_prefix("Ada is an admin now, logging in with ")
        .and_then(|rest| rest.strip_suffix('.'))
        .unwrap_or_else(|| panic!("{made}"));
    assert!(
        run(root, &["players", "list", "mine"])
            .unwrap()
            .contains("Ada · 1 character · admin")
    );
    {
        let game = wanderdelve_game::Game::read(&folder).unwrap();
        let saves = wanderdelve_saves::Saves::open(game.save()).unwrap();
        let who = |password: &str| wanderdelve_protocol::login::Credentials {
            name: "Ada".into(),
            password: password.into(),
            ..Default::default()
        };
        assert!(wanderdelve_server::auth::log_in(&saves, &who(password)).is_ok());
    }
    assert_eq!(
        run(root, &["players", "admin", "mine", "ada"]).unwrap(),
        "ada is an admin now.",
        "one with a password keeps it"
    );

    assert_eq!(
        run(
            root,
            &["players", "admin", "mine", "Cy", "--password", "secret-cy"]
        )
        .unwrap(),
        "Cy is an admin now."
    );
    assert_eq!(
        run(root, &["players", "unadmin", "mine", "Ada"]).unwrap(),
        "Ada isn't an admin now."
    );
    let listed = run(root, &["players", "list", "mine"]).unwrap();
    assert!(
        listed.contains("Ada · 1 character\n") && listed.ends_with("Cy · 0 characters · admin"),
        "{listed}"
    );
    let short = run(root, &["players", "admin", "mine", "Di", "--password", "abc"]).unwrap_err();
    assert!(short.contains("6 letters"), "{short}");
}

#[test]
fn players_joining_opens_a_game_with_a_shared_password_and_trusts_it_again() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    game_in(root, "mine", "Mine");
    let made = run(root, &["players", "joining", "mine", "open"]).unwrap();
    assert!(
        made.starts_with("Newcomers join with the shared password ")
            && made.ends_with(" now, then their own."),
        "{made}"
    );
    assert!(
        run(root, &["players", "list", "mine"])
            .unwrap()
            .starts_with("Joining: open")
    );
    assert!(
        run(
            root,
            &["players", "joining", "mine", "open", "--shared-password", "short"]
        )
        .is_err()
    );
    assert_eq!(
        run(
            root,
            &[
                "players",
                "joining",
                "mine",
                "open",
                "--shared-password",
                "letmein1"
            ]
        )
        .unwrap(),
        "Newcomers join with the shared password now, then their own."
    );
    assert_eq!(
        run(root, &["players", "joining", "mine", "trusted"]).unwrap(),
        "Anyone joins by name alone now."
    );
    assert!(run(root, &["players", "joining", "mine", "nobody"]).is_err());
}

#[test]
fn cache_cleans_to_what_the_games_need_and_clears() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    game_in(root, "mine", "Mine");
    let game = wanderdelve_game::Game::read(&root.join("games/mine")).unwrap();
    let (cache, key) = wanderdelve_server::manage::derived_of(&game);
    assert_eq!(cache.dir(), root.join("games/mine/../../cache/derived"));
    let pins = game.file.packages.iter().map(|p| p.hash.as_str());
    assert_eq!(key, wanderdelve_ground::derived::set_key(pins));
    let kind = wanderdelve_ground::derived::PLATE_MESH;
    cache.put(&key, kind, "main_0_0", &vec![1u8; 1000]).unwrap();
    let stray = wanderdelve_ground::derived::set_key(["gone"]);
    cache.put(&stray, kind, "main_0_0", &vec![1u8; 1000]).unwrap();

    assert!(run(root, &["cache", "size"]).unwrap().ends_with(" holds 0.0 MB."));
    let cleaned = run(root, &["cache", "clean"]).unwrap();
    assert!(cleaned.contains(" and 1 release sets;"), "{cleaned}");
    assert!(
        cache.get::<Vec<u8>>(&key, kind, "main_0_0").is_some(),
        "the Game's stays"
    );
    assert!(cache.get::<Vec<u8>>(&stray, kind, "main_0_0").is_none());
    assert!(run(root, &["cache", "clear"]).unwrap().starts_with("Cleared "));
    assert!(cache.get::<Vec<u8>>(&key, kind, "main_0_0").is_none());
}

#[test]
fn manage_calls_on_many_threads_take_turns_with_the_games_lock() {
    let dir = tempfile::tempdir().unwrap();
    game_in(dir.path(), "mine", "Mine");
    let folder = dir.path().join("games/mine");
    players_in(&folder, &[("Ada", "stock-gameplay:warrior")]);
    let threads: Vec<_> = (0..8)
        .map(|_| {
            let folder = folder.clone();
            std::thread::spawn(move || wanderdelve_server::manage::users(&folder))
        })
        .collect();
    for thread in threads {
        assert!(thread.join().unwrap().is_ok(), "none finds it running");
    }
}

#[test]
fn a_player_with_no_password_is_made_an_admin_but_manages_remotely_only_with_one() {
    use wanderdelve_protocol::login::Credentials;
    use wanderdelve_server::auth::{admin_log_in, set_password};
    use wanderdelve_server::manage::{self, Change};
    let dir = tempfile::tempdir().unwrap();
    game_in(dir.path(), "mine", "Mine");
    let folder = dir.path().join("games/mine");
    players_in(&folder, &[("Ada", "stock-gameplay:warrior")]);
    let ada = manage::users(&folder).unwrap().players[0].id;
    manage::change(&folder, &Change::MakeAdmin(ada)).unwrap();
    let player = manage::users(&folder).unwrap().players[0].clone();
    assert!(player.admin && !player.has_password);
    let game = wanderdelve_game::Game::read(&folder).unwrap();
    let saves = wanderdelve_saves::Saves::open(game.save()).unwrap();
    let login = |password: &str| Credentials {
        name: "Ada".into(),
        password: password.into(),
        ..Default::default()
    };
    assert!(
        admin_log_in(&saves, &login("")).is_err(),
        "no password, no remote login"
    );
    set_password(&saves, "Ada", "secret1").unwrap();
    assert_eq!(admin_log_in(&saves, &login("secret1")).unwrap(), ada);
}

#[test]
fn game_export_and_import_move_a_stopped_game_to_another_data_folder() {
    let here = tempfile::tempdir().unwrap();
    game_in(here.path(), "mine", "Mine");
    players_in(
        &here.path().join("games/mine"),
        &[("Ada", "stock-gameplay:warrior")],
    );
    let zip = here.path().join("mine.zip");
    let zip = zip.to_str().unwrap();
    assert_eq!(
        run(here.path(), &["game", "export", "mine", zip]).unwrap(),
        format!("Wrote mine to {zip}.")
    );
    let there = tempfile::tempdir().unwrap();
    assert_eq!(
        run(there.path(), &["game", "import", zip]).unwrap(),
        "Imported it. Stopped · small 0.1"
    );
    let again = run(there.path(), &["game", "import", zip]).unwrap_err();
    assert!(again.contains("is there already"), "{again}");
    assert!(
        run(there.path(), &["players", "list", "mine"])
            .unwrap()
            .contains("Ada")
    );
}

#[test]
fn players_joining_invite_lists_and_revokes_invites() {
    let dir = tempfile::tempdir().unwrap();
    game_in(dir.path(), "mine", "Mine");
    let folder = dir.path().join("games/mine");
    assert_eq!(
        run(dir.path(), &["players", "joining", "mine", "invite"]).unwrap(),
        "Newcomers join with an invite's code now."
    );
    wanderdelve_server::manage::make_invite(&folder).unwrap();
    let listed = run(dir.path(), &["players", "list", "mine"]).unwrap();
    assert!(listed.starts_with("Joining: by invite"), "{listed}");
    assert!(listed.ends_with(" · not claimed"), "{listed}");
    assert!(listed.contains("Invite 1 · made "), "{listed}");
    assert_eq!(
        run(dir.path(), &["players", "revoke-invite", "mine", "1"]).unwrap(),
        "Took back invite 1."
    );
    assert!(
        !run(dir.path(), &["players", "list", "mine"])
            .unwrap()
            .contains("Invite")
    );
}

#[test]
fn game_upgrade_moves_a_stopped_game_to_the_newest_world_and_keeps_its_characters() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    game_in(root, "mine", "Mine");
    let folder = root.join("games/mine");
    players_in(&folder, &[("Ada", "stock-gameplay:warrior")]);
    let none = run(root, &["game", "upgrade", "mine"]).unwrap_err();
    assert_eq!(none, "Mine is made of the newest packages installed");
    assert!(!folder.join("before-upgrade").exists());

    wanderdelve_game::testing::newer_small(root, "0.2", &[]);
    {
        let game = wanderdelve_game::Game::read(&folder).unwrap();
        let _running = game.lock().unwrap();
        let refused = run(root, &["game", "upgrade", "mine", "--yes"]).unwrap_err();
        assert_eq!(refused, "the Game Mine is running");
    }
    let preview = run(root, &["game", "upgrade", "mine"]).unwrap();
    assert_eq!(
        preview,
        "It would move:\n  small 0.1 to 0.2\nIts characters stay as they are.\nRun it again with --yes to upgrade it."
    );
    assert!(
        !folder.join("before-upgrade").exists(),
        "a preview changes nothing"
    );
    let said = run(root, &["game", "upgrade", "mine", "--yes"]).unwrap();
    assert!(
        said.starts_with(
            "Upgraded it:\n  small 0.1 to 0.2\nIts characters stay as they are.\nIt's kept as it was in "
        ),
        "{said}"
    );
    let players = |folder: &std::path::Path| {
        let saves = wanderdelve_saves::Saves::open(folder.join("save.sqlite")).unwrap();
        saves.players().unwrap().iter().map(|p| p.characters).sum::<i64>()
    };
    assert_eq!(players(&folder), 1);
    let kept = folder.join("before-upgrade");
    assert_eq!(players(&kept), 1);
    let version = |folder: &std::path::Path| {
        let game = wanderdelve_game::Game::read(folder).unwrap();
        game.world_pin().unwrap().version.to_string()
    };
    assert_eq!((version(&folder), version(&kept)), ("0.2".into(), "0.1".into()));

    // The next takes the kept one's place, and only its own Games are listed.
    wanderdelve_game::testing::newer_small(root, "0.3", &[]);
    run(root, &["game", "upgrade", "mine", "--yes"]).unwrap();
    assert_eq!((version(&folder), version(&kept)), ("0.3".into(), "0.2".into()));
    assert_eq!(
        run(root, &["game", "list"]).unwrap(),
        "mine: Mine · Stopped · small 0.3"
    );
}

#[test]
fn game_upgrade_leaves_a_game_as_it_was_when_the_new_world_doesnt_load() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    game_in(root, "mine", "Mine");
    let toml = root.join("games/mine/game.toml");
    let was = std::fs::read_to_string(&toml).unwrap();
    let newer = wanderdelve_game::testing::newer_small(root, "0.2", &[]);
    let mut bytes = wanderdelve_game::testing::take_away(&newer);
    // Its manifest reads, but its records don't.
    let at = bytes
        .windows(6)
        .position(|w| w == b"SQLite")
        .unwrap_or(bytes.len() / 2);
    bytes[at] ^= 0xff;
    std::fs::write(&newer, bytes).unwrap();
    assert!(run(root, &["game", "upgrade", "mine"]).is_err());
    assert!(run(root, &["game", "upgrade", "mine", "--yes"]).is_err());
    assert_eq!(std::fs::read_to_string(&toml).unwrap(), was);
    assert!(!root.join("games/mine/before-upgrade").exists());
}

#[test]
fn a_game_in_an_older_format_says_so_and_upgrade_tries_its_format_first() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    wanderdelve_game::testing::old_game(root, "mine", "Mine");
    let listed = run(root, &["game", "list"]).unwrap();
    assert!(listed.ends_with("· in an older format"), "{listed}");
    let shown = run(root, &["game", "show", "mine"]).unwrap();
    assert!(
        shown.contains("In an older format: upgrade it to upgrade small 1.0."),
        "{shown}"
    );
    // There's no older format this app upgrades yet, so the made-up one isn't.
    let refused = run(root, &["game", "upgrade", "mine"]).unwrap_err();
    assert!(refused.contains("nothing upgrades"), "{refused}");
    assert!(!root.join("games/mine/before-upgrade").exists());
}

#[test]
fn game_upgrade_moves_a_game_in_an_older_format_to_the_newest_world_in_one_run() {
    use wanderdelve_game::installed::Packages;
    use wanderdelve_game::testing::{STEPS, newer_small, old_game};
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    old_game(root, "mine", "Mine");
    let folder = root.join("games/mine");
    let installed = Packages::with_steps(wanderdelve_server::manage::packages_dir(root), STEPS);
    let version = || {
        let game = wanderdelve_game::Game::read(&folder).unwrap();
        game.world_pin().unwrap().version.to_string()
    };

    // With no newer World, the formats are all there is to it.
    let said = manage_cli::upgrade(root, &installed, &folder, true).unwrap();
    assert!(
        said.starts_with("Upgraded small 1.0 to this app's formats.\n"),
        "{said}"
    );
    assert!(said.contains("\nIt's kept as it was in "), "{said}");
    assert_eq!(version(), "1.0");

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    old_game(root, "mine", "Mine");
    let folder = root.join("games/mine");
    let installed = Packages::with_steps(wanderdelve_server::manage::packages_dir(root), STEPS);
    newer_small(root, "1.1", &[]);
    let said = manage_cli::upgrade(root, &installed, &folder, true).unwrap();
    assert!(
        said.starts_with("Upgraded small 1.0 to this app's formats.\n"),
        "{said}"
    );
    assert!(
        said.contains("\nUpgraded it:\n  small 1.0 to 1.1\n"),
        "and then to the newest World: {said}"
    );
    let game = wanderdelve_game::Game::read(&folder).unwrap();
    assert_eq!(game.world_pin().unwrap().version.to_string(), "1.1");
    assert!(
        wanderdelve_server::manage::row(root, &folder)
            .format_upgrade
            .is_none()
    );
}

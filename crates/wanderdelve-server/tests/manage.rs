//! Manage's model: the Games in a data folder, and their players.

mod support;

use support::{game_in, players_in};
use wanderdelve_server::manage;

#[test]
fn manage_lists_the_games_with_their_worlds_and_whether_they_run() {
    let dir = tempfile::tempdir().unwrap();
    assert!(manage::games(dir.path()).is_empty());
    game_in(dir.path(), "b", "Bravo");
    game_in(dir.path(), "a", "alpha");
    std::fs::create_dir_all(dir.path().join("games/broken")).unwrap();
    std::fs::write(dir.path().join("games/broken/game.toml"), "nonsense").unwrap();

    let rows = manage::games(dir.path());
    let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["alpha", "Bravo", "broken"]);
    assert_eq!(rows[0].summary(), "Stopped · small 0.1");
    assert_eq!(rows[0].missing(), 0);
    assert_eq!(rows[2].summary(), "Doesn't read");

    let game = rows[0].game.clone().unwrap();
    let _running = game.lock().unwrap();
    let row = manage::row(dir.path(), &rows[0].folder);
    assert!(row.running);
    assert_eq!(row.summary(), "Running · small 0.1");
}

#[test]
fn a_game_whose_save_doesnt_read_shows_why_by_its_name() {
    let dir = tempfile::tempdir().unwrap();
    game_in(dir.path(), "mine", "Mine");
    let folder = dir.path().join("games/mine");
    let game = wanderdelve_game::Game::read(&folder).unwrap();
    std::fs::write(game.save(), "not a database").unwrap();
    let row = manage::row(dir.path(), &folder);
    assert_eq!(
        (row.name.as_str(), row.summary().as_str()),
        ("Mine", "Doesn't read")
    );
    let why = row.game.unwrap_err();
    assert!(why.starts_with("Its save doesn't read: "), "{why}");
    let broken = dir.path().join("games/broken");
    std::fs::create_dir_all(&broken).unwrap();
    std::fs::write(broken.join("game.toml"), "nonsense").unwrap();
    let why = manage::row(dir.path(), &broken).game.unwrap_err();
    assert!(why.starts_with("Its game.toml doesn't read: "), "{why}");
}

#[test]
fn a_game_is_made_of_an_installed_world() {
    let dir = tempfile::tempdir().unwrap();
    let world = game_in(dir.path(), "first", "First");
    let worlds = manage::worlds(dir.path());
    assert_eq!(worlds.len(), 1);
    assert_eq!(worlds[0].path, world);

    assert!(manage::make(dir.path(), "  ", &world).is_err());
    let game = manage::make(dir.path(), "Second try", &world).unwrap();
    assert_eq!(game.folder, dir.path().join("games/second-try"));
    assert_eq!(manage::games(dir.path()).len(), 2);
}

#[test]
fn a_missing_package_is_supplied_by_its_zip_but_not_while_the_game_runs() {
    let dir = tempfile::tempdir().unwrap();
    let world = game_in(dir.path(), "mine", "Mine");
    let kept = dir.path().join("kept.zip");
    std::fs::write(&kept, wanderdelve_game::testing::take_away(&world)).unwrap();
    let folder = dir.path().join("games/mine");
    assert_eq!(manage::row(dir.path(), &folder).missing(), 1);

    let game = wanderdelve_game::Game::read(&folder).unwrap();
    let running = game.lock().unwrap();
    assert!(
        manage::supply(dir.path(), &folder, &kept)
            .unwrap_err()
            .contains("running")
    );
    drop(running);
    assert!(manage::supply(dir.path(), &folder, &dir.path().join("none.zip")).is_err());
    manage::supply(dir.path(), &folder, &kept).unwrap();
    assert_eq!(manage::row(dir.path(), &folder).missing(), 0);
}

/// A Game in `dir` whose save has Ada with two characters and Bob with one.
fn game_with_players(dir: &std::path::Path) -> std::path::PathBuf {
    game_in(dir, "mine", "Mine");
    let folder = dir.join("games/mine");
    players_in(
        &folder,
        &[
            ("Ada", "stock/death-knight"),
            ("Ada", "stock/death-knight"),
            ("Bob", "stock/death-knight"),
        ],
    );
    folder
}

#[test]
fn a_stopped_games_players_are_deleted_banned_and_restored() {
    use manage::Change;
    use wanderdelve_protocol::login::Mode;
    let dir = tempfile::tempdir().unwrap();
    let folder = game_with_players(dir.path());
    let users = manage::users(&folder).unwrap();
    assert_eq!(users.mode, Mode::Trusted);
    let names: Vec<(&str, i64)> = users
        .players
        .iter()
        .map(|p| (p.name.as_str(), p.characters))
        .collect();
    assert_eq!(names, [("Ada", 2), ("Bob", 1)]);
    let (ada, bob) = (users.players[0].id, users.players[1].id);

    manage::change(&folder, &Change::Ban(bob)).unwrap();
    manage::change(&folder, &Change::DeletePlayer(ada)).unwrap();
    let users = manage::users(&folder).unwrap();
    assert!(users.players[0].deleted_at.is_some() && users.players[1].banned_at.is_some());
    manage::change(&folder, &Change::RestorePlayer(ada)).unwrap();
    manage::change(&folder, &Change::Unban(bob)).unwrap();
    assert!(
        manage::users(&folder)
            .unwrap()
            .players
            .iter()
            .all(|p| p.deleted_at.is_none() && p.banned_at.is_none())
    );

    let characters = manage::characters(&folder, ada).unwrap();
    assert_eq!(characters.len(), 2);
    assert_eq!(manage::character_title(&characters[0]), "Death knight · level 1");
    assert_eq!(
        manage::character_line(&characters[0]),
        "not entered yet · 0c · 0 items"
    );
    manage::change(&folder, &Change::DeleteCharacter(characters[0].id)).unwrap();
    let characters = manage::characters(&folder, ada).unwrap();
    assert!(manage::character_line(&characters[0]).ends_with("deleted"));

    assert!(manage::change(&folder, &Change::Open("short".into())).is_err());
    manage::change(&folder, &Change::Open("letmein1".into())).unwrap();
    assert_eq!(manage::users(&folder).unwrap().mode, Mode::Open);
    manage::change(&folder, &Change::Trusted).unwrap();
    assert_eq!(manage::users(&folder).unwrap().mode, Mode::Trusted);

    let game = wanderdelve_game::Game::read(&folder).unwrap();
    let _running = game.lock().unwrap();
    assert!(manage::users(&folder).is_err());
    assert!(manage::change(&folder, &Change::Ban(bob)).is_err());
}

#[test]
fn a_stopped_games_problem_reports_are_read_and_marked_done() {
    use manage::Change;
    let dir = tempfile::tempdir().unwrap();
    let folder = game_with_players(dir.path());
    let game = wanderdelve_game::Game::read(&folder).unwrap();
    {
        let saves = wanderdelve_saves::Saves::open(game.save()).unwrap();
        let report = |note: &str| wanderdelve_saves::Report {
            filed_at: "2026-12-10T10:00:00Z".into(),
            player: "Ada".into(),
            kind: "bug".into(),
            note: note.into(),
            ..Default::default()
        };
        saves
            .file_report(&report("first"), Some(b"\xFF\xD8\xFF"))
            .unwrap();
        saves.file_report(&report("second"), None).unwrap();
    }
    let notes = |folder| -> Vec<String> {
        manage::reports(folder)
            .unwrap()
            .into_iter()
            .map(|r| r.note)
            .collect()
    };
    assert_eq!(notes(&folder), ["second", "first"]);
    let second = manage::reports(&folder).unwrap()[0].id;
    manage::change(&folder, &Change::ReportDone(second)).unwrap();
    assert_eq!(notes(&folder), ["first", "second"]);
    manage::change(&folder, &Change::ReportOpen(second)).unwrap();
    assert_eq!(notes(&folder), ["second", "first"]);
    let first = manage::reports(&folder).unwrap()[1].id;
    assert_eq!(
        manage::report_screenshot(&folder, first).unwrap().as_deref(),
        Some(&b"\xFF\xD8\xFF"[..])
    );
    assert_eq!(manage::report_screenshot(&folder, second).unwrap(), None);

    let _running = game.lock().unwrap();
    assert!(manage::reports(&folder).is_err());
}

#[test]
fn warming_a_game_keeps_every_plates_mesh_in_its_cache() {
    let dir = tempfile::tempdir().unwrap();
    let fixture =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../wanderdelve-source/testdata/package");
    let release = wanderdelve_source::release::build(&fixture).unwrap();
    let items = wanderdelve_source::release::build(
        &wanderdelve_source::testing::stock_folder().join("stock-gameplay"),
    )
    .unwrap();
    let packages = wanderdelve_game::installed::Packages::new(dir.path().join("packages"));
    packages.install(&items.bytes, None).unwrap();
    for sample in ["stock-audio", "stock-objects"] {
        let made = wanderdelve_source::release::build(&wanderdelve_source::testing::folder().join(sample));
        packages.install(&made.unwrap().bytes, None).unwrap();
    }
    let world = packages.install(&release.bytes, None).unwrap();
    manage::make(dir.path(), "Fixture", &world).unwrap();
    let folder = dir.path().join("games/fixture");

    let seen = std::sync::Mutex::new(Vec::new());
    let plates = manage::warm(&folder, &|land, done, of| {
        seen.lock().unwrap().push((land.to_string(), done, of));
    })
    .unwrap();
    assert!(plates > 0);
    let seen = seen.into_inner().unwrap();
    assert_eq!(
        seen.last().map(|(_, done, of)| (*done, *of)),
        Some((plates, plates))
    );
    let cache = manage::cache_in(dir.path());
    assert!(cache.size() > 0);
    let game = wanderdelve_game::Game::read(&folder).unwrap();
    let (_, key) = manage::derived_of(&game);
    let kind = wanderdelve_ground::derived::PLATE_MESH;
    let kept = format!("{}-v{}", kind.name, kind.version);
    let entries = std::fs::read_dir(cache.dir().join(&key).join(kept))
        .unwrap()
        .count();
    assert_eq!(entries, plates);

    let _running = game.lock().unwrap();
    assert!(
        manage::warm(&folder, &|_, _, _| {})
            .unwrap_err()
            .contains("running")
    );
}

#[test]
fn a_stopped_games_invites_are_made_listed_and_revoked_till_claimed() {
    use wanderdelve_protocol::login::{Credentials, Mode};
    let dir = tempfile::tempdir().unwrap();
    game_in(dir.path(), "mine", "Mine");
    let folder = dir.path().join("games/mine");
    manage::change(&folder, &manage::Change::ByInvite).unwrap();
    let kept = manage::make_invite(&folder).unwrap();
    let claimed = manage::make_invite(&folder).unwrap();
    let users = manage::users(&folder).unwrap();
    assert_eq!(users.mode, Mode::Invite);
    assert_eq!(users.invites.len(), 2);
    assert!(users.invites.iter().all(|i| i.claimed_by.is_none()));
    {
        let game = wanderdelve_game::Game::read(&folder).unwrap();
        let saves = wanderdelve_saves::Saves::open(game.save()).unwrap();
        let ada = Credentials {
            name: "Ada".into(),
            password: claimed.clone(),
            ..Default::default()
        };
        wanderdelve_server::auth::log_in(&saves, &ada).unwrap();
    }
    let invites = manage::users(&folder).unwrap().invites;
    let (first, second) = (invites[0].id, invites[1].id);
    assert_eq!(invites[1].claimed_by.as_deref(), Some("Ada"));
    assert_eq!(
        manage::change(&folder, &manage::Change::RevokeInvite(second)).unwrap_err(),
        manage::CLAIMED
    );
    manage::change(&folder, &manage::Change::RevokeInvite(first)).unwrap();
    let left = manage::users(&folder).unwrap().invites;
    assert_eq!(left.len(), 1, "the unclaimed one's gone");
    let game = wanderdelve_game::Game::read(&folder).unwrap();
    let saves = wanderdelve_saves::Saves::open(game.save()).unwrap();
    let bob = Credentials {
        name: "Bob".into(),
        password: kept,
        ..Default::default()
    };
    assert!(
        wanderdelve_server::auth::log_in(&saves, &bob).is_err(),
        "a revoked code lets no one in"
    );
}

#[test]
fn a_game_in_an_older_format_is_upgraded_with_its_packages_and_kept_as_it_was() {
    use wanderdelve_game::installed::Packages;
    use wanderdelve_game::testing::{STEPS, old_game};
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let old_world = old_game(root, "mine", "Mine");
    let folder = root.join("games/mine");
    drop(wanderdelve_saves::Saves::open(folder.join("save.sqlite")).unwrap());
    let toml = std::fs::read_to_string(folder.join("game.toml")).unwrap();

    let row = manage::row(root, &folder);
    let up = row.format_upgrade.clone().expect("it's in an older format");
    assert_eq!(up.to_string(), "small 1.0");
    assert!(!up.game_file && !up.save);
    assert_eq!(row.missing(), 0, "an old release is there, to be upgraded");
    assert_eq!(
        manage::players_need(&up).unwrap().split('.').next().unwrap(),
        "Players need the upgraded small 1"
    );

    let installed = Packages::with_steps(manage::packages_dir(root), STEPS);
    {
        let game = wanderdelve_game::Game::read(&folder).unwrap();
        let _running = game.lock().unwrap();
        let refused = manage::upgrade_format_with(&installed, &folder).unwrap_err();
        assert_eq!(refused, "the Game Mine is running");
    }
    let done = manage::upgrade_format_with(&installed, &folder).unwrap();
    assert_eq!(done, up);
    let game = wanderdelve_game::Game::read(&folder).unwrap();
    let pin = game.world_pin().unwrap();
    let new = installed
        .list()
        .into_iter()
        .find(|p| p.manifest.slug == "small")
        .unwrap();
    assert_eq!(pin.hash, wanderdelve_source::release::hash_of(&new.path).unwrap());
    assert_eq!(pin.version.to_string(), "1.0", "the version's kept");
    assert!(old_world.is_file(), "the old release stays till it's removed");
    let kept = folder.join("before-upgrade");
    assert_eq!(std::fs::read_to_string(kept.join("game.toml")).unwrap(), toml);
    assert!(kept.join("save.sqlite").is_file());
    assert!(manage::row(root, &folder).format_upgrade.is_none());
    let again = manage::upgrade_format_with(&installed, &folder).unwrap_err();
    assert_eq!(again, "Mine is in this app's formats already");
}

#[test]
fn a_game_whose_upgraded_packages_dont_load_is_left_as_it_was() {
    use wanderdelve_formats::Step;
    use wanderdelve_game::installed::Packages;
    use wanderdelve_game::testing::old_game;
    const BREAKS: &[Step] = &[Step {
        from: 0,
        apply: |raw| {
            raw.manifest.remove("dependencies");
            raw.manifest.insert(
                "dependencies".into(),
                serde_json::json!([{"slug": "gone", "version": "1.0"}]),
            );
            Ok(())
        },
    }];
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    old_game(root, "mine", "Mine");
    let folder = root.join("games/mine");
    let toml = std::fs::read_to_string(folder.join("game.toml")).unwrap();
    let installed = Packages::with_steps(manage::packages_dir(root), BREAKS);
    assert!(manage::upgrade_format_with(&installed, &folder).is_err());
    assert_eq!(std::fs::read_to_string(folder.join("game.toml")).unwrap(), toml);
    assert!(!folder.join("before-upgrade").exists());
}

#[test]
fn old_releases_go_once_no_game_is_made_from_them() {
    use wanderdelve_game::installed::Packages;
    use wanderdelve_game::testing::{STEPS, old_game};
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let old_world = old_game(root, "mine", "Mine");
    let other = root.join("games/other");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::copy(root.join("games/mine/game.toml"), other.join("game.toml")).unwrap();
    let installed = Packages::with_steps(manage::packages_dir(root), STEPS);
    let up = manage::upgrade_format_with(&installed, &root.join("games/mine")).unwrap();
    let old: Vec<_> = up.packages.iter().map(|o| o.path.clone()).collect();
    assert_eq!(old, std::slice::from_ref(&old_world));
    assert_eq!(
        manage::remove_old(root, &old).unwrap(),
        0,
        "the other Game's made from it"
    );
    assert!(old_world.is_file());
    manage::upgrade_format_with(&installed, &other).unwrap();
    assert_eq!(manage::remove_old(root, &old).unwrap(), 1);
    assert!(!old_world.exists());
    assert_eq!(installed.list().len(), 1);
}

/// Installs version `version` of a small World with these records in `root/packages/`, giving its
/// release.
fn small_release(
    root: &std::path::Path,
    version: &str,
    records: &[(&str, &str, serde_json::Value)],
) -> std::path::PathBuf {
    use wanderdelve_source::{Manifest, Package};
    let mut manifest = Manifest::new("small", "Small");
    manifest.version = version.parse().unwrap();
    let mut package = Package::new(manifest);
    let settings = serde_json::json!({"name": "Small world"});
    package
        .records
        .insert("world", "settings", settings.as_object().unwrap().clone())
        .unwrap();
    for (kind, id, record) in records {
        package
            .records
            .insert(kind, id, record.as_object().unwrap().clone())
            .unwrap();
    }
    let src = root.join("src").join(format!("small-{version}"));
    package.write(&src).unwrap();
    let release = wanderdelve_source::release::build(&src).unwrap();
    wanderdelve_game::installed::Packages::new(manage::packages_dir(root))
        .install(&release.bytes, None)
        .unwrap()
}

#[test]
fn a_game_moved_to_a_newer_world_says_what_it_does_to_its_characters_then_does_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let flag = |id: &str| serde_json::json!({"id": id, "name": id});
    let world = small_release(
        root,
        "0.1",
        &[("flags", "rang", flag("rang")), ("flags", "met", flag("met"))],
    );
    let folder = root.join("games/mine");
    let game =
        wanderdelve_game::Game::of_world(&folder, "Mine", &world, &manage::packages_dir(root)).unwrap();
    game.write().unwrap();
    players_in(&folder, &[("nev", "knight")]);
    let save = folder.join("save.sqlite");
    let id = {
        let saves = wanderdelve_saves::Saves::open(&save).unwrap();
        manage::check_matched(&game, &saves).unwrap();
        assert_eq!(
            saves.matched_world().unwrap().as_deref(),
            Some("small 0.1"),
            "a new save is noted as matched"
        );
        let id = saves.character_ids().unwrap()[0];
        saves.save_flag(id, "rang", true).unwrap();
        saves.save_flag(id, "met", true).unwrap();
        id
    };
    small_release(
        root,
        "0.2",
        &[
            ("flags", "bell", flag("bell")),
            (
                "upgrades",
                "0-2",
                serde_json::json!({"id": "0-2", "version": "0.2", "flags": {"met": [{"flag": "bell"}]}}),
            ),
        ],
    );

    let preview = manage::upgrade_preview(root, &folder).unwrap();
    assert_eq!(preview.moved[0].to_string(), "small 0.1 to 0.2");
    assert_eq!(
        preview.summary(),
        [
            "What the new World doesn't have set aside, till it has it again: 1 character",
            "Things turned into what the World has in their place: 1 character"
        ]
    );
    let saves = wanderdelve_saves::Saves::open(&save).unwrap();
    assert_eq!(
        saves.character(id).unwrap().unwrap().flags.len(),
        2,
        "a preview changes nothing"
    );
    assert_eq!(saves.hidden().unwrap(), []);
    drop(saves);
    assert!(!folder.join(".upgrade-preview.sqlite").exists());

    let done = manage::upgrade(root, &folder).unwrap();
    assert_eq!(done.summary(), preview.summary());
    let saves = wanderdelve_saves::Saves::open(&save).unwrap();
    assert_eq!(saves.character(id).unwrap().unwrap().flags, ["bell"]);
    assert_eq!(saves.hidden().unwrap()[0].thing, "rang");
    assert_eq!(saves.matched_world().unwrap().as_deref(), Some("small 0.2"));
    let game = wanderdelve_game::Game::read(&folder).unwrap();
    manage::check_matched(&game, &saves).unwrap();
    let kept = wanderdelve_saves::Saves::open(folder.join("before-upgrade/save.sqlite")).unwrap();
    assert_eq!(
        kept.character(id).unwrap().unwrap().flags.len(),
        2,
        "kept as it was"
    );

    saves.set_matched_world("small 0.1").unwrap();
    let refused = manage::check_matched(&game, &saves).unwrap_err();
    assert!(
        refused.contains("last matched against small 0.1, not small 0.2"),
        "{refused}"
    );
    assert!(refused.contains("upgrade Mine in Manage"), "{refused}");
}

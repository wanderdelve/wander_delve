use egui_kittest::kittest::Queryable;
use wanderdelve_game::sources::Sources;

use crate::App;
use crate::screens::manage::ManageScreen;
use crate::testing::{self, click, fresh};
use crate::worlds_tests::{game_in, newer_small};

/// What the screens share, with the files in `dir`.
fn fresh_at(dir: &std::path::Path) -> crate::Shared {
    let mut shared = crate::Shared::new(crate::Folders::at(dir), crate::Options::default());
    shared.find_lan = false;
    shared.lan_port = 0;
    shared
}

#[test]
fn manage_lists_games_and_makes_a_new_one_of_an_installed_world() {
    let (data, shared) = fresh();
    game_in(data.path(), "first", "First");
    let mut harness = testing::harness(App::new(ManageScreen::default(), shared));
    assert!(harness.query_by_label_contains("First").is_some());

    click(&mut harness, "+ New Game");
    assert!(harness.query_by_label_contains("Small 0.1").is_some());
    assert!(testing::disabled(&harness, "Make it"), "it needs a name");
    let field = harness.get_by_label("Its name");
    field.focus();
    field.type_text("Second");
    harness.run_steps(2);
    click(&mut harness, "Make it");
    assert!(data.path().join("games/second/game.toml").is_file());
    assert!(harness.query_by_label_contains("World small 0.1").is_some());
    assert!(harness.query_by_label("installed").is_some());
}

#[test]
fn a_running_game_is_shown_but_not_changed_and_a_missing_package_asks_for_its_zip() {
    let (data, shared) = fresh();
    let world = game_in(data.path(), "mine", "Mine");
    let game = wanderdelve_game::Game::read(&data.path().join("games/mine")).unwrap();
    let running = game.lock().unwrap();
    let mut harness = testing::harness(App::new(ManageScreen::default(), shared));
    harness.get_by_label_contains("Mine ").click();
    testing::settle(&mut harness);
    assert!(harness.query_by_label_contains("It's running").is_some());
    drop(running);

    wanderdelve_game::testing::take_away(&world);
    // Coming back to Manage reads the Games again.
    let mut harness = testing::harness(App::new(ManageScreen::default(), fresh_at(data.path())));
    harness.get_by_label_contains("Mine ").click();
    testing::settle(&mut harness);
    assert!(harness.query_by_label("missing").is_some());
    assert!(harness.query_by_label("Supply zip…").is_some());
    assert!(
        testing::disabled(&harness, "Export…"),
        "not without every package"
    );
}

#[test]
fn a_game_in_an_older_format_is_upgraded_and_its_old_releases_removed() {
    let (data, shared) = fresh();
    let old_world = wanderdelve_game::testing::old_game(data.path(), "mine", "Mine");
    let steps = wanderdelve_game::testing::STEPS;
    let mut harness = testing::harness(App::new(ManageScreen::with_steps(steps), shared));
    pick(&mut harness, "Mine");
    testing::wait_for(&mut harness, "It's in an older format: small 1.0.");
    assert!(harness.query_by_label("in an older format").is_some());
    click_when_ready(&mut harness, "Upgrade to this app's format");
    testing::wait_until_shows(&mut harness, "Upgraded small 1.0 to this app's formats.");
    assert!(
        harness
            .query_by_label_contains("Players need the upgraded small 1.0.")
            .is_some()
    );
    assert!(
        harness
            .query_by_label_contains("It's in an older format")
            .is_none()
    );
    assert!(old_world.is_file());
    click_when_ready(&mut harness, "Remove the old releases");
    testing::wait_until_shows(&mut harness, "Removed 1 old release.");
    assert!(!old_world.exists());
    let kept = data.path().join("games/mine/before-upgrade/game.toml");
    assert!(kept.is_file());
}

#[test]
fn a_world_in_an_older_format_is_upgraded_to_make_a_game_of() {
    let (data, shared) = fresh();
    let packages = wanderdelve_game::packages_dir(data.path());
    let src = data.path().join("src");
    wanderdelve_game::testing::old_release(&src, &packages, "small", true, vec![]);
    let steps = wanderdelve_game::testing::STEPS;
    let mut harness = testing::harness(App::new(ManageScreen::with_steps(steps), shared));
    click(&mut harness, "+ New Game");
    testing::wait_for(&mut harness, "IN AN OLDER FORMAT");
    assert!(harness.query_by_label("small 1.0").is_some());
    assert!(
        harness
            .query_by_label_contains("There are no Worlds installed")
            .is_some()
    );
    click_when_ready(&mut harness, "Upgrade");
    testing::wait_until_shows(&mut harness, "Upgraded small 1.0 to this app's format.");
    assert!(harness.query_by_label("upgraded").is_some());
    click_when_ready(&mut harness, "Remove the old release");
    assert!(harness.query_by_label("IN AN OLDER FORMAT").is_none());
    assert!(
        harness.query_by_label("Upgraded 1.0").is_some(),
        "the World can be picked"
    );
}

#[test]
fn a_package_this_app_cant_upgrade_says_why() {
    let (data, shared) = fresh();
    let packages = wanderdelve_game::packages_dir(data.path());
    let src = data.path().join("src");
    wanderdelve_game::testing::old_release(&src, &packages, "small", true, vec![]);
    let mut harness = testing::harness(App::new(ManageScreen::default(), shared));
    click(&mut harness, "+ New Game");
    click_when_ready(&mut harness, "Upgrade");
    testing::wait_until_shows(&mut harness, "It wasn't upgraded");
}

#[test]
fn a_game_in_an_older_format_this_app_cant_upgrade_says_why() {
    let (data, shared) = fresh();
    wanderdelve_game::testing::old_game(data.path(), "mine", "Mine");
    let mut harness = testing::harness(App::new(ManageScreen::default(), shared));
    pick(&mut harness, "Mine");
    click_when_ready(&mut harness, "Upgrade to this app's format");
    testing::wait_until_shows(&mut harness, "It wasn't upgraded");
    assert!(harness.query_by_label_contains("nothing upgrades").is_some());
}

#[test]
fn the_users_tab_bans_a_player_and_deletes_a_character() {
    let (data, shared) = fresh();
    game_in(data.path(), "mine", "Mine");
    let folder = data.path().join("games/mine");
    let saves = wanderdelve_saves::Saves::open(folder.join("save.sqlite")).unwrap();
    saves
        .create_character(&wanderdelve_protocol::create::NewCharacter {
            player: "Ada".into(),
            origin: "stock-gameplay:human".into(),
            class: "stock-gameplay:warrior".into(),
            ..Default::default()
        })
        .unwrap();
    saves
        .set_admin(saves.player("Ada").unwrap().unwrap().0, true)
        .unwrap();
    drop(saves);
    let mut harness = testing::harness(App::new(ManageScreen::default(), shared));
    harness.get_by_label_contains("Mine ").click();
    testing::settle(&mut harness);
    assert!(!testing::disabled(&harness, "Export…"), "a stopped Game exports");
    click(&mut harness, "Users and characters");
    testing::wait_until_shows(&mut harness, "Trusted");
    assert!(
        harness
            .query_by_label_contains("admin on this machine · 1 character")
            .is_some(),
        "Ada has no password to manage it from elsewhere with"
    );
    harness.get_by_label_contains("Ada").click();
    testing::wait_until_shows(&mut harness, "Warrior · level 1");
    assert!(harness.query_by_label_contains("needs a password").is_some());
    click(&mut harness, "Ban");
    testing::wait_for(&mut harness, "Unban");
    testing::wait_for(&mut harness, "Delete character");
    click(&mut harness, "Delete character");
    testing::wait_for(&mut harness, "Restore character");

    click(&mut harness, "Unadmin");
    testing::wait_for(&mut harness, "Make admin");
    click(&mut harness, "Make admin");
    testing::wait_for(&mut harness, "Unadmin");

    click(&mut harness, "Open it…");
    click(&mut harness, "Open with it");
    testing::wait_until_shows(&mut harness, "Open, newcomers");
    testing::wait_for(&mut harness, "Restore character");
    let users = crate::manage::users(&folder).unwrap();
    assert!(users.players[0].banned_at.is_some());
}

#[test]
fn a_newer_world_shows_in_play_and_manage_offers_the_upgrade() {
    let (data, shared) = fresh();
    game_in(data.path(), "mine", "Mine");
    newer_small(data.path());
    let mut harness = testing::harness(App::new(crate::screens::play::PlayScreen::default(), shared));
    testing::wait_for(&mut harness, "Mine");
    harness.get_by_label("Mine").click();
    testing::wait_for(&mut harness, "A newer version, 0.2, is installed.");

    click(&mut harness, "Manage…");
    assert_eq!(harness.state().titles().last(), Some(&"Manage"));
    testing::wait_for(&mut harness, "  small 0.1 to 0.2");
    click(&mut harness, "Upgrade…");
    testing::wait_until_shows(&mut harness, "Its characters stay as they are.");
    click(&mut harness, "Cancel");
    assert!(
        harness
            .query_by_label("Its characters stay as they are.")
            .is_none()
    );
    assert!(
        !data.path().join("games/mine/before-upgrade").exists(),
        "a preview changes nothing"
    );
    click(&mut harness, "Upgrade…");
    testing::wait_until_shows(&mut harness, "Upgrading it moves:");
    click(&mut harness, "Upgrade");
    testing::wait_until_shows(&mut harness, "Upgraded 1 package.");
    testing::wait_until_shows(&mut harness, "World small 0.2");
    assert!(
        harness.query_by_label("Upgrade…").is_none(),
        "there's nothing newer"
    );
    let kept = data.path().join("games/mine/before-upgrade/game.toml");
    assert!(std::fs::read_to_string(kept).unwrap().contains("0.1"));
    // Back in play, the upgraded world is read again, and a character can be made in it.
    click(&mut harness, "‹ Back");
    testing::wait_for_enabled(&mut harness, "New character");
}

#[test]
fn manage_offers_a_newer_world_the_registries_list_and_downloads_it_to_upgrade_to() {
    let (data, mut shared) = fresh();
    game_in(data.path(), "mine", "Mine");
    let elsewhere = tempfile::tempdir().unwrap();
    wanderdelve_game::testing::newer_small(elsewhere.path(), "0.2", &[]);
    let out = elsewhere.path().join("site");
    wanderdelve_game::index::publish(&wanderdelve_game::packages_dir(elsewhere.path()), &out).unwrap();
    let site = crate::get_worlds_tests::serve(out);
    shared.published = Sources::at(&site.address, &["small"]);
    let mut harness = testing::harness(App::new(ManageScreen::default(), shared));
    harness.get_by_label_contains("Mine ").click();
    testing::wait_until_shows(&mut harness, "Small 0.2 is out.");
    assert!(harness.query_by_label("Upgrade…").is_none(), "not till it's here");
    // The look for newer packages ends first: the click lands where Download is drawn, which that
    // line moves as it goes.
    let looking = "Looking for newer packages…";
    testing::wait_until(&mut harness, looking, "went", |h| {
        h.query_by_label(looking).is_none()
    });
    harness.get_by_label_contains("Download (1 of 1 packages").click();
    testing::wait_until_shows(&mut harness, "  small 0.1 to 0.2");
    assert!(
        harness.query_by_label_contains("is out.").is_none(),
        "it's here now"
    );
    click(&mut harness, "Upgrade…");
    testing::wait_until_shows(&mut harness, "Upgrading it moves:");
}

#[test]
fn manage_says_when_it_couldnt_look_for_newer_releases() {
    let (data, mut shared) = fresh();
    game_in(data.path(), "mine", "Mine");
    shared.published = Sources::at("http://127.0.0.1:1/registry.json", &["small"]);
    let mut harness = testing::harness(App::new(ManageScreen::default(), shared));
    harness.get_by_label_contains("Mine ").click();
    testing::wait_until_shows(&mut harness, "It couldn't look for newer releases");
    assert!(harness.query_by_label_contains("Download (").is_none());
}

#[test]
fn a_games_problem_reports_show_with_their_screenshots_and_are_marked_done() {
    let (data, shared) = fresh();
    game_in(data.path(), "mine", "Mine");
    let folder = data.path().join("games/mine");
    {
        let game = wanderdelve_game::Game::read(&folder).unwrap();
        let saves = wanderdelve_saves::Saves::open(game.save()).unwrap();
        let report = |kind: &str, note: &str| wanderdelve_saves::Report {
            filed_at: "2026-12-10T10:00:00Z".into(),
            player: "Ada".into(),
            kind: kind.into(),
            note: note.into(),
            place: "main 1.0 2.0 3.0".into(),
            log: "WARN something odd".into(),
            ..Default::default()
        };
        let jpeg =
            crate::screenshot::jpeg(&image::RgbaImage::from_pixel(32, 16, image::Rgba([9, 9, 9, 255])));
        saves
            .file_report(&report("world", "a tree floats"), Some(&jpeg))
            .unwrap();
        saves
            .file_report(&report("bug", "the door is stuck"), None)
            .unwrap();
    }
    let mut harness = testing::harness(App::new(ManageScreen::with_game(folder), shared));
    click(&mut harness, "Problem reports");
    testing::wait_for(&mut harness, "PROBLEM REPORTS, 2 OPEN");
    assert!(harness.query_by_label("Pick a report.").is_some());

    harness
        .get_by_label_contains("The world looks wrong: a tree floats")
        .click();
    harness.run_steps(2);
    assert!(harness.query_by_label("main 1.0 2.0 3.0").is_some());
    testing::wait_until(&mut harness, "its screenshot", "showed", |h| {
        h.query_by_label("Reading its screenshot…").is_none()
    });
    assert!(harness.query_by_label("No screenshot.").is_none());
    assert!(harness.query_by_label("Its screenshot doesn't read.").is_none());
    click(&mut harness, "Mark done");
    testing::wait_for(&mut harness, "PROBLEM REPORTS, 1 OPEN");
    assert!(harness.query_by_label("Reopen").is_some());

    harness
        .get_by_label_contains("Something broke: the door is stuck")
        .click();
    harness.run_steps(2);
    assert!(harness.query_by_label("No screenshot.").is_some());
}

#[test]
fn a_remote_game_where_you_are_an_admin_is_stopped_managed_and_started_from_manage() {
    let far = tempfile::tempdir().unwrap();
    game_in(far.path(), "theirs", "Theirs");
    let folder = far.path().join("games/theirs");
    crate::worlds_tests::players_in(&folder, &["Ada"]);
    let server = testing::Server::of_game(&folder);
    let (_data, shared) = saved_as_admin(&server);

    let mut harness = testing::harness(App::new(ManageScreen::default(), shared));
    testing::wait_until_shows(&mut harness, "Running · 0 playing");
    assert!(harness.query_by_label("REMOTE (YOU'RE AN ADMIN)").is_some());
    harness.get_by_label_contains("Far away").click();
    testing::wait_for(&mut harness, "Stop now");
    assert!(
        harness.query_by_label("Users and characters").is_none(),
        "not while it runs"
    );
    click(&mut harness, "Stop now");
    testing::wait_for(&mut harness, "Start");

    click(&mut harness, "Packages");
    testing::wait_until_shows(&mut harness, "World small 0.1");
    click(&mut harness, "Users and characters");
    testing::wait_until_shows(&mut harness, "Ada");
    harness.get_by_label_contains("Ada").click();
    testing::wait_for(&mut harness, "Ban");
    click(&mut harness, "Ban");
    testing::wait_for(&mut harness, "Unban");
    harness.get_by_label_contains("admin · 0 characters").click();
    testing::wait_for(&mut harness, "Unadmin");
    assert!(
        testing::disabled(&harness, "Unadmin"),
        "Nev can't stop being an admin while managing it"
    );
    click(&mut harness, "Problem reports");
    testing::wait_for(&mut harness, "No one has reported a problem.");

    click(&mut harness, "Start");
    testing::wait_for(&mut harness, "Stop now");
    drop(harness);
    let users = wanderdelve_server::manage::users(&folder);
    assert!(users.is_err(), "it's running again");
}

#[test]
fn a_stopped_remote_games_missing_package_is_uploaded_from_this_apps_own() {
    let far = tempfile::tempdir().unwrap();
    let world = game_in(far.path(), "theirs", "Theirs");
    let server = testing::Server::of_game(&far.path().join("games/theirs"));
    let (_data, shared) = saved_as_admin(&server);
    let ours = shared.folders.packages();
    let mut harness = testing::harness(App::new(ManageScreen::default(), shared));
    testing::wait_until_shows(&mut harness, "Far away");
    pick(&mut harness, "Far away");
    click_when_ready(&mut harness, "Stop now");
    testing::wait_for(&mut harness, "Start");
    let zip = wanderdelve_game::testing::take_away(&world);

    pick(&mut harness, "Far away");
    click_when_ready(&mut harness, "Packages");
    testing::wait_for(&mut harness, "This app hasn't got it to send.");
    std::fs::create_dir_all(&ours).unwrap();
    std::fs::write(ours.join(world.file_name().unwrap()), &zip).unwrap();
    pick(&mut harness, "Far away");
    click_when_ready(&mut harness, "Packages");
    click_when_ready(&mut harness, "Upload");
    testing::wait_for(&mut harness, "installed");
    assert!(world.is_file(), "it's in their packages");
}

/// Clicks `label` once it shows.
fn click_when_ready(harness: &mut egui_kittest::Harness<'_, App>, label: &str) {
    testing::wait_for_enabled_button(harness, label);
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, label)
        .click();
    testing::settle(harness);
}

/// Clicks the first of what's labelled with `text`: in Manage, its row in the list, before any
/// pane's heading.
fn pick(harness: &mut egui_kittest::Harness<'_, App>, text: &str) {
    harness.query_all_by_label_contains(text).next().unwrap().click();
    testing::settle(harness);
}

/// A fresh app that has `server` saved as Far away, and remembers Nev's login there, an admin's.
fn saved_as_admin(server: &testing::Server) -> (tempfile::TempDir, crate::Shared) {
    let (data, shared) = fresh();
    crate::servers::save(
        &shared.folders.servers(),
        &[crate::servers::Saved {
            name: "Far away".into(),
            address: server.addr.clone(),
        }],
    )
    .unwrap();
    let login = crate::keychain::Remembered {
        name: "Nev".into(),
        password: "secret1".into(),
    };
    shared.keychain.set(&server.addr, &login).unwrap();
    (data, shared)
}

#[test]
fn a_stopped_remote_game_is_made_by_invite_and_its_invites_made_and_revoked() {
    let far = tempfile::tempdir().unwrap();
    game_in(far.path(), "theirs", "Theirs");
    let server = testing::Server::of_game(&far.path().join("games/theirs"));
    let (_data, shared) = saved_as_admin(&server);
    let mut harness = testing::harness(App::new(ManageScreen::default(), shared));
    testing::wait_until_shows(&mut harness, "Far away");
    pick(&mut harness, "Far away");
    click_when_ready(&mut harness, "Stop now");
    click_when_ready(&mut harness, "Users and characters");
    click_when_ready(&mut harness, "Make it by invite");
    testing::wait_for(&mut harness, "INVITES");
    click_when_ready(&mut harness, "Make invite");
    testing::wait_for(&mut harness, "Copy");
    let link = harness
        .query_all_by(|node| node.value().is_some_and(|v| v.starts_with("wanderdelve://")))
        .next()
        .and_then(|node| node.value())
        .expect("the link shows");
    assert!(
        link.starts_with(&format!("wanderdelve://{}/invite/", server.addr)),
        "{link}"
    );
    testing::wait_until_shows(&mut harness, "not claimed");
    click(&mut harness, "Revoke");
    testing::wait_until(&mut harness, "not claimed", "went", |h| {
        h.query_by_label_contains("not claimed").is_none()
    });
}

#[test]
fn a_game_here_by_invite_lists_its_invites_but_makes_none() {
    let (data, shared) = fresh();
    game_in(data.path(), "mine", "Mine");
    let folder = data.path().join("games/mine");
    wanderdelve_server::manage::change(&folder, &wanderdelve_server::manage::Change::ByInvite).unwrap();
    wanderdelve_server::manage::make_invite(&folder).unwrap();
    let mut harness = testing::harness(App::new(ManageScreen::with_game(folder), shared));
    click(&mut harness, "Users and characters");
    testing::wait_until_shows(&mut harness, "not claimed");
    assert!(
        testing::disabled(&harness, "Make invite"),
        "its server makes them"
    );
    assert!(harness.query_by_label("Revoke").is_some());
}

#[test]
fn a_stopped_game_is_deleted_once_youve_said_so_and_is_gone_from_play() {
    let (data, shared) = fresh();
    let world = game_in(data.path(), "mine", "Mine");
    game_in(data.path(), "other", "Other");
    newer_small(data.path());
    let folder = data.path().join("games/mine");
    let saves = wanderdelve_saves::Saves::open(folder.join("save.sqlite")).unwrap();
    for _ in 0..2 {
        saves
            .create_character(&wanderdelve_protocol::create::NewCharacter {
                player: "Ada".into(),
                origin: "stock-gameplay:human".into(),
                class: "stock-gameplay:warrior".into(),
                ..Default::default()
            })
            .unwrap();
    }
    drop(saves);
    let mut harness = testing::harness(App::new(crate::screens::play::PlayScreen::default(), shared));
    testing::wait_for(&mut harness, "Mine");
    harness.get_by_label("Mine").click();
    testing::wait_for(&mut harness, "A newer version, 0.2, is installed.");
    click(&mut harness, "Manage…");

    click(&mut harness, "Delete…");
    harness.get_by_label("Delete Mine?");
    harness.get_by_label(
        "Its save goes with it: 1 player and 2 characters. Its packages stay installed. This can't be undone.",
    );
    click(&mut harness, "Keep it");
    assert!(folder.join("save.sqlite").is_file());
    // Picking another Game doesn't leave the question up for it.
    click(&mut harness, "Delete…");
    harness.get_by_label_contains("Other ").click();
    testing::settle(&mut harness);
    assert!(harness.query_by_label_contains("for good").is_none());
    click(&mut harness, "Delete…");
    harness.get_by_label("No one has played it yet. Its packages stay installed. This can't be undone.");
    assert!(
        !data.path().join("games/other/save.sqlite").exists(),
        "asking makes no save"
    );

    harness.get_by_label_contains("Mine ").click();
    testing::settle(&mut harness);
    click(&mut harness, "Delete…");
    click(&mut harness, "Delete Mine for good");
    assert!(!folder.exists());
    assert!(data.path().join("games/other/game.toml").is_file());
    assert!(world.is_file(), "its packages stay");
    assert!(harness.query_by_label_contains("Mine").is_none());
    harness.get_by_label("Pick a Game, or make a new one.");

    click(&mut harness, "‹ Back");
    testing::wait_for(&mut harness, "Other");
    testing::wait_for(&mut harness, "Pick a world.");
    assert!(harness.query_by_label("Mine").is_none());
}

#[test]
fn a_game_that_starts_while_manage_asks_isnt_deleted() {
    let (data, shared) = fresh();
    game_in(data.path(), "mine", "Mine");
    let folder = data.path().join("games/mine");
    let mut harness = testing::harness(App::new(ManageScreen::with_game(folder.clone()), shared));
    click(&mut harness, "Delete…");
    let _running = wanderdelve_game::Game::read(&folder).unwrap().lock().unwrap();
    click(&mut harness, "Delete Mine for good");
    assert!(folder.join("game.toml").is_file());
    assert!(harness.query_by_label_contains("It's running").is_some());
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn picture_of_deleting_a_game() {
    let (data, shared) = fresh();
    game_in(data.path(), "mine", "Mine");
    let screen = ManageScreen::with_game(data.path().join("games/mine"));
    let builder = egui_kittest::Harness::builder().wgpu();
    let mut h = testing::harness_from(builder, App::new(screen, shared));
    click(&mut h, "Delete…");
    let path = testing::pictures_dir().join("delete-game.png");
    h.render().unwrap().save(path).unwrap();
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn picture_of_upgrading_a_game_in_an_older_format() {
    let (data, shared) = fresh();
    wanderdelve_game::testing::old_game(data.path(), "mine", "Mine");
    let mut screen = ManageScreen::with_game(data.path().join("games/mine"));
    screen.up.steps = wanderdelve_game::testing::STEPS;
    let builder = egui_kittest::Harness::builder().wgpu();
    let mut h = testing::harness_from(builder, App::new(screen, shared));
    testing::wait_for(&mut h, "It's in an older format: small 1.0.");
    h.render()
        .unwrap()
        .save(testing::pictures_dir().join("older-format.png"))
        .unwrap();
    click_when_ready(&mut h, "Upgrade to this app's format");
    testing::wait_until_shows(&mut h, "Upgraded small 1.0 to this app's formats.");
    h.render()
        .unwrap()
        .save(testing::pictures_dir().join("older-format-upgraded.png"))
        .unwrap();
}

#[test]
fn an_exported_game_opens_as_a_copy_with_your_name_in_it() {
    let (data, shared) = fresh();
    game_in(data.path(), "mine", "Mine");
    let folder = data.path().join("games/mine");
    let saves = wanderdelve_saves::Saves::open(folder.join("save.sqlite")).unwrap();
    saves
        .create_character(&wanderdelve_protocol::create::NewCharacter {
            player: "Ada".into(),
            origin: "stock-gameplay:human".into(),
            class: "stock-gameplay:warrior".into(),
            ..Default::default()
        })
        .unwrap();
    drop(saves);
    let zip = data.path().join("mine.zip");
    wanderdelve_server::export::write(&folder, &data.path().join("packages"), &zip).unwrap();

    let mut harness = testing::harness(App::new(ManageScreen::default(), shared));
    click(&mut harness, "Open an exported Game");
    assert!(harness.query_by_label_contains("It's a copy.").is_some());
    assert!(harness.query_by_label("Pick its zip…").is_some());

    // On another machine, it's there with its packages, and you're who played it.
    let (there, shared) = fresh();
    let mut harness = testing::harness(App::new(ManageScreen::with_export(zip.clone()), shared));
    testing::wait_until_shows(&mut harness, "World small 0.1");
    assert!(harness.query_by_label("installed").is_some());
    let you = std::fs::read_to_string(there.path().join("games/mine/you.toml")).unwrap();
    assert!(you.contains("Ada"), "{you}");

    // Opened again, it goes beside the first.
    let mut harness = testing::harness(App::new(ManageScreen::with_export(zip), fresh_at(there.path())));
    testing::wait_until_shows(&mut harness, "Mine (2) Stopped");
    assert!(there.path().join("games/mine-2/save.sqlite").is_file());
}

#[test]
fn a_zip_that_isnt_an_exported_game_says_so_and_adds_nothing() {
    let (data, shared) = fresh();
    let zip = data.path().join("junk.zip");
    std::fs::write(&zip, b"junk").unwrap();
    let mut harness = testing::harness(App::new(ManageScreen::with_export(zip), shared));
    testing::wait_until_shows(&mut harness, "isn't a zip");
    assert!(
        harness.query_by_label("Pick its zip…").is_some(),
        "to try another"
    );
    assert!(harness.query_by_label("No Games yet.").is_some());
}

/// A phone's files: it picks the zip it's told to, and keeps the names and bytes of what it's
/// given.
#[derive(Default)]
struct PhoneFiles {
    picks: std::sync::Mutex<Vec<std::path::PathBuf>>,
    given: std::sync::Mutex<Vec<(String, Vec<u8>)>>,
}

impl crate::pick::Files for PhoneFiles {
    fn pick(&self, many: bool) -> Result<Vec<std::path::PathBuf>, String> {
        assert!(!many);
        Ok(self.picks.lock().unwrap().clone())
    }

    fn give(&self, path: &std::path::Path) -> Result<(), String> {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        self.given.lock().unwrap().push((name, bytes));
        Ok(())
    }
}

fn on_a_phone(
    mut shared: crate::Shared,
    files: &std::sync::Arc<PhoneFiles>,
) -> egui_kittest::Harness<'static, App> {
    shared.files = Some(files.clone());
    testing::on_a_phone(egui_kittest::Harness::builder(), ManageScreen::default(), shared)
}

#[test]
fn a_phone_exports_a_game_deletes_it_and_opens_it_again() {
    let (data, shared) = fresh();
    game_in(data.path(), "mine", "Mine");
    game_in(data.path(), "other", "Other");
    let files = std::sync::Arc::new(PhoneFiles::default());
    let mut harness = on_a_phone(shared, &files);
    harness.get_by_label_contains("Mine\n").click();
    testing::settle(&mut harness);
    for label in ["Users and characters", "Problem reports"] {
        assert!(
            harness.query_by_label(label).is_none(),
            "a phone's Games are its own"
        );
    }
    click(&mut harness, "Export…");
    testing::wait_for(&mut harness, "Exported to your Downloads.");
    harness.get_by_label_contains("Other\n").click();
    testing::settle(&mut harness);
    assert!(
        harness.query_by_label("Exported to your Downloads.").is_none(),
        "it's said only of the Game that was"
    );
    harness.get_by_label_contains("Mine\n").click();
    testing::settle(&mut harness);
    assert!(
        !data.path().join("exporting").exists(),
        "nothing's left in the app's own folder"
    );
    let (name, bytes) = files.given.lock().unwrap().pop().unwrap();
    assert_eq!(name, "mine.zip");
    let zip = data.path().join(name);
    std::fs::write(&zip, bytes).unwrap();

    click(&mut harness, "Delete…");
    click(&mut harness, "Delete Mine for good");
    assert!(!data.path().join("games/mine").exists());

    files.picks.lock().unwrap().push(zip);
    click(&mut harness, "Open an exported Game");
    click(&mut harness, "Pick its zip…");
    testing::wait_for_enabled(&mut harness, "Export…");
    assert!(data.path().join("games/mine/game.toml").is_file());
    assert!(
        harness.query_by_label("Exported to your Downloads.").is_none(),
        "the Game it was said of is gone"
    );
}

#[test]
fn a_phone_supplies_a_missing_package_from_a_picked_zip() {
    let (data, shared) = fresh();
    let world = game_in(data.path(), "mine", "Mine");
    let zip = data.path().join("small.zip");
    std::fs::write(&zip, wanderdelve_game::testing::take_away(&world)).unwrap();
    let files = std::sync::Arc::new(PhoneFiles::default());
    let mut harness = on_a_phone(shared, &files);
    harness.get_by_label_contains("Mine\n").click();
    testing::settle(&mut harness);
    // Closing the picker with nothing picked changes nothing.
    click(&mut harness, "Supply zip…");
    testing::wait_for_enabled(&mut harness, "Supply zip…");
    files.picks.lock().unwrap().push(zip);
    click(&mut harness, "Supply zip…");
    testing::wait_for(&mut harness, "installed");
    assert!(world.is_file());
}

#[test]
fn with_no_world_to_make_a_game_of_it_goes_to_get_one() {
    let (data, mut shared) = fresh();
    shared.published = Sources::at("http://127.0.0.1:1/index.json", &["ember"]);
    let mut harness = on_a_phone(shared, &Default::default());
    click(&mut harness, "+ New Game");
    click(&mut harness, "Get a World…");
    assert_eq!(harness.state().titles(), ["Manage", "Get a World"]);
    newer_small(data.path());
    click(&mut harness, "‹ Back");
    assert!(harness.query_by_label_contains("Small 0.2").is_some());
}

#[test]
fn an_installed_package_s_details_link_opens_its_credits() {
    let (data, shared) = fresh();
    game_in(data.path(), "first", "First");
    let mut harness = testing::harness(App::new(ManageScreen::default(), shared));
    harness.get_by_label_contains("First ").click();
    testing::wait_for(&mut harness, "details");
    // The pane redraws while what it checks in the background comes in, and a click on a frame
    // without the link is lost, so it's clicked till the credits open.
    for _ in 0..50 {
        if harness.state().titles().len() > 1 {
            break;
        }
        if let Some(link) = harness.query_by_label("details") {
            link.click_accesskit();
        }
        testing::settle(&mut harness);
    }
    let titles = harness.state().titles();
    assert_eq!(titles.len(), 2, "{titles:?}");
    harness.get_by_label("It credits no one else.");
}

/// A Game "mine" of a small World with flag "rang", whose one character has it, and a newer
/// release of the World without it, installed.
fn game_whose_newer_world_lacks_a_flag(root: &std::path::Path) -> std::path::PathBuf {
    let release = |version: &str, flags: &[&str]| {
        let flags: Vec<_> = flags
            .iter()
            .map(|flag| ("flags", *flag, serde_json::json!({"id": flag, "name": flag})))
            .collect();
        wanderdelve_game::testing::newer_small(root, version, &flags)
    };
    let world = release("0.1", &["rang"]);
    let folder = root.join("games/mine");
    wanderdelve_game::Game::of_world(&folder, "Mine", &world, &crate::manage::packages_dir(root))
        .unwrap()
        .write()
        .unwrap();
    let saves = wanderdelve_saves::Saves::open(folder.join("save.sqlite")).unwrap();
    let id = saves
        .create_character(&wanderdelve_protocol::create::NewCharacter {
            player: "Ada".into(),
            origin: "stock-gameplay:human".into(),
            class: "knight".into(),
            ..Default::default()
        })
        .unwrap();
    saves.save_flag(id, "rang", true).unwrap();
    release("0.2", &[]);
    folder
}

const SET_ASIDE: &str = "  What the new World doesn't have set aside, till it has it again: 1 character";

#[test]
fn upgrading_says_what_it_does_to_the_characters_before_it_does_it() {
    let (data, shared) = fresh();
    let folder = game_whose_newer_world_lacks_a_flag(data.path());
    let mut harness = testing::harness(App::new(ManageScreen::with_game(folder.clone()), shared));
    click_when_ready(&mut harness, "Upgrade…");
    testing::wait_until_shows(&mut harness, SET_ASIDE);
    let saves = wanderdelve_saves::Saves::open(folder.join("save.sqlite")).unwrap();
    assert_eq!(
        saves.hidden().unwrap(),
        [],
        "nothing's set aside till it's confirmed"
    );
    click(&mut harness, "Upgrade");
    testing::wait_until_shows(&mut harness, "Upgraded 1 package.");
    assert!(
        harness.query_by_label(SET_ASIDE).is_some(),
        "what it did stays shown"
    );
    assert_eq!(saves.hidden().unwrap()[0].thing, "rang");
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn picture_of_confirming_an_upgrade() {
    let (data, shared) = fresh();
    let folder = game_whose_newer_world_lacks_a_flag(data.path());
    let builder = egui_kittest::Harness::builder().wgpu();
    let mut h = testing::harness_from(builder, App::new(ManageScreen::with_game(folder), shared));
    click_when_ready(&mut h, "Upgrade…");
    testing::wait_until_shows(&mut h, SET_ASIDE);
    h.render()
        .unwrap()
        .save(testing::pictures_dir().join("confirm-upgrade.png"))
        .unwrap();
}

use egui_kittest::kittest::Queryable;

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
    assert!(harness.query_by_label_contains("Small 0.1.0").is_some());
    assert!(testing::disabled(&harness, "Make it"), "it needs a name");
    let field = harness.get_by_label("Its name");
    field.focus();
    field.type_text("Second");
    harness.run_steps(2);
    click(&mut harness, "Make it");
    assert!(data.path().join("games/second/game.toml").is_file());
    assert!(harness.query_by_label_contains("World small 0.1.0").is_some());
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
    harness.run();
    assert!(harness.query_by_label_contains("It's running").is_some());
    drop(running);

    let mut writable = std::fs::metadata(&world).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    writable.set_readonly(false);
    std::fs::set_permissions(&world, writable).unwrap();
    std::fs::remove_file(&world).unwrap();
    // Coming back to Manage reads the Games again.
    let mut harness = testing::harness(App::new(ManageScreen::default(), fresh_at(data.path())));
    harness.get_by_label_contains("Mine ").click();
    harness.run();
    assert!(harness.query_by_label("missing").is_some());
    assert!(harness.query_by_label("Supply zip…").is_some());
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
            origin: "stock/human".into(),
            class: "stock/knight".into(),
            ..Default::default()
        })
        .unwrap();
    drop(saves);
    let mut harness = testing::harness(App::new(ManageScreen::default(), shared));
    harness.get_by_label_contains("Mine ").click();
    harness.run();
    click(&mut harness, "Users and characters");
    assert!(harness.query_by_label_contains("Trusted").is_some());
    harness.get_by_label_contains("Ada").click();
    harness.run();
    assert!(harness.query_by_label_contains("Knight · level 1").is_some());
    click(&mut harness, "Ban");
    assert!(harness.query_by_label("Unban").is_some());
    click(&mut harness, "Delete character");
    assert!(harness.query_by_label("Restore character").is_some());

    click(&mut harness, "Open it…");
    click(&mut harness, "Open with it");
    assert!(harness.query_by_label_contains("Open, newcomers").is_some());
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
    testing::wait_for(&mut harness, "A newer version, 0.2.0, is installed.");

    click(&mut harness, "Manage…");
    assert_eq!(harness.state().titles().last(), Some(&"Manage"));
    assert!(harness.query_by_label("0.2.0 is installed").is_some());
    assert!(testing::disabled(&harness, "Upgrade to 0.2.0"));
}

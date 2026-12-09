use std::path::PathBuf;
use std::sync::Arc;

use egui_kittest::kittest::{NodeT, Queryable};
use wanderdelve_protocol::rails::Character;
use wanderdelve_saves::Saves;

use crate::App;
use crate::screens::play::PlayScreen;
use crate::screens::playing::PlayingScreen;
use crate::testing::{self, Server, click, fresh, wait_for, wait_for_enabled};
use crate::worlds::{Worlds, ZipWorlds};
use crate::worlds_tests::zip_world;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/world")
}

#[test]
fn enter_plays_your_character_on_the_server_and_leave_leaves() {
    let server = Server::on(&fixture());
    let (dir, mut shared) = fresh();
    let worlds = ZipWorlds::new(dir.path().join("worlds"));
    std::fs::create_dir_all(dir.path().join("worlds")).unwrap();
    zip_world(&dir.path().join("worlds"), "fixture", &[]);
    Saves::open(worlds.saves("fixture"))
        .unwrap()
        .import_characters(&[Character {
            id: 1,
            name: "Ada".into(),
            handle: "Nev".into(),
            origin: Some("stock/human".into()),
            level: 1,
            ..Default::default()
        }])
        .unwrap();
    worlds.set_player_name("fixture", "Nev").unwrap();
    shared.worlds = Arc::new(worlds);
    shared.server = Some(server.addr.clone());

    let mut harness = testing::harness(App::new(PlayScreen::default(), shared));
    wait_for(&mut harness, "Fixture");
    harness.get_by_label("Fixture").click();
    harness.run();
    wait_for(&mut harness, "No class · level 1");
    click(&mut harness, "No class · level 1");
    wait_for_enabled(&mut harness, "Enter");
    // The next screen spins while it reaches the server, so this runs a frame, not till still.
    harness.get_by_label("Enter").click();
    harness.step();

    let start = std::time::Instant::now();
    while harness.query_by_label("Ada").is_none() && harness.query_by_label("PICK A CLASS").is_none() {
        assert!(
            start.elapsed() < std::time::Duration::from_secs(5),
            "never entered"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
        harness.step();
    }
    if harness.query_by_label("PICK A CLASS").is_some() {
        let class = harness
            .query_all_by_role(egui::accesskit::Role::Button)
            .filter_map(|node| node.accesskit_node().label())
            .find(|label| label.starts_with("stock/"))
            .unwrap();
        click(&mut harness, &class);
    }
    wait_for(&mut harness, "Ada");
    assert!(harness.query_by_label("NEAR YOU").is_some());

    click(&mut harness, "Leave");
    assert_eq!(harness.state().titles(), ["Play"]);
}

#[test]
fn a_server_running_a_world_you_dont_have_says_so() {
    let server = Server::at_sea();
    let (_dir, mut shared) = fresh();
    shared.server = Some(server.addr.clone());
    let playing = PlayingScreen::new(&server.addr, "fixture", "Ada");
    let mut harness = testing::harness(App::new(playing, shared));
    wait_for(&mut harness, "You're out of the game");
    let why = harness.get_by_label_contains("which you don't have.");
    assert!(
        why.query_by_label_contains("Test server runs").is_some()
            || format!("{why:?}").contains("Test server runs")
    );
}

#[test]
fn a_server_that_isnt_there_says_so() {
    let addr = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .to_string();
    let (_dir, shared) = fresh();
    let mut harness = testing::harness(App::new(PlayingScreen::new(&addr, "fixture", "Ada"), shared));
    wait_for(&mut harness, "You're out of the game");
    assert!(
        harness
            .query_by_label_contains(&format!("couldn't reach {addr}"))
            .is_some()
    );
}

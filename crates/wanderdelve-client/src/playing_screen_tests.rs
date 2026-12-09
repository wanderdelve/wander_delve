use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui_kittest::Harness;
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

/// The fixture world among your worlds, with Ada, a human of no class, yours as Nev.
fn your_worlds(dir: &Path) -> ZipWorlds {
    let worlds = ZipWorlds::new(dir.join("worlds"));
    std::fs::create_dir_all(dir.join("worlds")).unwrap();
    zip_world(&dir.join("worlds"), "fixture", &[]);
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
    worlds
}

/// Picks Ada in Play and enters, picking her a class if asked, till she's in the game. Gives the
/// class picked, if one was.
fn enter_as_ada(harness: &mut Harness<'static, App>) -> Option<String> {
    wait_for(harness, "Fixture");
    harness.get_by_label("Fixture").click();
    harness.run();
    wait_for(harness, "No class · level 1");
    click(harness, "No class · level 1");
    wait_for_enabled(harness, "Enter");
    // The next screen spins while it starts, so this runs a frame, not till still.
    harness.get_by_label("Enter").click();
    harness.step();

    let start = Instant::now();
    while harness.query_by_label("Ada").is_none() && harness.query_by_label("PICK A CLASS").is_none() {
        assert!(start.elapsed() < Duration::from_secs(10), "never entered");
        std::thread::sleep(Duration::from_millis(5));
        harness.step();
    }
    let mut picked = None;
    if harness.query_by_label("PICK A CLASS").is_some() {
        let class = harness
            .query_all_by_role(egui::accesskit::Role::Button)
            .filter_map(|node| node.accesskit_node().label())
            .find(|label| label.starts_with("stock/"))
            .unwrap();
        click(harness, &class);
        picked = Some(class);
    }
    wait_for(harness, "Ada");
    assert!(harness.query_by_label("NEAR YOU").is_some());
    picked
}

#[test]
fn enter_plays_your_character_on_the_server_and_leave_leaves() {
    let server = Server::on(&fixture());
    let (dir, mut shared) = fresh();
    shared.worlds = Arc::new(your_worlds(dir.path()));
    shared.server = Some(server.addr.clone());

    let mut harness = testing::harness(App::new(PlayScreen::default(), shared));
    enter_as_ada(&mut harness);
    assert!(harness.query_by_label_contains("Test server · ").is_some());
    click(&mut harness, "Leave");
    assert_eq!(harness.state().titles(), ["Play"]);
}

#[test]
fn with_no_server_enter_plays_alone_and_leaving_saves() {
    let (dir, mut shared) = fresh();
    let worlds = your_worlds(dir.path());
    shared.worlds = Arc::new(worlds.clone());

    let mut harness = testing::harness(App::new(PlayScreen::default(), shared));
    let picked = enter_as_ada(&mut harness);
    assert!(harness.query_by_label("Alone").is_some());
    click(&mut harness, "Leave");
    assert_eq!(harness.state().titles(), ["Play"]);

    // She never moved, so what's saved to the world's own save file is her health and when she
    // was last seen, and any class she picked.
    let ada = Saves::open(worlds.saves("fixture"))
        .unwrap()
        .character(1)
        .unwrap()
        .unwrap();
    assert!(ada.kept.is_some());
    assert_eq!(ada.class, picked);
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

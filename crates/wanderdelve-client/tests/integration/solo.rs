use std::time::{Duration, Instant};

use wanderdelve_protocol::rails::Character;
use wanderdelve_saves::Saves;

use wanderdelve_client::net::{Heard, Login};
use wanderdelve_client::scene::Scene;
use wanderdelve_client::solo::Host;

/// The fixture World (`wanderdelve_source::testing`) as a Game in folder `dir`: the Game's folder
/// and its save file.
fn fixture_game(dir: &std::path::Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let game = wanderdelve_client::testing::game_of(
        dir,
        "fixture",
        "Fixture",
        &mut wanderdelve_source::testing::fixture(),
    );
    let saves = game.join(wanderdelve_game::SAVE_FILE);
    (game, saves)
}

#[test]
fn the_app_runs_a_world_and_stopping_it_saves() {
    let dir = tempfile::tempdir().unwrap();
    let (world, saves) = fixture_game(dir.path());
    Saves::open(&saves)
        .unwrap()
        .import_characters(&[Character {
            id: 1,
            name: "Ada".into(),
            origin: Some("stock-gameplay:human".into()),
            ..Default::default()
        }])
        .unwrap();

    let host = Host::start(&world, &saves).unwrap();
    assert_eq!(host.world().name, "Fixture");
    let mut ada = host.connect(&Login::Named("Ada".into()), || {});
    let mut scene = Scene::default();
    let deadline = Instant::now() + wanderdelve_client::testing::WAIT;
    while scene.you.is_none() {
        assert!(Instant::now() < deadline, "never welcomed");
        for heard in ada.heard() {
            match heard {
                Heard::Message(m) => scene.hear(&m),
                Heard::Closed(why) => panic!("closed: {why}"),
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(ada);
    drop(host);
    let ada = Saves::open(&saves).unwrap().character(1).unwrap().unwrap();
    // She never moved, so what's saved is her health and the time she was last seen.
    assert!(ada.kept.is_some());
}

#[test]
fn opening_to_lan_lets_friends_in_with_its_password_but_not_as_you() {
    use std::sync::Arc;
    use wanderdelve_protocol::create::NewCharacter;
    use wanderdelve_protocol::login::{Credentials, Mode};

    let dir = tempfile::tempdir().unwrap();
    let (world, saves) = fixture_game(dir.path());
    let host = Host::start(&world, &saves).unwrap();
    host.create(NewCharacter {
        player: "Nev".into(),
        origin: "stock-gameplay:human".into(),
        ..Default::default()
    })
    .unwrap();

    let lan = host.open_to_lan("Nev's game", "letmein1", 0).unwrap();
    let port = lan.addresses[0].rsplit(':').next().unwrap();
    let addr = format!("127.0.0.1:{port}");
    let pins = Arc::new(wanderdelve_client::pins::Pins::default());
    let (status, _) = wanderdelve_client::net::status(&addr, &pins).unwrap();
    assert_eq!(status.name, "Nev's game");
    assert_eq!(status.login, Mode::Open);
    assert!(
        status.downloads && status.world.release,
        "it hands out its Game's releases"
    );
    assert!(status.packages.len() > 1);
    assert!(
        pins.get(&addr)
            .unwrap()
            .starts_with(&lan.fingerprint.replace(' ', ""))
    );

    let login = |name: &str| Credentials {
        name: name.into(),
        password: "secret1".into(),
        shared: "letmein1".into(),
    };
    assert_eq!(
        wanderdelve_client::net::characters(&addr, &pins, "Sam", Some(&login("Sam"))),
        Ok(Vec::new())
    );
    assert!(wanderdelve_client::net::characters(&addr, &pins, "Nev", Some(&login("Nev"))).is_err());

    // Closing stops listening; the game goes on.
    drop(lan);
    let deadline = Instant::now() + wanderdelve_client::testing::WAIT;
    while wanderdelve_client::net::status(&addr, &pins).is_ok() {
        assert!(Instant::now() < deadline, "still listening");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        host.create(NewCharacter {
            player: "Nev".into(),
            origin: "stock-gameplay:human".into(),
            ..Default::default()
        })
        .is_ok()
    );
}

#[test]
fn the_app_runs_a_game_from_its_folder() {
    let dir = tempfile::tempdir().unwrap();
    wanderdelve_client::testing::game_in(dir.path(), "mine", "My game");
    let game = dir.path().join("games/mine");
    let host = Host::start(&game, &game.join("save.sqlite")).unwrap();
    assert_eq!(host.world().name, "Small world");
    let read = wanderdelve_game::Game::read(&game).unwrap();
    assert!(read.is_running());
    assert!(
        Host::start(&game, &game.join("save.sqlite")).is_err(),
        "it runs once"
    );
    drop(host);
    assert!(!read.is_running());
}

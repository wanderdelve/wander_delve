use std::time::{Duration, Instant};

use wanderdelve_protocol::PROTOCOL_VERSION;

use std::sync::Arc;

use wanderdelve_client::net::{Connection, Heard, Login, connect, status};
use wanderdelve_client::pins::Pins;
use wanderdelve_client::scene::Scene;
use wanderdelve_client::testing::Server;

/// Hears till `done` says so, keeping the scene up to date, and gives everything heard.
fn hear_until(
    conn: &mut Connection,
    scene: &mut Scene,
    done: impl Fn(&Scene, &[Heard]) -> bool,
) -> Vec<Heard> {
    let deadline = Instant::now() + wanderdelve_client::testing::WAIT;
    let mut all = Vec::new();
    while !done(scene, &all) {
        assert!(Instant::now() < deadline, "gave up waiting; heard {all:?}");
        for heard in conn.heard() {
            if let Heard::Message(m) = &heard {
                scene.hear(m);
            }
            all.push(heard);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    all
}

/// Pins that know no server yet, kept nowhere.
fn pins() -> Arc<Pins> {
    Arc::new(Pins::default())
}

fn closed(heard: &[Heard]) -> Option<&str> {
    heard.iter().find_map(|h| match h {
        Heard::Closed(why) => Some(why.as_str()),
        _ => None,
    })
}

#[test]
fn you_enter_by_name_see_others_come_and_leave_by_dropping_the_connection() {
    let server = Server::at_sea();
    let mut ada = connect(&server.addr, &pins(), &Login::Named("Ada".into()), None, || {});
    let mut seen = Scene::default();
    hear_until(&mut ada, &mut seen, |s, _| s.you.is_some());
    assert_eq!(seen.you.as_ref().unwrap().name, "Ada");
    assert!(seen.near.is_empty());

    let mut bob = connect(&server.addr, &pins(), &Login::Named("Bob".into()), None, || {});
    let mut bobs = Scene::default();
    hear_until(&mut bob, &mut bobs, |s, _| !s.near.is_empty());
    assert_eq!(bobs.near.values().next().unwrap().name, "Ada");
    hear_until(&mut ada, &mut seen, |s, _| !s.near.is_empty());

    assert_eq!(status(&server.addr, &pins()).unwrap().0.players, 2);

    // Bob's character lingers a while in the world, but he's no longer playing.
    drop(bob);
    let deadline = Instant::now() + wanderdelve_client::testing::WAIT;
    while status(&server.addr, &pins()).unwrap().0.players != 1 {
        assert!(Instant::now() < deadline, "Bob is still playing");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_refusal_closes_the_connection_saying_why() {
    let server = Server::at_sea();
    let mut nobody = connect(
        &server.addr,
        &pins(),
        &Login::Named("No Body".into()),
        None,
        || {},
    );
    let heard = hear_until(&mut nobody, &mut Scene::default(), |_, h| closed(h).is_some());
    assert_eq!(closed(&heard), Some("no character here is named No Body"));
    assert_eq!(nobody.closed(), Some("no character here is named No Body"));
    assert!(nobody.heard().is_empty());
}

#[test]
fn status_says_who_the_server_is_and_how_fast_it_answers() {
    let server = Server::at_sea();
    let (status, ping) = status(&server.addr, &pins()).unwrap();
    assert_eq!(status.name, "Test server");
    assert_eq!(status.protocol, PROTOCOL_VERSION);
    assert_eq!(status.players, 0);
    assert!(ping > Duration::ZERO);
}

#[test]
fn the_app_trusts_a_server_it_first_sees_and_refuses_one_that_changes() {
    let server = Server::at_sea();
    let pins = pins();
    status(&server.addr, &pins).unwrap();
    let print = pins.get(&server.addr).unwrap();
    assert_eq!(print.len(), 64);
    status(&server.addr, &pins).unwrap();

    pins.set(&server.addr, &"0".repeat(64));
    let refused = status(&server.addr, &pins).unwrap_err();
    assert!(refused.contains("isn't the one you knew"), "{refused}");
    assert!(refused.contains("0000 0000 0000 0000"), "{refused}");
    let mut conn = connect(&server.addr, &pins, &Login::Named("Ada".into()), None, || {});
    let heard = hear_until(&mut conn, &mut Scene::default(), |_, h| closed(h).is_some());
    assert!(
        closed(&heard).unwrap().contains("isn't the one you knew"),
        "{heard:?}"
    );
}

#[test]
fn a_players_character_keeps_its_own_keys_on_the_server_and_no_one_elses_may() {
    use wanderdelve_protocol::create::CharacterKeys;
    let server = Server::at_sea();
    let pins = pins();
    let id = wanderdelve_client::net::characters(&server.addr, &pins, "Nev", None).unwrap()[0].id;
    let keys = |player, set: Option<&CharacterKeys>| {
        wanderdelve_client::net::keys(&server.addr, &pins, player, id, None, set)
    };
    assert_eq!(keys("Nev", None).unwrap(), CharacterKeys::default());

    let own = CharacterKeys {
        own: true,
        keys: Some([("jump".to_string(), "KeyF".to_string())].into()),
    };
    assert_eq!(keys("Nev", Some(&own)).unwrap(), own);
    assert_eq!(keys("Nev", None).unwrap(), own);
    let resting = CharacterKeys {
        own: false,
        ..own.clone()
    };
    assert_eq!(keys("Nev", Some(&resting)).unwrap(), resting);
    assert_eq!(keys("Nev", None).unwrap(), resting, "it has its own still");
    assert_eq!(
        keys("Sam", Some(&own)).unwrap_err(),
        "Sam has no such character here"
    );
}

#[test]
fn a_report_is_filed_on_the_server_or_its_refusal_given() {
    use wanderdelve_protocol::create::ProblemReport;
    let server = Server::at_sea();
    let pins = pins();
    let report = ProblemReport {
        kind: "bug".into(),
        note: "stuck".into(),
        ..Default::default()
    };
    let id = wanderdelve_client::net::file_report(&server.addr, &pins, "Nev", None, &report).unwrap();
    assert!(id > 0);
    let empty = ProblemReport {
        note: String::new(),
        ..report
    };
    assert_eq!(
        wanderdelve_client::net::file_report(&server.addr, &pins, "Nev", None, &empty).unwrap_err(),
        "say what went wrong"
    );
}

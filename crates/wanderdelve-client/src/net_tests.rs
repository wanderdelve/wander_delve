use std::time::{Duration, Instant};

use wanderdelve_protocol::PROTOCOL_VERSION;
use wanderdelve_protocol::messages::ServerMessage;

use crate::net::{Connection, Heard, Login, connect, percent_encode, status};
use crate::scene::Scene;
use crate::testing::Server;

/// Hears till `done` says so, keeping the scene up to date, and gives everything heard.
fn hear_until(
    conn: &mut Connection,
    scene: &mut Scene,
    done: impl Fn(&Scene, &[Heard]) -> bool,
) -> Vec<Heard> {
    let deadline = Instant::now() + Duration::from_secs(5);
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

fn closed(heard: &[Heard]) -> Option<&str> {
    heard.iter().find_map(|h| match h {
        Heard::Closed(why) => Some(why.as_str()),
        _ => None,
    })
}

#[test]
fn you_enter_by_name_see_others_come_and_leave_by_dropping_the_connection() {
    let server = Server::at_sea();
    let mut ada = connect(&server.addr, &Login::Named("Ada".into()), None, || {});
    let mut seen = Scene::default();
    hear_until(&mut ada, &mut seen, |s, _| s.you.is_some());
    assert_eq!(seen.you.as_ref().unwrap().name, "Ada");
    assert!(seen.near.is_empty());

    let mut bob = connect(&server.addr, &Login::Named("Bob".into()), None, || {});
    let mut bobs = Scene::default();
    hear_until(&mut bob, &mut bobs, |s, _| !s.near.is_empty());
    assert_eq!(bobs.near.values().next().unwrap().name, "Ada");
    hear_until(&mut ada, &mut seen, |s, _| !s.near.is_empty());

    assert_eq!(status(&server.addr).unwrap().0.players, 2);

    // Bob's character lingers a while in the world, but he's no longer playing.
    drop(bob);
    let deadline = Instant::now() + Duration::from_secs(5);
    while status(&server.addr).unwrap().0.players != 1 {
        assert!(Instant::now() < deadline, "Bob is still playing");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_refusal_closes_the_connection_saying_why() {
    let server = Server::at_sea();
    let mut nobody = connect(&server.addr, &Login::Named("No Body".into()), None, || {});
    let heard = hear_until(&mut nobody, &mut Scene::default(), |_, h| closed(h).is_some());
    assert_eq!(closed(&heard), Some("no character here is named No Body"));
    assert_eq!(nobody.closed(), Some("no character here is named No Body"));
    assert!(nobody.heard().is_empty());
}

#[test]
fn a_server_that_isnt_there_closes_the_connection() {
    let addr = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .to_string();
    let mut conn = connect(&addr, &Login::Named("Ada".into()), None, || {});
    let heard = hear_until(&mut conn, &mut Scene::default(), |_, h| closed(h).is_some());
    assert!(
        closed(&heard).unwrap().starts_with("couldn't connect"),
        "{heard:?}"
    );
    assert!(status(&addr).unwrap_err().starts_with("couldn't reach"));
}

#[test]
fn status_says_who_the_server_is_and_how_fast_it_answers() {
    let server = Server::at_sea();
    let (status, ping) = status(&server.addr).unwrap();
    assert_eq!(status.name, "Test server");
    assert_eq!(status.protocol, PROTOCOL_VERSION);
    assert_eq!(status.players, 0);
    assert!(ping > Duration::ZERO);
}

#[test]
fn a_pair_passes_messages_both_ways_and_closes_when_the_far_end_goes() {
    let (mut near, far) = Connection::pair();
    near.send(wanderdelve_protocol::messages::ClientMessage::Ping(
        Default::default(),
    ));
    assert!(matches!(
        far.rx.recv().unwrap(),
        wanderdelve_protocol::messages::ClientMessage::Ping(_)
    ));
    far.tx
        .send(Heard::Message(Box::new(ServerMessage::Pong(Default::default()))))
        .unwrap();
    drop(far);
    assert_eq!(
        near.heard(),
        vec![
            Heard::Message(Box::new(ServerMessage::Pong(Default::default()))),
            Heard::Closed("the connection ended".into())
        ]
    );
    assert_eq!(near.closed(), Some("the connection ended"));
}

#[test]
fn names_are_percent_encoded() {
    assert_eq!(percent_encode("Ada"), "Ada");
    assert_eq!(percent_encode("No Body&x=é"), "No%20Body%26x%3D%C3%A9");
}

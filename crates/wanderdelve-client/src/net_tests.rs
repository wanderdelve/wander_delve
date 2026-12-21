use std::time::{Duration, Instant};

use wanderdelve_protocol::messages::ServerMessage;

use std::sync::Arc;

use crate::net::{Connection, Heard, Login, answer, connect, percent_encode, status};
use crate::pins::Pins;
use crate::scene::Scene;

/// Hears till `done` says so, keeping the scene up to date, and gives everything heard.
fn hear_until(
    conn: &mut Connection,
    scene: &mut Scene,
    done: impl Fn(&Scene, &[Heard]) -> bool,
) -> Vec<Heard> {
    let deadline = Instant::now() + crate::testing::WAIT;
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
fn a_server_that_isnt_there_closes_the_connection() {
    let addr = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .to_string();
    let mut conn = connect(&addr, &pins(), &Login::Named("Ada".into()), None, || {});
    let heard = hear_until(&mut conn, &mut Scene::default(), |_, h| closed(h).is_some());
    assert!(
        closed(&heard).unwrap().starts_with("couldn't connect"),
        "{heard:?}"
    );
    assert!(status(&addr, &pins()).unwrap_err().starts_with("couldn't reach"));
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

#[test]
fn pins_are_kept_in_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("known_servers");
    let pins = Pins::at(&path);
    assert_eq!(pins.get("here:1"), None);
    pins.check("here:1", "abc").unwrap();
    pins.set("there:2", "def");
    let again = Pins::at(&path);
    assert_eq!(again.get("here:1").as_deref(), Some("abc"));
    assert_eq!(again.get("there:2").as_deref(), Some("def"));
    assert!(again.check("here:1", "xyz").is_err());
    again.remove("here:1");
    let forgotten = Pins::at(&path);
    assert_eq!(forgotten.get("here:1"), None);
    assert_eq!(forgotten.get("there:2").as_deref(), Some("def"));
    forgotten.check("here:1", "xyz").unwrap();
}

#[test]
fn answers_are_read_whole_or_in_chunks() {
    let plain = b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nhi";
    assert_eq!(answer(plain), Some((200, b"hi".to_vec())));
    let chunked: &[u8] =
        b"HTTP/1.1 401 Unauthorized\r\ntransfer-encoding: chunked\r\n\r\n3\r\nnot\r\n4\r\n you\r\n0\r\n\r\n";
    assert_eq!(answer(chunked), Some((401, b"not you".to_vec())));
    assert_eq!(answer(b"garbage"), None);
}

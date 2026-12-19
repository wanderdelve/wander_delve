//! Walking through the test dungeon's portal: its end in the world is 4 ft south of the cellar's
//! door, and its end inside 2 ft north of it.

use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use wanderdelve_protocol::rails::Position;
use wanderdelve_source::testing::DUNGEON;
use wanderdelve_world::dungeons::place_of;

use super::copies_tests::{Cellar, cellar_with, join, place};
use super::tests::{Conn, character, client, enter};
use super::{Clock, Event};

/// A game whose players walk as the test says.
struct Walks {
    cellar: Cellar,
    clock: Arc<Mutex<f64>>,
}

struct Walker {
    id: i64,
    session: u64,
    conn: Conn,
}

/// Where you come out of the portal, outside and in.
const OUT: [f64; 3] = [116.0, 10.0, 140.0];
const IN: [f64; 3] = [116.0, 10.0, 126.0];

impl Walks {
    fn new() -> Walks {
        let clock = Arc::new(Mutex::new(1_800_000_000.0));
        let read = clock.clone();
        let now: Clock = Arc::new(move || UNIX_EPOCH + Duration::from_secs_f64(*read.lock().unwrap()));
        Walks {
            cellar: cellar_with(Some(now)),
            clock,
        }
    }

    /// A player standing outside, 4 ft in front of the portal.
    fn play(&mut self, id: i64, name: &str) -> Walker {
        let mut c = character(id, name);
        c.class = Some("frst0001".into());
        c.position = Some(Position {
            continent: "main".into(),
            at: OUT,
            yaw: 3.0,
        });
        let (session, conn) = enter(&mut self.cellar.game, c);
        Walker {
            id,
            session: session.unwrap(),
            conn,
        }
    }

    /// A player's app reporting it at `z`, a tenth of a second on.
    fn step(&mut self, w: &Walker, z: f64) {
        *self.clock.lock().unwrap() += 0.1;
        self.late(w, z);
    }

    /// The same with no time passing, as a report already on its way.
    fn late(&mut self, w: &Walker, z: f64) {
        let t = *self.clock.lock().unwrap() * 1000.0;
        let m = format!(
            r#"{{"type":"move","t":{t},"at":[116,10,{z}],"yaw":3,"move":{{"forward":1,"gait":"run"}}}}"#
        );
        self.cellar.game.handle(Event::Message {
            id: w.id,
            session: w.session,
            message: client(&m),
        });
        self.cellar.game.settle();
    }

    fn at(&self, w: &Walker) -> (String, [f64; 3]) {
        let key = place(&self.cellar.game, w.id);
        (
            place_of(&key).to_string(),
            self.cellar.game.player(w.id).unwrap().at,
        )
    }
}

fn errors(heard: &[serde_json::Value]) -> Vec<String> {
    let errors = heard
        .iter()
        .filter(|m| m["kind"] == "error" || m["type"] == "error");
    errors.map(|m| m.to_string()).collect()
}

#[test]
fn walking_into_a_portal_brings_you_out_at_its_other_end_and_back() {
    let mut walks = Walks::new();
    let mut ada = walks.play(1, "Ada");
    walks.step(&ada, 140.0);
    walks.step(&ada, 138.5);
    assert_eq!(
        walks.at(&ada),
        ("main".into(), [116.0, 10.0, 138.5]),
        "short of it"
    );
    ada.conn.heard();
    walks.step(&ada, 136.5);
    assert_eq!(walks.at(&ada), (DUNGEON.into(), IN), "through it");
    let heard = ada.conn.heard();
    let moved = heard.iter().find(|m| m["type"] == "teleport").unwrap();
    assert_eq!(moved["at"], serde_json::json!(IN));
    assert!((moved["yaw"].as_f64().unwrap() - std::f64::consts::PI).abs() < 1e-9);
    // What its app sent before it heard is let go by, though it's behind the end inside.
    walks.late(&ada, 135.0);
    walks.late(&ada, 133.0);
    assert_eq!(walks.at(&ada), (DUNGEON.into(), IN));
    // Standing where it came out, it stays there, and can walk on in.
    for z in [126.0, 125.0, 124.0, 126.0, 128.0] {
        walks.step(&ada, z);
        assert_eq!(walks.at(&ada).1[2], z);
    }
    walks.step(&ada, 130.5);
    assert_eq!(walks.at(&ada), ("main".into(), OUT), "and back out");
    assert_eq!(errors(&ada.conn.heard()), Vec::<String>::new());
    // In again by the same copy.
    walks.step(&ada, 140.0);
    walks.step(&ada, 138.0);
    walks.step(&ada, 136.0);
    assert_eq!(walks.at(&ada), (DUNGEON.into(), IN));
    assert_eq!(walks.cellar.game.copies.list.len(), 1);
}

#[test]
fn a_portal_that_wont_have_you_puts_you_back_in_front_and_says_why_once() {
    let mut walks = Walks::new();
    let (ada, mut bo) = (walks.play(1, "Ada"), walks.play(2, "Bo"));
    join(&mut walks.cellar.game, 1, 2);
    for w in [&ada, &bo] {
        walks.step(w, 140.0);
        walks.step(w, 138.0);
    }
    walks.step(&ada, 136.0);
    bo.conn.heard();
    walks.step(&bo, 136.0);
    walks.late(&bo, 135.0);
    walks.late(&bo, 134.0);
    assert_eq!(walks.at(&bo), ("main".into(), OUT));
    let why = errors(&bo.conn.heard());
    assert!(
        why.len() == 1 && why[0].contains("Ada is in your party's copy"),
        "{why:?}"
    );
}

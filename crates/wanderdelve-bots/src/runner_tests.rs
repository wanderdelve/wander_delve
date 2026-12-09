//! runner_test.go's tests: the runner enters, picks a class, follows, takes where it's moved,
//! joins parties, types its commands once and loots.

use std::collections::VecDeque;
use std::sync::Arc;

use serde_json::json;
use wanderdelve_protocol::messages::{
    ClientMessage, CommandFromClient, LootRollFromClient, MoveFromClient, OpenLootFromClient, PickFromClient,
    ServerMessage, TakeLootFromClient,
};

use super::runner::{Conn, Runner, TICK};
use super::strategies::{Config, Null, Strategy, build};
use super::test_grounds::Level;
use crate::distance;

/// A connection a test scripts: each read gives the next batch of messages, and it closes after
/// the last.
#[derive(Default)]
struct Script {
    batches: VecDeque<Vec<serde_json::Value>>,
    sent: Vec<ClientMessage>,
    closed: bool,
}

impl Conn for Script {
    fn read(&mut self) -> Vec<ServerMessage> {
        let Some(batch) = self.batches.pop_front() else {
            self.closed = true;
            return Vec::new();
        };
        batch
            .into_iter()
            .map(|v| serde_json::from_value(v).unwrap())
            .collect()
    }
    fn send(&mut self, m: ClientMessage) {
        self.sent.push(m);
    }
    fn closed(&self) -> Option<String> {
        self.closed.then(|| "done".into())
    }
    fn close(&mut self) {
        self.closed = true;
    }
}

impl Script {
    fn moves(&self) -> Vec<&MoveFromClient> {
        self.sent
            .iter()
            .filter_map(|m| match m {
                ClientMessage::Move(m) => Some(m),
                _ => None,
            })
            .collect()
    }

    /// Where each move and heartbeat said the bot was.
    fn places(&self) -> Vec<[f64; 3]> {
        self.sent
            .iter()
            .filter_map(|m| match m {
                ClientMessage::Move(m) => Some(m.at),
                ClientMessage::Heartbeat(h) => Some(h.at),
                _ => None,
            })
            .collect()
    }

    fn commands(&self, line: &str) -> usize {
        let want = ClientMessage::Command(CommandFromClient { line: line.into() });
        self.sent.iter().filter(|m| **m == want).count()
    }
}

fn welcome() -> serde_json::Value {
    json!({"type": "welcome", "layer": 1, "you": {"id": 1, "name": "Botty", "continent": "main", "at": [0, 5, 0], "yaw": 0}})
}

/// A runner on level ground, with the strategy.
fn runner(strategy: Box<dyn Strategy>) -> Runner {
    let mut r = Runner::new(strategy);
    r.ground = Box::new(|_| Some(Arc::new(Level)));
    r
}

/// Runs the runner through the batches, a tick apart, till the connection closes.
fn run_with(r: &mut Runner, batches: Vec<Vec<serde_json::Value>>) -> Script {
    let mut conn = Script {
        batches: batches.into(),
        ..Script::default()
    };
    let mut now = 0.0;
    while !r.done(&conn) {
        r.step(&mut conn, now);
        now += TICK;
    }
    r.shut_down(&mut conn, now);
    conn
}

fn run(strategy: Box<dyn Strategy>, batches: Vec<Vec<serde_json::Value>>) -> Script {
    run_with(&mut runner(strategy), batches)
}

#[test]
fn picks_the_first_class_offered() {
    let pick = json!({"type": "pickClass", "classes": ["frst0001", "fire0001"]});
    let conn = run(Box::new(Null), vec![vec![pick], vec![welcome()]]);
    let want = ClientMessage::Pick(PickFromClient {
        class: "frst0001".into(),
    });
    assert_eq!(conn.sent.first(), Some(&want));
}

#[test]
fn reports_where_it_enters_on_the_ground() {
    let conn = run(Box::new(Null), vec![vec![welcome()]]);
    assert_eq!(conn.moves()[0].at, [0.0, 7.0, 0.0]);
}

#[test]
fn follows_a_character() {
    let config: Config = serde_json::from_value(json!({"target": "arwen", "stop_feet": 5.0})).unwrap();
    let follow = build("follow", &config).unwrap();
    let arwen = json!({"type": "snapshot", "characters": [{"id": 99, "name": "Arwen", "continent": "main", "at": [30, 7, 0], "yaw": 0}]});
    let conn = run(
        follow,
        vec![vec![welcome(), arwen], vec![], vec![], vec![], vec![]],
    );
    let moves = conn.moves();
    assert_eq!(moves[0].r#move.as_ref().unwrap().forward, 1);
    assert!((moves[0].yaw - std::f64::consts::FRAC_PI_2).abs() < 0.01);
    let last = conn.places().pop().unwrap();
    assert!(last[0] > 5.0 && last[1] == 7.0, "{last:?}");
}

#[test]
fn takes_the_ground_where_its_moved() {
    let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut r = runner(Box::new(Null));
    let a = asked.clone();
    r.ground = Box::new(move |c| {
        a.lock().unwrap().push(c.to_string());
        Some(Arc::new(Level))
    });
    let teleport = json!({"type": "teleport", "continent": "isle", "at": [50, 9, 50], "yaw": 1});
    let conn = run_with(&mut r, vec![vec![welcome()], vec![teleport]]);
    assert_eq!(*asked.lock().unwrap(), ["main", "isle"]);
    assert_eq!(conn.moves().last().unwrap().at, [50.0, 7.0, 50.0]);
}

#[test]
fn goes_on_from_where_an_effect_moved_it() {
    let forced = json!({"type": "forced", "id": 1, "kind": "charge", "from": [0, 0, 0], "at": [40, 0, 30], "yaw": 0.5, "seconds": 0.4});
    let conn = run(Box::new(Null), vec![vec![welcome()], vec![forced]]);
    let last = conn.moves().last().unwrap().at;
    assert_eq!((last[0], last[2]), (40.0, 30.0));
}

#[test]
fn strategy_config() {
    for (name, config) in [
        ("follow", json!({})),
        ("follow", json!({"target": "a", "stop_feet": -1.0})),
        ("follow", json!({"target": "a", "stop_feet": 200.0})),
        ("chat", json!({})),
        ("chat", json!({"text": "hi", "start_at": [1]})),
        ("dance", json!({})),
    ] {
        let config: Config = serde_json::from_value(config).unwrap();
        assert!(build(name, &config).is_err(), "{name} {config:?}");
    }
    let config: Config = serde_json::from_value(json!({"target": "a", "notice_feet": "50"})).unwrap();
    assert!(build("follow", &config).is_ok());
}

#[test]
fn chats_every_so_often_once_its_there() {
    let config: Config =
        serde_json::from_value(json!({"text": "hi", "every": 0.3, "start_at": [0, 10]})).unwrap();
    let conn = run(build("chat", &config).unwrap(), vec![vec![welcome()]; 12]);
    let said = conn
        .sent
        .iter()
        .filter(|m| matches!(m, ClientMessage::Chat(c) if c.text == "hi" && c.kind == "say"))
        .count();
    assert!((2..=4).contains(&said), "said it {said} times");
}

#[test]
fn joins_a_party_when_invited() {
    let invite = json!({"type": "partyInvite", "from": 2, "name": "Ada", "seconds": 60});
    let conn = run(Box::new(Null), vec![vec![welcome()], vec![invite]]);
    assert_eq!(conn.commands("/accept"), 1);
}

#[test]
fn types_its_commands_once_on_entering() {
    let mut r = runner(Box::new(Null));
    r.commands = vec!["/invite Bobbe".into()];
    let conn = run_with(&mut r, vec![vec![welcome()], vec![welcome()]]);
    assert_eq!(conn.commands("/invite Bobbe"), 1);
}

#[test]
fn loots_what_it_can_and_greeds_on_rolls() {
    let mut r = runner(Box::new(Null));
    r.loot = true;
    let conn = run_with(
        &mut r,
        vec![
            vec![welcome()],
            vec![
                json!({"type": "lootable", "id": -5, "key": "k", "has": true}),
                json!({"type": "loot", "id": -5, "key": "k", "gold": 3, "items": [{"at": "loot:0", "name": "Bent Claw", "quality": "poor", "count": 1}]}),
                json!({"type": "lootRoll", "roll": 7, "item": {"name": "Worn Bow", "quality": "uncommon"}, "seconds": 60, "need": true}),
            ],
        ],
    );
    let got: Vec<&ClientMessage> = conn
        .sent
        .iter()
        .filter(|m| {
            matches!(
                m,
                ClientMessage::OpenLoot(_) | ClientMessage::TakeLoot(_) | ClientMessage::LootRoll(_)
            )
        })
        .collect();
    let want = [
        ClientMessage::OpenLoot(OpenLootFromClient {
            id: -5,
            key: "k".into(),
        }),
        ClientMessage::TakeLoot(TakeLootFromClient {
            id: -5,
            key: "k".into(),
            slot: "all".into(),
            ..TakeLootFromClient::default()
        }),
        ClientMessage::LootRoll(LootRollFromClient {
            roll: 7,
            want: "greed".into(),
        }),
    ];
    assert_eq!(got, want.iter().collect::<Vec<_>>());
}

#[test]
fn the_runner_gives_the_bot_its_class_and_reports_before_acting() {
    let class = super::fight_tests::fighter();
    let mut r = runner(Box::new(super::fight_tests::fight(json!({}))));
    r.class = Box::new(move |id| (id == class.id).then(|| class.clone()));
    let conn = run_with(
        &mut r,
        vec![
            vec![
                json!({"type": "welcome", "layer": 1, "you": {"id": 1, "name": "Botty", "class": "fght0001", "level": 1, "continent": "main", "at": [0, 5, 0], "yaw": 0, "health": 100, "maxHealth": 100}}),
                json!({"type": "snapshot", "characters": [{"id": -1, "name": "Goblin", "continent": "main", "at": [0, 7, 6], "yaw": 0, "health": 50, "maxHealth": 50}]}),
            ],
            vec![],
        ],
    );
    let kinds: Vec<String> = conn
        .sent
        .iter()
        .filter_map(|m| match m {
            ClientMessage::Move(_) => Some("move".to_string()),
            ClientMessage::Use(u) => Some(format!("use {}", u.ability)),
            ClientMessage::Attack(_) => Some("attack".to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(kinds[..3], ["move", "attack", "use strike"]);
}

#[test]
fn walks_a_route_and_quits_at_its_end() {
    let config: Config = serde_json::from_value(json!({"to": [[20, 0], [20, 20]]})).unwrap();
    let route = build("route", &config).unwrap();
    let mut batches = vec![vec![welcome()]];
    batches.extend((0..100).map(|_| vec![]));
    let conn = run(route, batches);
    assert!(!conn.batches.is_empty(), "never quit");
    let last = conn.places().pop().unwrap();
    assert!(distance(last, [20.0, 5.0, 20.0]) <= 3.0, "{last:?}");
}

#[test]
fn a_route_needs_its_points() {
    for config in [
        json!({}),
        json!({"to": []}),
        json!({"to": [[1]]}),
        json!({"to": [[1, 2]], "stop_feet": -1}),
    ] {
        let config: Config = serde_json::from_value(config).unwrap();
        assert!(build("route", &config).is_err(), "{config:?}");
    }
}

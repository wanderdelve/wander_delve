use super::state::*;
use serde_json::json;

fn heard(s: &mut State, now: f64, v: serde_json::Value) {
    s.now = now;
    s.apply(&serde_json::from_value(v).unwrap());
}

fn entered() -> State {
    let mut s = State::default();
    heard(
        &mut s,
        0.0,
        json!({"type": "welcome", "you": {"id": 1, "name": "Bot", "at": [1, 2, 3]}, "layer": 1}),
    );
    heard(
        &mut s,
        0.0,
        json!({"type": "snapshot", "characters": [{"id": -1, "name": "Boar", "health": 30, "maxHealth": 30}]}),
    );
    s
}

#[test]
fn it_knows_itself_and_those_near_from_the_welcome_and_snapshot() {
    let s = entered();
    assert!(s.entered());
    assert_eq!(s.unit(1).unwrap().at, [1.0, 2.0, 3.0]);
    assert_eq!(s.named("boar").unwrap().id, -1);
    assert_eq!(
        (s.name_of(1), s.name_of(-1), s.name_of(9)),
        ("the bot".into(), "Boar".into(), "someone".into())
    );
}

#[test]
fn it_follows_moves_hits_and_deaths() {
    let mut s = entered();
    heard(
        &mut s,
        1.0,
        json!({"type": "moved", "id": -1, "at": [5, 0, 5], "yaw": 1, "move": {"forward": 1}}),
    );
    heard(
        &mut s,
        1.0,
        json!({"type": "hit", "from": 1, "on": -1, "effect": "damage", "amount": 10, "health": 20, "maxHealth": 30}),
    );
    heard(&mut s, 1.0, json!({"type": "aggro", "id": -1, "target": 1}));
    heard(
        &mut s,
        1.0,
        json!({"type": "statusOn", "id": -1, "status": "chilled", "lasts": 4, "stacks": 0}),
    );
    let boar = s.unit(-1).unwrap();
    assert_eq!(
        (boar.at, boar.r#move.forward, boar.health),
        ([5.0, 0.0, 5.0], 1, 20.0)
    );
    assert_eq!(s.aggro[&-1], 1);
    assert_eq!(
        s.lasting[&-1]["chilled"],
        Lasting {
            until: 5.0,
            lasts: 4.0,
            stacks: 1
        }
    );
    heard(&mut s, 2.0, json!({"type": "died", "id": -1}));
    assert!(s.unit(-1).unwrap().dead);
    assert!(!s.has(-1, "chilled") && !s.aggro.contains_key(&-1));
    heard(&mut s, 2.0, json!({"type": "vanish", "id": -1}));
    assert!(s.unit(-1).is_none());
}

#[test]
fn it_keeps_its_own_casts_cooldowns_and_resources() {
    let mut s = entered();
    heard(
        &mut s,
        1.0,
        json!({"type": "used", "id": 1, "ability": "bolt", "target": -1, "gcd": 1.5, "castTime": 2}),
    );
    assert_eq!((s.gcd_until, s.cast_until), (2.5, 3.0));
    heard(&mut s, 1.5, json!({"type": "stopped", "id": 1}));
    assert_eq!(s.cast_until, 0.0);
    heard(
        &mut s,
        1.5,
        json!({"type": "cooldown", "ability": "bolt", "seconds": 8}),
    );
    heard(
        &mut s,
        1.5,
        json!({"type": "refused", "ability": "nova", "why": "too far"}),
    );
    heard(
        &mut s,
        1.5,
        json!({"type": "resources", "resources": {"mana": 50}, "max": {"mana": 100}}),
    );
    heard(
        &mut s,
        1.5,
        json!({"type": "build", "specialization": "frost", "talents": {}}),
    );
    heard(&mut s, 1.5, json!({"type": "log", "kind": "error", "text": "no"}));
    assert_eq!(
        (s.cooldowns["bolt"], s.refused["nova"], s.resources["mana"]),
        (9.5, 1.5, 50.0)
    );
    assert!(s.built && s.build.specialization == "frost");
    assert_eq!(s.failed, 1.5);
    heard(
        &mut s,
        3.0,
        json!({"type": "teleport", "continent": "isle", "at": [9, 9, 9], "yaw": 0}),
    );
    assert_eq!((s.me.as_ref().unwrap().continent.as_str(), s.moved), ("isle", 1));
}

#[test]
fn a_forced_move_puts_whoever_it_moved_where_it_says() {
    let mut s = entered();
    heard(
        &mut s,
        1.0,
        json!({"type": "forced", "id": 1, "kind": "charge", "from": [0, 0, 0], "at": [10, 0, 20], "yaw": 1.5, "seconds": 0.4}),
    );
    heard(
        &mut s,
        1.0,
        json!({"type": "forced", "id": -1, "kind": "knock", "from": [0, 0, 0], "at": [5, 0, 5], "yaw": 0, "seconds": 0.4}),
    );
    let me = s.me.as_ref().unwrap();
    assert_eq!((me.at, me.yaw), ([10.0, 0.0, 20.0], 1.5));
    assert_eq!(s.unit(-1).unwrap().at, [5.0, 0.0, 5.0]);
}

#[test]
fn it_knows_what_characters_hold_as_they_come_into_view() {
    let mut s = State::default();
    heard(
        &mut s,
        2.0,
        json!({"type": "welcome", "you": {"id": 1, "name": "Bot", "statuses": [{"status": "fang", "stacks": 1}]}, "layer": 1}),
    );
    heard(
        &mut s,
        2.0,
        json!({"type": "snapshot", "characters": [{"id": -1, "name": "Boar", "statuses": [{"status": "chilled", "lasts": 4, "stacks": 2}]}]}),
    );
    heard(
        &mut s,
        3.0,
        json!({"type": "appear", "character": {"id": -2, "name": "Wolf", "statuses": [{"status": "howling"}]}}),
    );
    assert!(s.has(1, "fang") && s.has(-1, "chilled") && s.has(-2, "howling"));
    assert_eq!(
        s.lasting[&1]["fang"],
        Lasting {
            until: 0.0,
            lasts: 0.0,
            stacks: 1
        }
    );
    assert_eq!(
        s.lasting[&-1]["chilled"],
        Lasting {
            until: 6.0,
            lasts: 4.0,
            stacks: 2
        }
    );
}

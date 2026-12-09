//! rotations_test.go's test: a rotation's conditions are answered from what the bot knows.

use std::sync::Arc;

use serde_json::json;
use wanderdelve_protocol::messages::Character;
use wanderdelve_rules::combat::Class;
use wanderdelve_rules::rotation::must_parse;

use super::fight_tests::{character, fight, hear};
use super::rotations::FightEnv;
use super::state::State;

#[test]
fn a_rotations_conditions_are_answered_from_what_the_bot_knows() {
    let class: Class = serde_json::from_value(json!({"id": "c", "abilities": [
        {"id": "strike", "castTime": 1.5}, {"id": "smite"}
    ]}))
    .unwrap();
    let target = Character {
        health: 30.0,
        max_health: 120.0,
        ..character(-1, "Goblin", [0.0, 0.0, 5.0])
    };
    let one = |id, at| Character {
        health: 1.0,
        max_health: 1.0,
        ..character(id, "Goblin", at)
    };
    let mut s = State {
        me: Some(Character {
            health: 50.0,
            max_health: 200.0,
            ..character(1, "Botty", [0.0; 3])
        }),
        class: Some(Arc::new(class)),
        ..State::default()
    };
    s.resources.insert("momentum".into(), 3.0);
    s.max.insert("momentum".into(), 5.0);
    s.cooldowns.insert("smite".into(), 104.0);
    for o in [
        target.clone(),
        one(-2, [6.0, 0.0, 5.0]),
        one(-3, [40.0, 0.0, 5.0]),
    ] {
        s.others.insert(o.id, o);
    }
    // A rend put on for 10 s with 2.5 left, a ward on the bot with 2 stacks and no end.
    hear(
        &mut s,
        92.5,
        json!({"type": "statusOn", "id": -1, "status": "rend", "lasts": 10, "stacks": 1}),
    );
    hear(
        &mut s,
        100.0,
        json!({"type": "statusOn", "id": 1, "status": "ward", "lasts": 0, "stacks": 2}),
    );
    let mut f = fight(json!({}));
    f.fight_since = 96.0;
    let eval = |s: &State, text: &str| {
        let env = FightEnv {
            s,
            f: &f,
            at: [0.0; 3],
            target: &target,
            now: 100.0,
        };
        must_parse(text).eval(&env)
    };
    for (text, want) in [
        ("momentum", 3.0),
        ("momentum.deficit", 2.0),
        ("momentum.max", 5.0),
        ("momentum.percent", 60.0),
        ("health", 25.0),
        ("target.health", 25.0),
        ("time", 4.0),
        ("in_melee", 1.0),
        ("gcd", 0.0),
        ("casting", 0.0),
        ("target.has(rend) && !has(rend)", 1.0),
        ("target.remains(rend)", 2.5),
        ("target.refreshable(rend)", 1.0),
        ("target.refreshable(gash)", 1.0),
        ("stacks(ward)", 2.0),
        ("remains(ward) > 1000", 1.0),
        ("ready(strike) && !ready(smite)", 1.0),
        ("charges(strike)", 1.0),
        ("cooldown(smite)", 4.0),
        ("cast_time(strike)", 1.5),
        ("enemies(10)", 2.0),
    ] {
        assert_eq!(eval(&s, text).unwrap(), want, "{text}");
    }
    for text in [
        "mana > 1",
        "momentum.bogus > 1",
        "ready(nothing)",
        "bogus(strike)",
    ] {
        assert!(eval(&s, text).is_err(), "{text} was answered");
    }
    hear(
        &mut s,
        100.0,
        json!({"type": "statusGone", "id": -1, "status": "rend"}),
    );
    assert_eq!(
        eval(&s, "target.has(rend)").unwrap(),
        0.0,
        "rend's gone but still on"
    );
}

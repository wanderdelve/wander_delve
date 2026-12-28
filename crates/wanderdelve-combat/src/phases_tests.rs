//! A boss with phases: each starts in order by its health, time or adds, lasts its least before
//! the next, has its own tactics and an ability it starts with, and it all starts over when the
//! fight does; intermissions break in and go back.

use std::sync::Arc;

use serde_json::{Value, json};
use wanderdelve_world::Creature;

use crate::harness::{Fight, class_of, frost, goblin};

const BOSS: i64 = -2;

/// A harmless ability of the boss's own, which marks that it was used by its cooldown.
fn marker(id: &str) -> Value {
    json!({"id": id, "target": "self", "gcd": 0, "cooldown": 300,
        "effects": [{"type": "heal", "affects": "self", "amount": 1}]})
}

/// The hostile goblin as a boss with `phases` and `intermissions`, knowing the markers swing, roar
/// and bolt, and call, which brings two imps.
fn boss(phases: Value, intermissions: Value) -> Creature {
    let mut c: Creature = serde_json::from_value(json!({
        "id": "gobl0001", "name": "Goblin Chief", "look": {"body": "goblin"}, "reaction": "hostile",
        "classification": "boss", "abilities": ["swing"],
        "tactics": {"type": "priority", "abilities": ["swing"]},
        "phases": phases, "intermissions": intermissions,
    }))
    .unwrap();
    c.kit = Some(class_of(json!({
        "id": "creatures/gobl0001",
        "abilities": [marker("swing"), marker("roar"), marker("bolt"),
            {"id": "call", "target": "self", "gcd": 0, "cooldown": 300,
             "effects": [{"type": "summon", "creature": "imp0001", "count": 2, "radius": 10}]}]
    })));
    c
}

/// A fight with the boss pulled onto a player who won't die.
fn pulled(c: Creature) -> (Fight, i64) {
    let mut f = Fight::goblins_alone(0.99, c);
    f.cm.set_creatures(&[Arc::new(goblin("imp0001", "Imp", "hostile"))]);
    let p = f.enter(1, Some(class_of(frost())), 1);
    let u = f.cm.get_mut(p).unwrap();
    (u.base.max_health, u.max_health, u.health) = (1e9, 1e9, 1e9);
    let now = f.now();
    f.cm.draw_in(BOSS, p, now);
    pass(&mut f, 0.2);
    (f, p)
}

fn pass(f: &mut Fight, seconds: f64) {
    for _ in 0..(seconds / 0.05).round() as i64 {
        f.pass(0.05);
    }
}

fn phase(f: &Fight) -> usize {
    f.mind(BOSS).phasing.phase
}

fn used(f: &Fight, id: &str) -> bool {
    f.cm.get(BOSS)
        .and_then(|u| u.fighter.as_ref())
        .is_some_and(|fi| fi.cooldowns.contains_key(id))
}

/// Takes the boss's health down to `share` of its most.
fn down_to(f: &mut Fight, p: i64, share: f64) {
    let u = f.cm.get(BOSS).unwrap();
    let n = u.health - share * u.max_health;
    let now = f.now();
    f.cm.harm(Some(p), BOSS, n, &mut Default::default(), None, now);
}

#[test]
fn health_phases_go_in_order_each_lasting_its_least_with_its_own_tactics_and_start() {
    let (mut f, p) = pulled(boss(
        json!([
            {"name": "Angry", "starts": {"healthBelow": 66}, "enter": "roar",
             "tactics": {"type": "priority", "abilities": ["bolt"]}},
            {"name": "Desperate", "starts": {"healthBelow": 33}, "minSeconds": 2}
        ]),
        json!([]),
    ));
    assert_eq!(phase(&f), 0);
    assert!(
        used(&f, "swing") && !used(&f, "bolt"),
        "it starts with its own tactics"
    );
    down_to(&mut f, p, 0.2);
    pass(&mut f, 0.2);
    assert_eq!(phase(&f), 1, "one blow past both shares starts the first phase");
    assert!(used(&f, "roar"), "it roars as the phase starts");
    assert!(used(&f, "bolt"), "the phase's tactics replace its own");
    pass(&mut f, 3.0);
    assert_eq!(phase(&f), 1, "a phase lasts 4 s before the next");
    pass(&mut f, 1.2);
    assert_eq!(phase(&f), 2, "then the next starts");
    let c =
        f.cm.get(BOSS)
            .unwrap()
            .mob
            .as_ref()
            .unwrap()
            .creature
            .clone()
            .unwrap();
    assert_eq!(
        f.mind(BOSS).phasing.tactics(&c).abilities,
        ["bolt"],
        "a phase with no tactics keeps what it had"
    );
}

#[test]
fn a_phase_starts_by_time_or_its_adds_dying_and_all_start_over_when_the_fight_does() {
    let (mut f, p) = pulled(boss(
        json!([
            {"starts": {"fightSeconds": 3}, "enter": "call"},
            {"starts": {"addsDead": true}}
        ]),
        json!([]),
    ));
    pass(&mut f, 2.0);
    assert_eq!(phase(&f), 0);
    pass(&mut f, 1.5);
    assert_eq!(phase(&f), 1, "three seconds in");
    let adds: Vec<i64> = (101..110)
        .map(|n| -n)
        .filter(|&m| f.cm.get(m).is_some())
        .collect();
    assert_eq!(adds.len(), 2, "it called its adds as it started");
    pass(&mut f, 5.0);
    assert_eq!(phase(&f), 1, "its adds still live");
    for m in adds {
        let n = f.health(m);
        let now = f.now();
        f.cm.harm(Some(p), m, n, &mut Default::default(), None, now);
    }
    pass(&mut f, 0.2);
    assert_eq!(phase(&f), 2, "its adds are dead");

    let now = f.now();
    f.cm.give_up(BOSS, now);
    assert_eq!(phase(&f), 0, "a fight that resets starts its phases over");
}

#[test]
fn an_intermission_breaks_in_goes_back_and_comes_again() {
    let (mut f, _p) = pulled(boss(
        json!([{"starts": {"fightSeconds": 60}}]),
        json!([{"starts": {"fightSeconds": 2}, "ends": {"phaseSeconds": 4}, "every": 5,
                "enter": "roar", "tactics": {"type": "priority", "abilities": ["bolt"]}}]),
    ));
    let interlude = |f: &Fight| f.mind(BOSS).phasing.interlude;
    pass(&mut f, 1.5);
    assert_eq!(interlude(&f), None);
    pass(&mut f, 1.0);
    assert_eq!(interlude(&f), Some(0), "two seconds in");
    assert!(used(&f, "roar") && used(&f, "bolt"));
    pass(&mut f, 3.0);
    assert_eq!(interlude(&f), Some(0));
    pass(&mut f, 1.2);
    assert_eq!(interlude(&f), None, "it ends four seconds on");
    assert_eq!(phase(&f), 0, "back in the phase it broke into");
    pass(&mut f, 4.0);
    assert_eq!(interlude(&f), None);
    pass(&mut f, 1.2);
    assert_eq!(
        interlude(&f),
        Some(0),
        "five seconds after it ended, it comes again"
    );
}

//! roles_test.go's tests: how a bot picks in a group, tanks, waits on the tank, heals, keeps the
//! marked held, and waits for its group to rest.

use std::sync::Arc;

use serde_json::json;
use wanderdelve_protocol::messages::Character;
use wanderdelve_rules::combat::Class;

use super::controls::Controls;
use super::fight::Fight;
use super::fight_tests::{Act, acts, arena, character, fight, hear};
use super::state::State;
use super::strategies::{Config, Strategy, build};

/// fighter with a defensive brace, a self heal, a taunt, and a sap that holds a mob helpless.
fn role_class() -> Arc<Class> {
    Arc::new(
        serde_json::from_value(json!({"id": "fght0001", "abilities": [
            {"id": "strike", "level": 1, "target": "enemy", "range": "melee"},
            {"id": "bolt", "level": 1, "target": "enemy", "range": 40, "castTime": 1.5},
            {"id": "blast", "level": 1, "target": "enemy", "range": 30, "cost": [{"resource": "mana", "amount": 50}]},
            {"id": "later", "level": 9, "target": "enemy", "range": 30},
            {"id": "mend", "level": 1, "target": "ally", "range": 40, "effects": [{"type": "heal"}]},
            {"id": "brace", "level": 1, "target": "self", "tags": ["defensive"]},
            {"id": "patch", "level": 1, "target": "self", "effects": [{"type": "heal", "affects": "self"}]},
            {"id": "oi", "level": 1, "target": "enemy", "range": 30, "effects": [{"type": "taunt"}]},
            {"id": "sap", "level": 1, "target": "enemy", "range": 20, "effects": [{"type": "status", "status": "sapped"}]}
        ], "statuses": [{"id": "sapped", "effects": [{"type": "control", "control": "incapacitate"}]}]}))
        .unwrap(),
    )
}

fn hurt(id: i64, name: &str, at: [f64; 3], health: f64) -> Character {
    Character {
        health,
        max_health: 100.0,
        ..character(id, name, at)
    }
}

/// A bot at the origin, with a tank (2) and a healer friend (3) by it, and three goblins: -1
/// near and hurt, -2 nearer and fresh, -3 furthest and fighting the bot.
fn pack(config: serde_json::Value) -> (Fight, State, Controls) {
    let (mut s, c) = arena();
    s.others.clear();
    s.class = Some(role_class());
    for o in [
        hurt(-1, "Goblin", [10.0, 0.0, 0.0], 20.0),
        hurt(-2, "Goblin", [6.0, 0.0, 0.0], 100.0),
        hurt(-3, "Goblin", [14.0, 0.0, 0.0], 100.0),
        hurt(2, "Tanky", [2.0, 0.0, 0.0], 100.0),
        hurt(3, "Mendy", [-2.0, 0.0, 0.0], 100.0),
    ] {
        s.others.insert(o.id, o);
    }
    s.aggro.insert(-3, 1);
    (fight(config), s, c)
}

fn uses(got: Vec<Act>) -> Vec<&'static str> {
    got.into_iter()
        .filter_map(|a| match a {
            Act::Use(id, _) => Some(id),
            _ => None,
        })
        .collect()
}

fn picked(f: &mut Fight, s: &State, c: &Controls, now: f64) -> Option<i64> {
    f.choose(s, c, now).map(|o| o.id)
}

#[test]
fn picks() {
    for (pick, want) in [
        ("", -2),
        ("nearest", -2),
        ("focus", -1),
        ("lowest", -1),
        ("attacker", -3),
    ] {
        let (mut f, s, c) = pack(json!({"pick": pick}));
        assert_eq!(picked(&mut f, &s, &c, 0.0), Some(want), "{pick:?}");
    }
    // The marked are left be while there's anything else.
    let (mut f, s, c) = pack(json!({}));
    f.marked = vec![-2, -1];
    assert_eq!(picked(&mut f, &s, &c, 0.0), Some(-3));
    for config in [
        json!({"pick": "furthest"}),
        json!({"role": "bard"}),
        json!({"cc": "yes"}),
    ] {
        let config: Config = serde_json::from_value(config).unwrap();
        assert!(build("fight", &config).is_err(), "{config:?}");
    }
}

#[test]
fn a_tank_goes_for_whats_loose_and_taunts_it() {
    let (mut f, mut s, mut c) = pack(json!({"role": "tank"}));
    s.aggro.insert(-1, 3); // on the healer
    assert_eq!(picked(&mut f, &s, &c, 0.0), Some(-1));
    let loose = s.others[&-1].clone();
    assert!(f.taunt(&s, &mut c, &loose, 10.0, 0.0), "didn't taunt");
    // Fighting what's on it, it leaves it for what's loose.
    let (on_it, loose) = (s.others[&-3].clone(), s.others[&-1].clone());
    assert!(f.leaves(&s, &on_it) && !f.leaves(&s, &loose));
}

#[test]
fn damage_waits_for_the_tank() {
    let (mut f, mut s, c) = pack(json!({"role": "damage"}));
    f.tanks = vec![2];
    assert_eq!(picked(&mut f, &s, &c, 0.0), None, "with nothing on the tank");
    s.aggro.insert(-2, 2);
    assert_eq!(picked(&mut f, &s, &c, 0.0), None, "didn't wait on the tank");
    assert_eq!(picked(&mut f, &s, &c, 2.0), Some(-2), "after the wait");
    // It turns on the bot, so the bot leaves it.
    s.aggro.insert(-2, 1);
    let it = s.others[&-2].clone();
    assert!(f.leaves(&s, &it), "kept fighting what turned on it");
    // With no tank, it fights as it'd pick.
    f.tanks.clear();
    assert!(picked(&mut f, &s, &c, 3.0).is_some());
}

#[test]
fn damage_with_the_focus_pick_waits_for_the_next_in_order() {
    let (mut f, mut s, c) = pack(json!({"role": "damage", "pick": "focus"}));
    f.tanks = vec![2];
    s.aggro.insert(-2, 2);
    assert_eq!(
        picked(&mut f, &s, &c, 5.0),
        None,
        "-1 is next, and it's not on the tank"
    );
    s.aggro.insert(-1, 2);
    picked(&mut f, &s, &c, 5.0);
    assert_eq!(picked(&mut f, &s, &c, 7.0), Some(-1));
}

#[test]
fn a_healer_heals_the_lowest() {
    let (mut f, mut s, mut c) = pack(json!({"role": "healer"}));
    assert_eq!(picked(&mut f, &s, &c, 0.0), None, "a healer picked a fight");
    assert!(!f.heal_allies(&s, &mut c, 0.0), "healed no one hurt");
    s.others.get_mut(&2).unwrap().health = 40.0;
    s.me.as_mut().unwrap().health = 70.0;
    assert_eq!(uses(acts(&mut f, &mut s, &mut c, 1.0)), ["mend"]);
    // Short of mana, it saves it for worse.
    s.resources.insert("mana".into(), 10.0);
    s.max.insert("mana".into(), 100.0);
    s.others.get_mut(&2).unwrap().health = 60.0;
    f.wait_till = 0.0;
    assert!(
        !f.heal_allies(&s, &mut c, 5.0),
        "spent its last mana on a scratch"
    );
}

#[test]
fn a_waiting_healer_with_a_tank_waits_till_the_fight_is_on_it_unless_the_tank_is_in_danger() {
    let (mut f, mut s, mut c) = pack(json!({"role": "healer", "heal_waits": true}));
    f.tanks = vec![2];
    s.me.as_mut().unwrap().health = 60.0;
    s.others.get_mut(&2).unwrap().health = 70.0;
    // -3 is on the healer, not the tank.
    assert!(
        uses(acts(&mut f, &mut s, &mut c, 1.0)).is_empty(),
        "healed before the tank held"
    );
    s.others.get_mut(&2).unwrap().health = 40.0;
    f.wait_till = 0.0;
    assert_eq!(
        uses(acts(&mut f, &mut s, &mut c, 2.0)),
        ["mend"],
        "left its tank in danger"
    );

    s.others.get_mut(&2).unwrap().health = 70.0;
    for id in [-1, -2, -3] {
        s.aggro.insert(id, 2);
    }
    f.wait_till = 0.0;
    assert!(
        uses(acts(&mut f, &mut s, &mut c, 3.0)).is_empty(),
        "the tank's only just got them"
    );
    f.wait_till = 0.0;
    assert_eq!(
        uses(acts(&mut f, &mut s, &mut c, 5.0)),
        ["mend"],
        "the tank holds them now"
    );
}

#[test]
fn a_healer_walks_to_whoever_it_cant_reach() {
    let (mut f, mut s, mut c) = pack(json!({"role": "healer"}));
    let tank = s.others.get_mut(&2).unwrap();
    (tank.health, tank.at) = (40.0, [100.0, 0.0, 0.0]);
    assert!(f.heal_allies(&s, &mut c, 0.0));
    c.advance(0.1);
    assert_eq!(c.forward, 1, "it runs toward the tank");
}

#[test]
fn a_healer_uses_another_heal_while_one_cools_down() {
    let (mut f, mut s, mut c) = pack(json!({"role": "healer"}));
    s.me.as_mut().unwrap().health = 40.0;
    s.cooldowns.insert("mend".into(), 60.0);
    assert_eq!(uses(acts(&mut f, &mut s, &mut c, 1.0)), ["patch"]);
}

/// A sloppy healer takes its reaction to each new drop, not only the first.
#[test]
fn a_healer_reacts_to_each_drop() {
    let (mut f, mut s, mut c) = pack(json!({"role": "healer", "sloppiness": "casual", "seed": 3.0}));
    s.others.get_mut(&2).unwrap().health = 40.0;
    f.heal_allies(&s, &mut c, 0.0);
    assert!(f.heal_allies(&s, &mut c, 5.0), "never noticed");
    s.others.get_mut(&2).unwrap().health = 100.0;
    f.heal_allies(&s, &mut c, 6.0);
    s.others.get_mut(&2).unwrap().health = 40.0;
    assert!(!f.heal_allies(&s, &mut c, 6.0), "healed the second drop at once");
}

#[test]
fn a_crowd_controller_keeps_the_marked_held() {
    let (mut f, mut s, mut c) = pack(json!({"cc": true}));
    f.marked = vec![-3];
    assert_eq!(uses(acts(&mut f, &mut s, &mut c, 0.0)), ["sap"]);
    hear(
        &mut s,
        0.5,
        json!({"type": "statusOn", "id": -3, "status": "sapped", "lasts": 0}),
    );
    assert!(!f.control(&s, &mut c, 1.0), "sapped it again while it's held");
    hear(
        &mut s,
        4.0,
        json!({"type": "statusGone", "id": -3, "status": "sapped"}),
    );
    f.wait_till = 0.0;
    assert!(f.control(&s, &mut c, 5.0), "didn't put it back on");
}

#[test]
fn a_bot_waits_for_its_group_to_rest() {
    let (mut f, mut s, mut c) = pack(json!({}));
    f.waiting = true;
    s.aggro.remove(&-3);
    f.tick(&mut s, &mut c, 0.0);
    assert_eq!(f.current, 0, "pulled while the group rests");
    s.aggro.insert(-3, 1); // something's on it: it fights
    f.tick(&mut s, &mut c, 0.1);
    assert_ne!(f.current, 0, "stood still while hunted");
    assert!(!f.is_resting(), "resting with nothing to rest for");
}

//! Mobs aiming abilities at allies: the most hurt near, their summoner or the nearest of a
//! creature, walking into range of them first.

use std::sync::Arc;

use serde_json::{Value, json};
use wanderdelve_world::Creature;

use crate::combat::distance;
use crate::harness::{Fight, class_of, frost, goblin, placing};

const BOSS: i64 = -2;
const PRIEST: i64 = -3;

/// A hostile goblin whose one ability, by priority, is `mend`, a 30 ft heal of 10 aimed as the
/// fields `aim` says.
fn priest(id: &str, aim: Value) -> Creature {
    let mut mend = json!({"id": "mend", "target": "ally", "range": 30, "gcd": 1, "cooldown": 2,
        "effects": [{"type": "heal", "affects": "target", "amount": 10}]});
    for (k, v) in aim.as_object().unwrap() {
        mend[k] = v.clone();
    }
    let mut c = goblin(id, "Pyre Priest", "hostile");
    c.kit = Some(class_of(
        json!({"id": format!("creatures/{id}"), "abilities": [mend]}),
    ));
    c.tactics.r#type = "priority".into();
    c.tactics.abilities = vec!["mend".into()];
    c
}

/// A boss 40 ft north of the player and a priest aiming by `aim` 80 ft south of the boss, both
/// fighting the player, and the boss hurt to half.
fn fight(aim: Value) -> (Fight, i64) {
    let mut f = Fight::new();
    let boss = goblin("boss0001", "Boss", "hostile");
    f.cm.add_placed(
        BOSS,
        &placing("boss", "boss0001", [100.0, 0.0, 140.0], 1),
        Arc::new(boss),
        None,
    );
    let p = placing("priest", "prst0001", [100.0, 0.0, 60.0], 1);
    f.cm.add_placed(PRIEST, &p, Arc::new(priest("prst0001", aim)), None);
    let p = f.enter(1, Some(class_of(frost())), 1);
    let now = f.now();
    f.cm.draw_in(BOSS, p, now);
    f.cm.draw_in(PRIEST, p, now);
    let half = f.cm.get(BOSS).unwrap().max_health / 2.0;
    f.cm.set_health(BOSS, half);
    (f, p)
}

/// How a fight went: how near the priest came to the boss, and the most health each had, as the
/// player's swings take it off again.
struct Went {
    nearest: f64,
    boss: f64,
    priest: f64,
}

/// Passes `seconds` with the player kept alive.
fn fight_on(f: &mut Fight, p: i64, seconds: f64) -> Went {
    let most = f.cm.get(p).unwrap().max_health;
    let mut went = Went {
        nearest: f64::MAX,
        boss: f.health(BOSS),
        priest: f.health(PRIEST),
    };
    for _ in 0..(seconds / 0.05) as i64 {
        f.cm.set_health(p, most);
        f.pass(0.05);
        went.nearest = went.nearest.min(distance(f.at(PRIEST), f.at(BOSS)));
        went.boss = went.boss.max(f.health(BOSS));
        went.priest = went.priest.max(f.health(PRIEST));
    }
    went
}

#[test]
fn a_mob_walks_to_the_most_hurt_ally_and_heals_it() {
    let (mut f, p) = fight(json!({"aim": "hurt"}));
    let was = f.health(BOSS);
    let went = fight_on(&mut f, p, 6.0);
    assert!(went.boss > was, "the boss wasn't healed");
    assert!(
        went.nearest <= 30.0,
        "it healed from {} ft, out of range",
        went.nearest
    );
}

#[test]
fn a_mob_aims_at_the_nearest_of_a_creature_however_hurt_others_are() {
    let (mut f, p) = fight(json!({"aim": "creature", "aimCreature": "boss0001"}));
    let most = f.cm.get(PRIEST).unwrap().max_health;
    f.cm.set_health(PRIEST, most / 4.0);
    let (boss_was, priest_was) = (f.health(BOSS), f.health(PRIEST));
    let went = fight_on(&mut f, p, 6.0);
    assert!(went.boss > boss_was, "the boss wasn't healed");
    assert_eq!(went.priest, priest_was, "it healed itself");
}

#[test]
fn a_mob_with_no_ally_to_aim_at_fights_on() {
    let (mut f, p) = fight(json!({"aim": "hurt"}));
    let most = f.cm.get(BOSS).unwrap().max_health;
    f.cm.set_health(BOSS, most);
    fight_on(&mut f, p, 6.0);
    let at = f.at(PRIEST);
    assert!(
        distance(at, f.at(p)) < 20.0,
        "it didn't come for the player: it's at {at:?}"
    );
}

#[test]
fn an_add_aims_at_its_summoner() {
    let mut boss = goblin("boss0001", "Boss", "hostile");
    boss.classification = "boss".into();
    boss.kit = Some(class_of(json!({
        "id": "creatures/boss0001",
        "abilities": [{"id": "call", "target": "self", "gcd": 1, "cooldown": 60,
            "effects": [{"type": "summon", "creature": "tndr0001", "radius": 40}]}]
    })));
    boss.tactics.r#type = "priority".into();
    boss.tactics.abilities = vec!["call".into()];
    let mut f = Fight::new();
    f.cm.add_placed(
        BOSS,
        &placing("boss", "boss0001", [100.0, 0.0, 140.0], 1),
        Arc::new(boss),
        None,
    );
    f.cm.set_creatures(&[Arc::new(priest("tndr0001", json!({"aim": "summoner"})))]);
    let p = f.enter(1, Some(class_of(frost())), 1);
    let now = f.now();
    f.cm.draw_in(BOSS, p, now);
    f.pass(0.3);
    let half = f.cm.get(BOSS).unwrap().max_health / 2.0;
    f.cm.set_health(BOSS, half);
    let most = f.cm.get(p).unwrap().max_health;
    let mut highest = half;
    for _ in 0..100 {
        f.cm.set_health(p, most);
        f.pass(0.05);
        highest = highest.max(f.health(BOSS));
    }
    assert!(highest > half, "its add didn't heal it");
}

/// A fight whose boss marks its allies with `called`, and whose priest heals the boss only while
/// called, judging that as `called` says.
fn called_fight(called: Value) -> (Fight, i64) {
    let mut f = Fight::new();
    let mut boss = goblin("boss0001", "Boss", "hostile");
    boss.kit = Some(class_of(json!({"id": "creatures/boss0001",
        "abilities": [{"id": "call", "target": "none", "gcd": 1, "cooldown": 30, "effects": [
            {"type": "status", "affects": "allies", "radius": 120, "status": "called",
             "when": [{"targetIs": "other"}]}]}],
        "statuses": [{"id": "called", "name": "Called", "duration": 30}]})));
    boss.tactics.r#type = "priority".into();
    boss.tactics.abilities = vec!["call".into()];
    f.cm.add_placed(
        BOSS,
        &placing("boss", "boss0001", [100.0, 0.0, 140.0], 1),
        Arc::new(boss),
        None,
    );
    let aim = json!({"aim": "creature", "aimCreature": "boss0001", "requires": [called]});
    let p = placing("priest", "prst0001", [100.0, 0.0, 60.0], 1);
    f.cm.add_placed(PRIEST, &p, Arc::new(priest("prst0001", aim)), None);
    let p = f.enter(1, Some(class_of(frost())), 1);
    let now = f.now();
    f.cm.draw_in(BOSS, p, now);
    f.cm.draw_in(PRIEST, p, now);
    let half = f.cm.get(BOSS).unwrap().max_health / 2.0;
    f.cm.set_health(BOSS, half);
    (f, p)
}

#[test]
fn a_mob_acts_on_a_status_its_boss_put_on_it_when_the_condition_counts_anyones() {
    let (mut f, p) = called_fight(json!({"status": "called", "on": "self", "from": "anyone"}));
    let was = f.health(BOSS);
    assert!(
        fight_on(&mut f, p, 8.0).boss > was,
        "the called priest didn't heal the boss"
    );
    let (mut f, p) = called_fight(json!({"status": "called", "on": "self"}));
    let was = f.health(BOSS);
    assert!(
        fight_on(&mut f, p, 8.0).boss <= was,
        "the boss's status counted as the priest's own"
    );
}

/// A hostile goblin whose one ability, by priority, is `mark`, a 60 ft status aimed as `aim` says,
/// fighting two players, the first its tank and the second 30 ft off.
fn marking(aim: &str) -> (Fight, i64, i64) {
    marking_when(aim, json!([]))
}

/// marking, its status landing only `when` it says.
fn marking_when(aim: &str, when: Value) -> (Fight, i64, i64) {
    let mark = json!({"id": "mark", "target": "enemy", "range": 60, "gcd": 1, "cooldown": 2, "aim": aim,
        "effects": [{"type": "status", "affects": "target", "status": "marked", "when": when}]});
    let mut c = goblin("mrkr0001", "Marker", "hostile");
    c.kit = Some(class_of(json!({"id": "creatures/mrkr0001", "abilities": [mark],
        "statuses": [{"id": "marked", "name": "Marked", "duration": 30}]})));
    c.tactics.r#type = "priority".into();
    c.tactics.abilities = vec!["mark".into()];
    let mut f = Fight::new();
    f.cm.add_placed(
        BOSS,
        &placing("mark", "mrkr0001", [100.0, 0.0, 140.0], 1),
        Arc::new(c),
        None,
    );
    let tank = f.enter(1, Some(class_of(frost())), 1);
    let other = f.enter(2, Some(class_of(frost())), 1);
    let at = f.at(BOSS);
    f.cm.get_mut(tank).unwrap().body.at = [at[0], at[1], at[2] - 5.0];
    f.cm.get_mut(other).unwrap().body.at = [at[0], at[1], at[2] - 30.0];
    let now = f.now();
    f.cm.draw_in(BOSS, tank, now);
    f.cm.add_threat(BOSS, Some(other), 0.0, now);
    f.cm.add_threat(BOSS, Some(tank), 1000.0, now);
    (f, tank, other)
}

#[test]
fn a_mobs_ability_aimed_not_at_its_tank_goes_on_another_foe() {
    let (mut f, tank, other) = marking("notTank");
    f.pass(1.0);
    assert_eq!(f.mind(BOSS).target, tank);
    assert!(
        f.holds(other, "marked", BOSS) && !f.holds(tank, "marked", BOSS),
        "the mark went on the tank"
    );
}

#[test]
fn a_mobs_ability_aimed_farthest_goes_on_the_farthest_foe() {
    let (mut f, tank, other) = marking("farthest");
    f.pass(1.0);
    assert!(
        f.holds(other, "marked", BOSS) && !f.holds(tank, "marked", BOSS),
        "the mark went on the tank"
    );
}

#[test]
fn a_mob_knows_its_tank_from_its_other_foes() {
    let (mut f, tank, _) = marking_when("", json!([{"targetIs": "tank"}]));
    f.pass(1.0);
    assert!(f.holds(tank, "marked", BOSS), "its tank isn't its tank");
    let (mut f, tank, _) = marking_when("", json!([{"not": {"targetIs": "tank"}}]));
    f.pass(1.0);
    assert!(!f.holds(tank, "marked", BOSS), "its tank isn't its tank");
}

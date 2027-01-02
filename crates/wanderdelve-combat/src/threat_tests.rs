//! threat_test.go's tests: damage, healing and taunts making threat, and a mob picking whom to
//! fight by it.

use serde_json::json;
use wanderdelve_rules::combat::Effect;

use crate::combat::hit;
use crate::harness::Fight;
use crate::time::seconds;

/// Two players by the hostile goblin, the first of them the one it noticed (threat_test.go's
/// threatened).
fn threatened() -> (Fight, i64, i64, i64) {
    let (mut f, a) = Fight::goblins(0.99);
    f.pass(0.1);
    let b = f.enter(2, f.cm.get(a).unwrap().class().cloned(), 1);
    let mean = -2;
    let mind = f.mind(mean);
    assert!(mind.mode == "fight" && mind.target == a, "the goblin is {mind:?}");
    (f, a, b, mean)
}

fn threat(f: &Fight, m: i64, u: i64) -> f64 {
    f.mind(m).threat.get(&u).copied().unwrap_or(f64::NAN)
}

#[test]
fn damage_makes_threat_and_pulls_a_mob_past_its_target() {
    let (mut f, a, b, mean) = threatened();
    let now = f.now();
    f.cm.add_threat(mean, Some(a), 100.0, now);
    // From further off than its reach, passing by a tenth isn't enough.
    let at = f.cm.get(mean).unwrap().body.at;
    f.cm.get_mut(b).unwrap().body.at = [at[0] + 30.0, at[1], at[2]];
    f.cm.add_threat(mean, Some(b), 120.0, now);
    assert_eq!(f.cm.target(mean, now), Some(a), "at 120 against 100, from afar");
    f.cm.add_threat(mean, Some(b), 11.0, now);
    assert_eq!(f.cm.target(mean, now), Some(b), "at 131 against 100");
    assert_eq!(threat(&f, mean, b), 131.0);
}

#[test]
fn from_within_reach_a_tenth_pulls_a_mob() {
    let (mut f, a, b, mean) = threatened();
    let now = f.now();
    f.cm.add_threat(mean, Some(a), 100.0, now);
    f.cm.get_mut(b).unwrap().body.at = f.cm.get(mean).unwrap().body.at;
    f.cm.add_threat(mean, Some(b), 111.0, now);
    assert_eq!(f.cm.target(mean, now), Some(b), "at 111 against 100 in melee");
}

#[test]
fn healing_makes_threat_on_the_mobs_fighting_the_healed() {
    let (mut f, a, b, mean) = threatened();
    let now = f.now();
    f.cm.heal_threat_of(b, a, 40.0, &Default::default(), now);
    assert_eq!(threat(&f, mean, b), 20.0);
    assert!(
        f.mind(-3).threat.is_empty(),
        "healing made threat on a mob not fighting the one healed"
    );
}

#[test]
fn a_mob_whose_target_dies_fights_the_next_and_goes_home_with_no_one_left() {
    let (mut f, a, b, mean) = threatened();
    let now = f.now();
    f.cm.add_threat(mean, Some(b), 5.0, now);
    f.cm.drop_threat(a, now);
    let mind = f.mind(mean);
    assert!(
        mind.mode == "fight" && mind.target == b,
        "with its target gone, the goblin is {mind:?}"
    );
    f.cm.drop_threat(b, now);
    let mind = f.mind(mean);
    assert!(
        mind.mode == "home" && mind.threat.is_empty(),
        "with no one left, the goblin is {mind:?}"
    );
}

#[test]
fn healing_threat_is_split_among_the_mobs_that_see_it() {
    let (mut f, a, b, mean) = threatened();
    let now = f.now();
    f.cm.add_threat(-3, Some(a), 1.0, now);
    f.cm.heal_threat_of(b, a, 40.0, &Default::default(), now);
    assert!(
        threat(&f, mean, b) == 10.0 && threat(&f, -3, b) == 10.0,
        "threat = {:?} and {:?}",
        f.mind(mean).threat,
        f.mind(-3).threat
    );
}

#[test]
fn the_threat_stat_multiplies_threat() {
    let (mut f, a, _, mean) = threatened();
    f.add_statuses(
        a,
        json!([{"id": "tank", "name": "Tank", "effects": [{"type": "stat", "stat": "threat", "multiply": 5}]}]),
    );
    f.put_on(a, "tank", a);
    let now = f.now();
    f.cm.harm(Some(a), mean, 10.0, &mut hit(a, mean, "damage"), None, now);
    assert_eq!(threat(&f, mean, a), 50.0, "10 damage at 5 times threat");
}

#[test]
fn a_taunt_puts_you_level_with_the_top_and_holds_the_mob() {
    let (mut f, a, b, mean) = threatened();
    let now = f.now();
    f.cm.add_threat(mean, Some(a), 100.0, now);
    f.cm.add_threat(mean, Some(b), 1.0, now);
    let taunt = Effect {
        r#type: "taunt".into(),
        duration: 3.0,
        ..Effect::default()
    };
    f.cm.taunt(b, &taunt, mean, now);
    assert_eq!(threat(&f, mean, b), 100.0);
    assert_eq!(f.cm.target(mean, now), Some(b));
    f.cm.add_threat(mean, Some(a), 100.0, now);
    assert_eq!(
        f.cm.target(mean, now.add(seconds(2.0))),
        Some(b),
        "it left the taunter while the taunt held"
    );
    assert_eq!(
        f.cm.target(mean, now.add(seconds(4.0))),
        Some(a),
        "it stayed on the taunter once the taunt ran out"
    );
}

#[test]
fn a_threat_effect_clears_or_scales_yours() {
    let (mut f, a, b, mean) = threatened();
    let now = f.now();
    f.cm.add_threat(mean, Some(a), 100.0, now);
    f.cm.add_threat(mean, Some(b), 10.0, now);
    let half = Effect {
        r#type: "threat".into(),
        multiply: Some(0.5),
        ..Effect::default()
    };
    f.cm.change_threat(a, &half, mean, now);
    assert_eq!(threat(&f, mean, a), 50.0);
    let clear = Effect {
        r#type: "threat".into(),
        clear: true,
        ..Effect::default()
    };
    f.cm.change_threat(a, &clear, mean, now);
    let mind = f.mind(mean);
    assert!(
        !mind.threat.contains_key(&a) && mind.target == b,
        "after clearing, threat = {:?} and it fights {}",
        mind.threat,
        mind.target
    );
}

#[test]
fn a_mobs_threat_effect_on_itself_wipes_its_whole_table() {
    let (mut f, a, b, mean) = threatened();
    let now = f.now();
    f.cm.add_threat(mean, Some(a), 100.0, now);
    f.cm.add_threat(mean, Some(b), 10.0, now);
    let wipe = Effect {
        r#type: "threat".into(),
        clear: true,
        ..Effect::default()
    };
    assert!(f.cm.change_threat(mean, &wipe, mean, now));
    let mind = f.mind(mean);
    assert!(
        mind.mode == "fight" && mind.threat.len() == 2 && mind.threat.values().all(|&t| t == 0.0),
        "after the wipe it's {:?}, {:?}",
        mind.mode,
        mind.threat
    );
    f.cm.add_threat(mean, Some(b), 5.0, now);
    assert_eq!(
        f.cm.target(mean, now),
        Some(b),
        "the first to make threat after takes it"
    );
}

#[test]
fn redirected_threat_goes_to_the_one_you_aimed_at() {
    let (mut f, a, b, mean) = threatened();
    f.add_statuses(
        a,
        json!([{"id": "misd", "name": "Misdirect", "effects": [{"type": "redirectThreat", "to": "target", "seconds": 4}]}]),
    );
    f.put_on(a, "misd", a);
    f.held(a, "misd", a).unwrap().aimed_at = b;
    let now = f.now();
    f.cm.add_threat(mean, Some(a), 30.0, now);
    assert!(
        threat(&f, mean, b) == 30.0 && threat(&f, mean, a) == 0.0,
        "threat = {:?}",
        f.mind(mean).threat
    );
    f.cm.add_threat(mean, Some(a), 30.0, now.add(seconds(5.0)));
    assert_eq!(threat(&f, mean, a), 30.0, "after it ran out");
}

#[test]
fn those_near_hear_who_a_mob_fights() {
    let (mut f, a, b, mean) = threatened();
    f.heard(a, &[]);
    let now = f.now();
    f.cm.add_threat(mean, Some(a), 10.0, now);
    let taunt = Effect {
        r#type: "taunt".into(),
        duration: 3.0,
        ..Effect::default()
    };
    f.cm.taunt(b, &taunt, mean, now);
    f.pass(0.2);
    let got = f.heard(a, &["aggro"]);
    let last = got.last().expect("an aggro");
    assert!(last["target"] == b && last["id"] == mean, "aggro = {got:?}");
}

#[test]
fn a_spell_that_only_puts_a_status_on_a_mob_draws_it_into_the_fight() {
    let class = crate::harness::frost_with(
        json!([{"id": "slow0001", "name": "Slowed", "kind": "debuff", "duration": 10}]),
        json!([{"id": "slow", "target": "enemy", "range": 90,
            "effects": [{"type": "status", "affects": "target", "status": "slow0001"}]}]),
    );
    let (mut f, _) = Fight::goblins(0.99);
    let p = f.enter(5, Some(class), 1);
    let calm = -3;
    assert!(
        f.mind(calm).threat.is_empty(),
        "the calm goblin minds its own business"
    );
    f.cm.get_mut(p).unwrap().body.yaw = std::f64::consts::PI; // facing it, behind
    f.use_on(p, "slow", calm);
    f.pass(0.5);
    let mind = f.mind(calm);
    assert!(
        mind.threat.contains_key(&p),
        "slowing it put no one on its table: {mind:?}"
    );
    assert_eq!((mind.mode.as_str(), mind.target), ("fight", p));
}

#[test]
fn a_mob_turned_into_a_newt_is_drawn_in_but_does_nothing_till_it_breaks() {
    let class = crate::harness::frost_with(
        json!([{"id": "newt0001", "name": "Newt", "kind": "debuff", "duration": 30,
            "breaksOn": ["damage"], "effects": [{"type": "control", "control": "incapacitate"}]}]),
        json!([{"id": "newt", "target": "enemy", "range": 90,
            "effects": [{"type": "status", "affects": "target", "status": "newt0001"}]}]),
    );
    let (mut f, _) = Fight::goblins(0.99);
    let p = f.enter(5, Some(class), 1);
    let calm = -3;
    f.cm.get_mut(p).unwrap().body.yaw = std::f64::consts::PI; // facing it, behind
    f.use_on(p, "newt", calm);
    f.pass(0.5);
    assert_eq!(f.mind(calm).target, p, "newted, it knows who did it");
    let at = f.cm.get(calm).unwrap().body.at;
    f.heard(p, &["hit"]);
    f.pass(5.0);
    assert_eq!(
        f.cm.get(calm).unwrap().body.at,
        at,
        "a newt doesn't come after you"
    );
    let hits: Vec<_> = f
        .heard(p, &["hit"])
        .into_iter()
        .filter(|h| h["from"] == calm)
        .collect();
    assert!(hits.is_empty(), "a newt hit back: {hits:?}");
}

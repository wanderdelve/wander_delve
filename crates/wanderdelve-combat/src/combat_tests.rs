//! combat_test.go's tests of abilities, casts, channels, effect areas, dummies and auto-attacks.

use serde_json::{Value, json};
use wanderdelve_protocol::messages::Move;
use wanderdelve_rules::combat::mana_at;
use wanderdelve_rules::items::Item;

use crate::gear::geared;
use crate::harness::{Fight, class_of, frost, num};
use crate::{DUMMY_FORGETS, DUMMY_HEALTH, DUMMY_RESET_IDLE, time::secs};

fn kinds(got: &[Value]) -> Vec<String> {
    got.iter()
        .map(|m| m["type"].as_str().unwrap_or("").to_string())
        .collect()
}

#[test]
fn an_instant_ability_hits_the_dummy_and_costs_mana() {
    let (mut f, p) = Fight::fighting();
    f.use_(p, "zap");
    let got = f.heard(p, &["used"]);
    assert!(got.len() == 1 && got[0]["gcd"] == 1.5, "used = {got:?}");
    f.pass(0.6);
    let hits = f.heard(p, &["hit"]);
    assert!(
        hits.len() == 1
            && hits[0]["amount"] == 10.0
            && hits[0]["on"] == -1
            && hits[0]["health"] == DUMMY_HEALTH
            && hits[0]["dps"] == 10.0,
        "hits = {hits:?}"
    );
    let mana = f.cm.get(p).unwrap().fighter.as_ref().unwrap().resources["mana"];
    assert!(mana <= mana_at(1) - 100.0 + 25.0, "mana = {mana}");
}

#[test]
fn the_global_cooldown_and_no_cooldown_at_zero() {
    let (mut f, p) = Fight::fighting();
    f.use_(p, "zap");
    f.heard(p, &["used"]);
    f.use_(p, "zap");
    f.refusal(p, "not ready yet");
    f.use_(p, "mend"); // gcd 0 and facing the spot it stands on
    assert_eq!(f.heard(p, &["used"]).len(), 1, "off the gcd");
    f.pass(1.5);
    f.heard(p, &["hit"]);
    f.use_(p, "zap");
    assert_eq!(f.heard(p, &["used"]).len(), 1, "after the gcd");
}

#[test]
#[allow(clippy::approx_constant)] // as the Go test turns it
fn range_and_facing_and_targets() {
    let (mut f, p) = Fight::fighting();
    f.use_(p, "jab");
    f.refusal(p, "out of range");
    f.cm.get_mut(p).unwrap().body.yaw = 3.14; // turned away
    f.use_(p, "zap");
    f.refusal(p, "you're not facing it");
    f.cm.get_mut(p).unwrap().body.yaw = 0.0;
    f.use_on(p, "zap", 0);
    f.refusal(p, "you need an enemy targeted");
    f.use_(p, "nothing");
    f.refusal(p, "you don't know that");
}

#[test]
fn a_cast_lands_after_its_time_and_flight_and_cools_down() {
    let (mut f, p) = Fight::fighting();
    f.use_(p, "bolt");
    f.pass(1.9);
    let got = f.heard(p, &["hit", "cooldown"]);
    assert!(got.is_empty(), "early: {got:?}");
    f.pass(0.2); // let go at 2 s: the cooldown starts, the bolt's still flying 1 s
    let got = f.heard(p, &["hit", "cooldown"]);
    assert!(got.len() == 1 && got[0]["type"] == "cooldown", "let go: {got:?}");
    f.pass(1.0);
    let hits = f.heard(p, &["hit"]);
    assert!(
        hits.len() == 2
            && hits[0]["amount"] == 5.0
            && hits[1]["status"] == "chill001"
            && hits[1]["lasts"] == 3.0,
        "hits = {hits:?}"
    );
    f.use_(p, "bolt");
    f.refusal(p, "not ready yet");
    f.pass(8.0);
    f.use_(p, "bolt");
    assert_eq!(f.heard(p, &["used"]).len(), 1, "after the cooldown");
}

#[test]
fn moving_stops_a_cast() {
    let (mut f, p) = Fight::fighting();
    f.use_(p, "bolt");
    f.heard(p, &["used"]);
    let walking = Move {
        forward: 1,
        gait: "run".into(),
        ..Move::default()
    };
    f.cm.place(p, "main", [100.0, 0.0, 101.0], 0.0, walking);
    f.cm.interrupt_moving(p);
    assert_eq!(f.heard(p, &["stopped"]).len(), 1);
    f.pass(4.0);
    let got = f.heard(p, &["hit", "cooldown"]);
    assert!(got.is_empty(), "landed anyway: {got:?}");
    f.use_(p, "bolt"); // still walking
    f.refusal(p, "you can't do that while moving");
}

#[test]
fn a_channel_ticks_and_stops() {
    let (mut f, p) = Fight::fighting();
    f.use_(p, "drain");
    f.pass(2.1);
    assert_eq!(f.heard(p, &["hit"]).len(), 2);
    f.cm.stop_cast(p);
    f.pass(2.0);
    assert!(f.heard(p, &["hit"]).is_empty(), "after stopping");
}

#[test]
fn a_channel_with_a_cast_time_ticks_after_it_and_then_ends() {
    let (mut f, p) = Fight::fighting();
    f.use_(p, "siphon");
    f.pass(0.9);
    assert!(f.heard(p, &["hit"]).is_empty(), "during the cast");
    f.pass(2.2);
    assert_eq!(f.heard(p, &["hit"]).len(), 2);
    assert!(
        f.cm.get(p).unwrap().fighter.as_ref().unwrap().cast.is_none(),
        "still channelling"
    );
}

#[test]
fn effect_areas_reach_who_they_reach() {
    let (mut f, p) = Fight::fighting();
    f.use_(p, "far");
    f.pass(1.6);
    assert!(f.heard(p, &["hit"]).is_empty(), "too far");
    f.use_(p, "nova");
    f.pass(0.1);
    let got = f.heard(p, &["hit"]);
    assert!(got.len() == 1 && got[0]["amount"] == 7.0, "hits = {got:?}");
}

#[test]
fn a_dummy_stays_at_full_health_and_its_tally_resets() {
    let (mut f, p) = Fight::fighting();
    f.use_(p, "nova");
    f.pass(0.1);
    let got = f.heard(p, &["hit"]);
    assert!(
        got.len() == 1 && num(&got[0]["amount"]) > 0.0 && got[0]["health"] == DUMMY_HEALTH,
        "hits = {got:?}"
    );
    assert_eq!(f.health(-1), DUMMY_HEALTH);
    assert!(f.cm.get(-1).unwrap().mob.as_ref().unwrap().damage > 0.0);
    f.pass(secs(DUMMY_RESET_IDLE) + 0.1);
    assert_eq!(f.cm.get(-1).unwrap().mob.as_ref().unwrap().damage, 0.0);
}

#[test]
fn others_near_see_abilities() {
    let (mut f, p) = Fight::fighting();
    let o = f.enter(2, Some(class_of(frost())), 1);
    f.use_(p, "nova");
    f.pass(0.1);
    assert_eq!(f.heard(o, &["used", "hit"]).len(), 2);
}

#[test]
fn leaving_drops_what_was_coming() {
    let (mut f, p) = Fight::fighting();
    f.use_(p, "bolt");
    f.cm.remove(p);
    f.pass(5.0); // nothing to crash on
}

#[test]
fn combat_debug_logs_what_abilities_do() {
    let (mut f, p) = Fight::fighting();
    f.use_(p, "zap");
    f.pass(2.0);
    assert!(f.heard(p, &["log"]).is_empty(), "logged with it off");
    f.cm.state.debugging.insert(p);
    f.use_(p, "zap");
    f.pass(2.0);
    let lines: Vec<String> = f
        .heard(p, &["log"])
        .iter()
        .map(|m| format!("{}: {}", m["kind"].as_str().unwrap(), m["text"].as_str().unwrap()))
        .collect();
    assert_eq!(
        lines,
        [
            "debug: : spent 100 mana",
            "debug:  on Training Dummy: damage 10 from 10, crit false"
        ]
    );
}

#[test]
fn a_character_with_no_class_enters_with_health() {
    let mut f = Fight::new();
    let p = f.enter(1, None, 1);
    let u = f.cm.get(p).unwrap();
    assert_eq!((u.health, u.max_health), (100.0, 100.0));
}

#[test]
fn you_cant_use_what_you_dont_know() {
    let (mut f, p) = Fight::fighting();
    *f.class_mut(p) = serde_json::from_value(json!({
        "id": "frst0001", "abilities": [{"id": "zap", "level": 2, "target": "enemy"}]
    }))
    .unwrap();
    f.heard(p, &["refused"]);
    f.use_(p, "zap");
    f.refusal(p, "you don't know that");
}

#[test]
fn auto_attack_swings_until_stopped() {
    let (mut f, p) = Fight::fighting();
    f.cm.get_mut(p).unwrap().body.at[2] += 12.0; // the dummy's 20 ft north
    f.cm.attack(p, -1);
    f.pass(2.5);
    let seen = f.heard(p, &["attacking", "swung", "hit"]);
    assert_eq!(kinds(&seen), ["attacking", "swung", "hit", "swung", "hit"]);
    let want = geared(f.cm.get(p).unwrap()).weapon_hit(&mut || 0.5).round();
    let hit = &seen[2];
    assert!(
        hit["amount"] == want && hit.get("ability").is_none() && hit["on"] == -1,
        "hit = {hit:?}, want {want}"
    );
    f.cm.attack(p, 0);
    f.pass(5.0);
    let got = f.heard(p, &["attacking", "swung"]);
    assert!(
        got.len() == 1
            && got[0]["type"] == "attacking"
            && (got[0].get("target").is_none() || got[0]["target"] == 0),
        "after stopping = {got:?}"
    );
}

#[test]
fn auto_attack_says_once_when_out_of_reach_and_waits() {
    let (mut f, p) = Fight::fighting();
    f.cm.attack(p, -1);
    f.pass(3.0);
    let got = f.heard(p, &["refused", "swung"]);
    assert!(
        got.len() == 1 && got[0]["why"] == "out of range",
        "out of reach = {got:?}"
    );
    f.cm.get_mut(p).unwrap().body.at[2] += 12.0;
    f.pass(0.1);
    assert_eq!(f.heard(p, &["swung"]).len(), 1, "back in reach");
}

#[test]
fn a_melee_ability_starts_auto_attack() {
    let (mut f, p) = Fight::fighting();
    f.cm.get_mut(p).unwrap().body.at[2] += 12.0;
    f.use_(p, "jab");
    let got = f.heard(p, &["attacking"]);
    assert!(got.len() == 1 && got[0]["target"] == -1, "attacking = {got:?}");
}

#[test]
fn attacks_can_miss() {
    let (mut f, p) = Fight::fighting();
    f.set_dice(0.0);
    f.use_(p, "zap");
    f.pass(0.6);
    let hits = f.heard(p, &["hit"]);
    assert!(
        hits.len() == 1
            && hits[0]["missed"] == true
            && hits[0].get("amount").is_none()
            && hits[0]["health"] == DUMMY_HEALTH,
        "hits = {hits:?}"
    );
}

#[test]
fn resources_say_their_most() {
    let (mut f, p) = Fight::fighting();
    f.use_(p, "zap");
    f.pass(1.0);
    let got = f.heard(p, &["resources"]);
    assert!(
        !got.is_empty() && got[0]["max"]["mana"] == mana_at(1),
        "resources = {got:?}"
    );
}

/// Gives p's class abilities with conditions (combat_test.go's conditional).
fn conditional(f: &mut Fight, p: i64, abilities: Value) {
    let class = f.class_mut(p);
    for a in abilities.as_array().unwrap() {
        class.abilities.push(serde_json::from_value(a.clone()).unwrap());
    }
    for s in [
        json!({"id": "oath", "name": "Oath"}),
        json!({"id": "wound", "name": "Wound", "duration": 9}),
    ] {
        class.statuses.push(serde_json::from_value(s).unwrap());
    }
}

#[test]
fn requires_refuses_with_a_reason() {
    let (mut f, p) = Fight::fighting();
    conditional(
        &mut f,
        p,
        json!([{"id": "finish", "target": "enemy", "range": 30, "requires": [{"health": "target", "below": 20}]}]),
    );
    f.use_(p, "finish");
    f.refusal(p, "your target's health is too high");
    f.cm.get_mut(-1).unwrap().health = 100.0;
    f.use_(p, "finish");
    assert_eq!(f.heard(p, &["used"]).len(), 1);
}

#[test]
fn an_effect_lands_only_when_its_conditions_hold() {
    let (mut f, p) = Fight::fighting();
    let wounded = json!({"status": "wound", "on": "target"});
    conditional(
        &mut f,
        p,
        json!([
            {"id": "flay", "target": "enemy", "range": 30, "effects": [
                {"type": "damage", "affects": "target", "amount": 1, "when": [{"not": wounded}]},
                {"type": "damage", "affects": "target", "amount": 5, "when": [wounded]}]},
            {"id": "cut", "target": "enemy", "range": 30, "effects": [{"type": "status", "affects": "target", "status": "wound"}]}
        ]),
    );
    f.use_(p, "flay");
    f.pass(2.0);
    let got = f.heard(p, &["hit"]);
    assert!(
        got.len() == 1 && got[0]["amount"] == 1.0,
        "unwounded hits = {got:?}"
    );
    f.use_(p, "cut");
    f.pass(2.0);
    f.use_(p, "flay");
    f.pass(2.0);
    let got = f.heard(p, &["hit"]);
    assert!(
        got.len() == 2 && got[1]["amount"] == 5.0,
        "wounded hits = {got:?}"
    );
}

#[test]
fn an_ability_reads_its_conditions_before_any_effect_lands() {
    let (mut f, p) = Fight::fighting();
    let has = json!({"status": "oath", "on": "self"});
    conditional(
        &mut f,
        p,
        json!([{"id": "swear", "target": "self", "effects": [
            {"type": "status", "affects": "self", "status": "oath", "when": [{"not": has}]},
            {"type": "damage", "affects": "target", "amount": 3, "when": [has]}]}]),
    );
    f.use_(p, "swear");
    f.pass(2.0);
    let got = f.heard(p, &["hit"]);
    assert!(
        got.len() == 1 && got[0]["status"] == "oath",
        "the status landing mustn't set off the next effect: {got:?}"
    );
}

#[test]
fn a_status_with_no_duration_stays() {
    let (mut f, p) = Fight::fighting();
    conditional(
        &mut f,
        p,
        json!([{"id": "swear", "target": "self", "effects": [{"type": "status", "affects": "self", "status": "oath"}]}]),
    );
    f.use_(p, "swear");
    f.pass(60.0);
    assert!(f.holds(p, "oath", p), "it ran out");
}

#[test]
fn being_in_combat_follows_attacking() {
    let (mut f, p) = Fight::fighting();
    conditional(
        &mut f,
        p,
        json!([{"id": "angry", "target": "self", "requires": [{"inCombat": true}]}]),
    );
    f.use_(p, "angry");
    f.refusal(p, "you need to be in combat");
    f.use_(p, "zap");
    f.pass(2.0);
    f.heard(p, &["used", "hit"]);
    f.use_(p, "angry");
    assert!(f.heard(p, &["refused"]).is_empty());
    f.pass(secs(DUMMY_FORGETS));
    f.use_(p, "angry");
    f.refusal(p, "you need to be in combat");
}

#[test]
fn you_dont_miss_yourself() {
    let (mut f, p) = Fight::fighting();
    f.set_dice(0.0);
    conditional(
        &mut f,
        p,
        json!([{"id": "bleed", "target": "self", "effects": [{"type": "damage", "affects": "self", "amount": 3}]}]),
    );
    let before = f.health(p);
    f.use_(p, "bleed");
    f.pass(1.0);
    assert!(f.health(p) < before, "health = {}", f.health(p));
}

#[test]
fn an_ability_can_need_a_shield() {
    let (mut f, p) = Fight::fighting();
    conditional(
        &mut f,
        p,
        json!([{"id": "slam", "target": "self", "requires": [{"wielding": "shield"}]}]),
    );
    let item = |slot: &str, kind: &str| Item {
        slot: slot.into(),
        weapon_type: kind.into(),
        ..Item::default()
    };
    f.cm.get_mut(p).unwrap().fighter.as_mut().unwrap().gear =
        vec![item("mainHand", "sword"), item("offHand", "sword")];
    f.use_(p, "slam");
    f.refusal(p, "you need a shield");
    f.cm.get_mut(p).unwrap().fighter.as_mut().unwrap().gear[1].weapon_type = "shield".into();
    f.use_(p, "slam");
    assert!(f.heard(p, &["refused"]).is_empty(), "with a shield");
}

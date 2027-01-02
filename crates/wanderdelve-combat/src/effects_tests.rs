//! effects_test.go's tests of cooldown, dispel, interrupt and control effects.

use std::sync::Arc;

use serde_json::{Value, json};
use wanderdelve_protocol::messages::HitFromServer;

use crate::combat::ready_in;
use crate::harness::{Fight, frost_with, num};
use crate::time::seconds;
use crate::{Held, StatusKey};

/// The last cooldown p's bar was told for an ability (effects_test.go's lastCooldown).
fn last_cooldown(f: &mut Fight, p: i64, ability: &str) -> f64 {
    let got = f.heard(p, &["cooldown"]);
    let last = got.iter().rev().find(|m| m["ability"] == ability);
    num(&last.unwrap_or_else(|| panic!("heard no cooldown for {ability}: {got:?}"))["seconds"])
}

/// A fight with an ability on a 30 s cooldown, and another that works on it (effects_test.go's
/// spending).
fn spending(charges: i64, effect: Value) -> (Fight, i64) {
    Fight::fighting_as(frost_with(
        json!([{"id": "unused", "name": "Unused"}]),
        json!([
            {"id": "worka", "name": "Work", "target": "self", "gcd": 0, "effects": [effect]},
            {"id": "big", "name": "Big", "target": "self", "gcd": 0, "cooldown": 30, "charges": charges, "tags": ["spender"]}
        ]),
    ))
}

fn spent(f: &Fight, p: i64, ability: &str) -> usize {
    let fighter = f.cm.get(p).unwrap().fighter.as_ref().unwrap();
    fighter.cooldowns.get(ability).map_or(0, Vec::len)
}

#[test]
fn cooldown_effect_takes_time_off() {
    let (mut f, p) = spending(
        1,
        json!({"type": "cooldown", "affects": "self", "abilities": ["big"], "by": 10}),
    );
    f.use_(p, "big");
    f.pass(0.05);
    f.heard(p, &[]);
    f.use_(p, "worka");
    f.pass(0.05);
    let got = last_cooldown(&mut f, p, "big");
    assert!(
        (19.8..=20.0).contains(&got),
        "the bar was told {got} s, want about 20"
    );
    f.pass(15.0);
    f.use_(p, "big");
    f.pass(0.05);
    assert_eq!(
        f.heard(p, &["refused"]).len(),
        1,
        "15 s in it should still be cooling"
    );
    f.pass(6.0);
    f.use_(p, "big");
    f.pass(0.05);
    assert!(f.heard(p, &["refused"]).is_empty(), "21 s in it should be ready");
}

#[test]
fn abilities_of_a_cooldown_group_wait_together_for_a_charge() {
    let ability = |id: &str, group: &str| json!({"id": id, "name": id, "target": "self", "gcd": 0, "cooldown": 30, "charges": 2, "cooldownGroup": group});
    let (mut f, p) = Fight::fighting_as(frost_with(
        json!([{"id": "unused", "name": "Unused"}]),
        json!([
            ability("one", "pair"),
            ability("two", "pair"),
            ability("pair", "")
        ]),
    ));
    let waits = |f: &Fight| {
        let fighter = f.cm.get(p).unwrap().fighter.as_ref().unwrap();
        let class = fighter.class.as_ref().unwrap();
        ["one", "two", "pair"].map(|id| ready_in(fighter, class.ability(id).unwrap(), f.cm.now()).round())
    };
    f.use_(p, "one");
    f.pass(10.0);
    assert_eq!(waits(&f), [0.0; 3], "a charge is left");
    f.use_(p, "two");
    f.pass(1.0);
    assert_eq!(
        waits(&f),
        [19.0, 19.0, 0.0],
        "till the first is back, and not one named like it"
    );
}

#[test]
fn cooldown_effect_resets_by_tag() {
    let (mut f, p) = spending(
        2,
        json!({"type": "cooldown", "affects": "self", "tag": "spender", "reset": true}),
    );
    f.use_(p, "big");
    f.use_(p, "big");
    f.pass(0.05);
    f.heard(p, &[]);
    f.use_(p, "worka");
    f.pass(0.05);
    assert_eq!(last_cooldown(&mut f, p, "big"), 0.0);
    assert_eq!(spent(&f, p, "big"), 0, "charges still spent");
}

#[test]
fn cooldown_effect_gives_charges_back() {
    let (mut f, p) = spending(
        2,
        json!({"type": "cooldown", "affects": "self", "abilities": ["big"], "charges": 1}),
    );
    f.use_(p, "big");
    f.pass(0.05);
    assert_eq!(last_cooldown(&mut f, p, "big"), 0.0, "with a charge left");
    f.use_(p, "big");
    f.pass(0.05);
    let got = last_cooldown(&mut f, p, "big");
    assert!(
        (29.0..=30.0).contains(&got),
        "with none left the bar was told {got} s"
    );
    f.use_(p, "worka");
    f.pass(0.05);
    assert_eq!(last_cooldown(&mut f, p, "big"), 0.0, "with one back");
    assert_eq!(spent(&f, p, "big"), 1);
}

/// Abilities to put each status on yourself or the dummy (`me<id>` and `it<id>`).
fn putting(statuses: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    for s in statuses.as_array().unwrap() {
        let id = s["id"].as_str().unwrap();
        out.push(
            json!({"id": format!("me{id}"), "name": "Me", "target": "self", "gcd": 0,
            "effects": [{"type": "status", "affects": "self", "status": id}]}),
        );
        out.push(
            json!({"id": format!("it{id}"), "name": "It", "target": "enemy", "gcd": 0, "range": 100,
            "effects": [{"type": "status", "affects": "target", "status": id}]}),
        );
    }
    out
}

/// A fight where the player can put each status on itself or the dummy, and has a dispel
/// (effects_test.go's dispelling), with more abilities.
pub(crate) fn dispelling_with(statuses: Value, dispel: Value, more: Value) -> (Fight, i64) {
    let mut abilities = putting(&statuses);
    abilities.push(
        json!({"id": "clean", "name": "Clean", "target": "any", "gcd": 0, "range": 100, "effects": [dispel]}),
    );
    abilities.extend(more.as_array().cloned().unwrap_or_default());
    Fight::fighting_as(frost_with(statuses, Value::Array(abilities)))
}

fn dispelling(statuses: Value, dispel: Value) -> (Fight, i64) {
    dispelling_with(statuses, dispel, json!([]))
}

/// The ids of the statuses a unit holds.
fn holding(f: &Fight, on: i64) -> Vec<String> {
    f.cm.get(on)
        .unwrap()
        .statuses
        .keys()
        .map(|k| k.id.clone())
        .collect()
}

#[test]
fn dispel_by_kind_control_slow_and_tag() {
    let statuses = json!([
        {"id": "pois", "name": "Poison", "kind": "debuff", "dispel": "poison"},
        {"id": "fire", "name": "Burn", "kind": "debuff", "dispel": "magic"},
        {"id": "hold", "name": "Hold", "kind": "debuff", "effects": [{"type": "control", "control": "root"}]},
        {"id": "slow", "name": "Slow", "kind": "debuff", "effects": [{"type": "stat", "stat": "movementSpeed", "multiply": 0.5}]},
        {"id": "mark", "name": "Mark", "kind": "debuff", "tags": ["curse-ish"]},
        {"id": "none", "name": "Stuck", "kind": "debuff"}
    ]);
    for (mut dispel, gone) in [
        (json!({"dispels": ["poison", "disease"]}), "pois"),
        (json!({"dispels": ["stun", "root"]}), "hold"),
        (json!({"dispels": ["slow"]}), "slow"),
        (json!({"tags": ["curse-ish"]}), "mark"),
    ] {
        dispel["type"] = json!("dispel");
        dispel["affects"] = json!("target");
        let (mut f, p) = dispelling(statuses.clone(), dispel.clone());
        for s in statuses.as_array().unwrap() {
            f.use_(p, &format!("me{}", s["id"].as_str().unwrap()));
        }
        f.pass(0.05);
        f.heard(p, &[]);
        f.use_on(p, "clean", 0);
        f.pass(0.05);
        for s in statuses.as_array().unwrap() {
            let id = s["id"].as_str().unwrap();
            let have = f.holds(p, id, p);
            assert!(have != (id == gone), "{dispel}: {id} held = {have}");
        }
        let got = f.heard(p, &["hit"]);
        assert!(
            got.len() == 1 && got[0]["removed"] == gone && got[0]["class"] == "frst0001",
            "{dispel}: hits = {got:?}"
        );
    }
}

#[test]
fn dispel_counts_oldest_first() {
    let statuses = json!([
        {"id": "aaa", "name": "A", "kind": "debuff", "dispel": "magic"},
        {"id": "bbb", "name": "B", "kind": "debuff", "dispel": "magic"},
        {"id": "ccc", "name": "C", "kind": "debuff", "dispel": "magic"}
    ]);
    let (mut f, p) = dispelling(
        statuses,
        json!({"type": "dispel", "affects": "target", "dispels": ["magic"], "count": 2}),
    );
    for id in ["meccc", "mebbb", "meaaa"] {
        f.use_(p, id);
        f.pass(0.05);
    }
    f.use_on(p, "clean", 0);
    f.pass(0.05);
    assert_eq!(holding(&f, p), ["aaa"]);
}

/// A dispel takes what harms a friend and what helps an enemy, not the other way round.
#[test]
fn dispel_leaves_friends_buffs_and_enemies_debuffs() {
    let statuses = json!([
        {"id": "good", "name": "Good", "kind": "buff", "dispel": "magic"},
        {"id": "bad", "name": "Bad", "kind": "debuff", "dispel": "magic"}
    ]);
    let (mut f, p) = dispelling(
        statuses,
        json!({"type": "dispel", "affects": "target", "dispels": ["magic"], "count": 2}),
    );
    for id in ["megood", "mebad", "itgood", "itbad"] {
        f.use_(p, id);
    }
    f.pass(0.05);
    f.use_on(p, "clean", 0);
    f.use_on(p, "clean", -1);
    f.pass(0.05);
    assert_eq!(holding(&f, p), ["good"], "on you");
    assert_eq!(holding(&f, -1), ["bad"], "on the dummy");
}

#[test]
fn any_target_takes_enemies_and_friends() {
    let (mut f, p) = dispelling(
        json!([]),
        json!({"type": "heal", "affects": "target", "amount": 5}),
    );
    f.cm.get_mut(-1).unwrap().health = 10.0;
    f.cm.get_mut(p).unwrap().health = 10.0;
    f.use_on(p, "clean", -1);
    f.pass(0.05);
    let (it, you) = (f.health(-1), f.health(p));
    assert!(
        it == 15.0 && (10.0..15.0).contains(&you),
        "on the dummy: it has {it}, you have {you}"
    );
    f.use_on(p, "clean", 0);
    f.pass(0.05);
    let (it, you) = (f.health(-1), f.health(p));
    assert!(
        it == 15.0 && you >= 15.0,
        "with no target: it has {it}, you have {you}"
    );
}

/// Two players, one with a 2 s frost cast and a holy instant, and one who can stop it
/// (effects_test.go's interrupting).
fn interrupting() -> (Fight, i64, i64) {
    interrupting_with(false)
}

/// interrupting, the bolt `uninterruptible` or not.
fn interrupting_with(uninterruptible: bool) -> (Fight, i64, i64) {
    let class = frost_with(
        json!([]),
        json!([
            {"id": "icecast", "name": "Bolt", "school": "frost", "target": "self", "gcd": 0, "castTime": 2,
             "uninterruptible": uninterruptible},
            {"id": "chill", "name": "Chill", "school": "frost", "target": "self", "gcd": 0},
            {"id": "glow", "name": "Glow", "school": "holy", "target": "self", "gcd": 0},
            {"id": "hush", "name": "Hush", "target": "ally", "gcd": 0, "range": 100,
             "effects": [{"type": "interrupt", "affects": "target", "lockout": 4}]}
        ]),
    );
    let (mut f, p) = Fight::fighting_as(class.clone());
    let other = f.enter(2, Some(class), 1);
    f.tick();
    (f, p, other)
}

#[test]
fn interrupt_stops_a_cast_and_locks_its_school() {
    let (mut f, p, other) = interrupting();
    f.use_(other, "icecast");
    f.pass(0.5);
    f.heard(p, &[]);
    f.heard(other, &[]);
    f.use_on(p, "hush", other);
    f.pass(0.05);
    assert!(
        f.cm.get(other).unwrap().fighter.as_ref().unwrap().cast.is_none(),
        "the cast went on"
    );
    let got = f.heard(other, &["lockout", "stopped"]);
    assert!(
        got.len() == 2
            && got[0]["type"] == "stopped"
            && got[1]["school"] == "frost"
            && got[1]["seconds"] == 4.0,
        "they heard {got:?}"
    );
    let hits = f.heard(p, &["hit"]);
    assert!(
        hits.len() == 1 && hits[0]["stopped"] == "icecast",
        "hits = {hits:?}"
    );
    f.use_(other, "chill");
    f.use_(other, "glow");
    f.pass(0.05);
    let got = f.heard(other, &["refused"]);
    assert!(
        got.len() == 1 && got[0]["ability"] == "chill",
        "refused = {got:?}"
    );
    f.pass(4.0);
    f.use_(other, "chill");
    f.pass(0.05);
    assert!(f.heard(other, &["refused"]).is_empty(), "still locked out");
}

#[test]
fn an_uninterruptible_cast_goes_on() {
    let (mut f, p, other) = interrupting_with(true);
    f.use_(other, "icecast");
    f.pass(0.5);
    f.heard(p, &[]);
    f.use_on(p, "hush", other);
    f.pass(0.05);
    assert!(
        f.cm.get(other).unwrap().fighter.as_ref().unwrap().cast.is_some(),
        "the cast was stopped"
    );
    let hits = f.heard(p, &["hit"]);
    assert!(
        hits.len() == 1 && hits[0]["avoided"] == "immune",
        "hits = {hits:?}"
    );
}

#[test]
fn interrupt_with_nothing_to_stop() {
    let (mut f, p, other) = interrupting();
    f.heard(p, &[]);
    f.heard(other, &[]);
    f.use_on(p, "hush", other);
    f.pass(0.05);
    assert!(f.heard(other, &["lockout"]).is_empty());
    assert!(f.heard(p, &["hit"]).is_empty());
}

#[test]
fn units_show_what_they_hold() {
    let (mut f, p) = dispelling(
        json!([{"id": "mark", "name": "Mark", "kind": "debuff", "duration": 20}]),
        json!({"type": "dispel", "affects": "target", "tags": ["none"]}),
    );
    f.heard(p, &[]);
    f.use_(p, "itmark");
    f.pass(0.05);
    let got = f.heard(p, &["statusOn"]);
    assert!(
        got.len() == 1
            && got[0]["id"] == -1
            && got[0]["status"] == "mark"
            && got[0]["class"] == "frst0001"
            && got[0]["stacks"] == 1
            && got[0]["from"] == p
            && got[0]["lasts"] == 20.0,
        "statusOn = {got:?}"
    );
}

/// A fight where the player can hold itself with a control for 5 s (effects_test.go's controlled).
fn controlled(control: &str) -> (Fight, i64) {
    dispelling_with(
        json!([{"id": "held", "name": "Held", "kind": "debuff", "duration": 5,
            "effects": [{"type": "control", "control": control}]}]),
        json!({"type": "dispel", "affects": "self"}),
        json!([
            {"id": "sing", "name": "Sing", "school": "holy", "target": "self", "gcd": 0},
            {"id": "singing", "name": "Singing", "school": "holy", "target": "self", "gcd": 0, "castTime": 3},
            {"id": "punch", "name": "Punch", "school": "physical", "target": "self", "gcd": 0, "range": "melee"}
        ]),
    )
}

#[test]
fn stun_stops_everything_until_it_ends() {
    let (mut f, p) = controlled("stun");
    f.use_(p, "singing");
    f.pass(0.1);
    f.heard(p, &[]);
    // Put on by hand, as the Go test does, since the cast keeps you from using anything.
    let now = f.now();
    let class =
        f.cm.get(p)
            .unwrap()
            .fighter
            .as_ref()
            .unwrap()
            .class
            .clone()
            .unwrap();
    let mut held = Held::new(
        Arc::new(class.status("held").unwrap().clone()),
        "frst0001",
        None,
        now,
    );
    held.until = now.add(seconds(5.0));
    held.serial = f.cm.serial();
    f.cm.get_mut(p)
        .unwrap()
        .statuses
        .insert(StatusKey::new("held", p), held);
    f.pass(0.1);
    let got = f.heard(p, &["controls", "stopped"]);
    assert_eq!(got.len(), 2, "heard {got:?}");
    assert!(
        f.cm.get(p).unwrap().fighter.as_ref().unwrap().cast.is_none(),
        "the cast went on"
    );
    f.use_(p, "punch");
    f.pass(0.05);
    f.refusal(p, "you're stunned");
    let now = f.now();
    assert!(f.cm.fighter_state(p, now).iter().any(|s| s == "stunned"));
    f.pass(5.1);
    let got = f.heard(p, &["controls"]);
    assert!(
        got.len() == 1 && got[0]["controls"].as_array().is_none_or(Vec::is_empty),
        "after it ended: {got:?}"
    );
    f.use_(p, "punch");
    f.pass(0.05);
    assert!(f.heard(p, &["refused"]).is_empty());
}

#[test]
fn root_holds_you_still_but_you_can_act() {
    let (mut f, p) = controlled("root");
    f.use_(p, "meheld");
    f.pass(0.1);
    f.heard(p, &[]);
    f.use_(p, "sing");
    f.pass(0.05);
    assert!(f.heard(p, &["refused"]).is_empty());
}

#[test]
fn silence_stops_holy_casts_not_fists() {
    let (mut f, p) = controlled("silence");
    f.use_(p, "meheld");
    f.pass(0.05);
    f.use_(p, "singing");
    f.pass(0.05);
    f.refusal(p, "you're silenced");
    f.use_(p, "punch");
    f.pass(0.05);
    assert!(f.heard(p, &["refused"]).is_empty());
}

#[test]
fn damage_breaks_fear() {
    let (mut f, p) = controlled("fear");
    f.use_(p, "itheld");
    f.pass(0.05);
    assert!(f.holds(-1, "held", p), "it never landed");
    let now = f.now();
    f.cm.harm(Some(p), -1, 1.0, &mut HitFromServer::default(), None, now);
    assert!(!f.holds(-1, "held", p), "damage didn't break it");
}

#[test]
fn disarm_stops_swings() {
    let (mut f, p) = controlled("disarm");
    f.use_(p, "meheld");
    f.pass(0.05);
    f.cm.get_mut(p).unwrap().body.at[2] += 12.0;
    f.cm.attack(p, -1);
    f.heard(p, &[]);
    f.pass(3.0);
    assert!(f.heard(p, &["swung"]).is_empty());
}

#[test]
fn an_ability_used_while_controlled_breaks_a_stun() {
    let (mut f, p) = dispelling_with(
        json!([{"id": "daze", "name": "Daze", "kind": "debuff", "duration": 10,
                "effects": [{"type": "control", "control": "stun"}]}]),
        json!({"type": "dispel", "affects": "self", "dispels": ["stun"]}),
        json!([{"id": "free", "name": "Free", "target": "self", "gcd": 0, "whileControlled": true,
                "effects": [{"type": "dispel", "affects": "self", "dispels": ["stun"]}]}]),
    );
    f.put_on(p, "daze", p);
    f.pass(0.05);
    f.heard(p, &[]);
    f.use_(p, "clean");
    f.pass(0.05);
    assert!(!f.heard(p, &["refused"]).is_empty(), "the plain one's refused");
    assert!(f.holds(p, "daze", p));
    f.use_(p, "free");
    f.pass(0.05);
    assert!(!f.holds(p, "daze", p), "it broke free");
}

/// An area can pick the enemies attacking the ability's target, and a condition can ask whom an
/// enemy's attacking.
#[test]
fn whom_an_enemy_is_attacking() {
    let class = frost_with(
        json!([]),
        json!([
            {"id": "side", "name": "Side", "target": "any", "gcd": 0, "range": 100,
             "effects": [{"type": "damage", "affects": "enemies", "radius": 100, "attacking": "target", "amount": 10}]},
            {"id": "pull", "name": "Pull", "target": "enemy", "gcd": 0, "range": 100,
             "effects": [{"type": "damage", "affects": "target", "amount": 10,
                          "when": [{"attacking": "other", "on": "target"}]}]}
        ]),
    );
    let (mut f, p) = Fight::fighting_as(class.clone());
    let ally = f.enter(2, Some(class), 1);
    let at = f.cm.get(-1).unwrap().body.at;
    f.cm.add_dummy(-2, "main", [at[0] + 3.0, at[1], at[2]]);
    for (m, on) in [(-1, ally), (-2, p)] {
        let mind = &mut f.cm.get_mut(m).unwrap().mob.as_mut().unwrap().mind;
        mind.mode = "fight".into();
        mind.target = on;
    }
    f.tick();
    let (one, two) = (f.damage(-1), f.damage(-2));
    f.use_on(p, "side", ally);
    f.pass(0.5);
    assert!(f.damage(-1) > one, "the one on the ally");
    assert_eq!(f.damage(-2), two, "not the one on me");
    let (one, two) = (f.damage(-1), f.damage(-2));
    f.use_on(p, "pull", -2);
    f.pass(0.5);
    assert_eq!(f.damage(-2), two, "it's on me");
    f.use_on(p, "pull", -1);
    f.pass(0.5);
    assert!(f.damage(-1) > one, "it's on someone else");
}

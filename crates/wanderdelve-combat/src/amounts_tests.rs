//! effects_test.go's tests of immunity, targeting, haste, costs, amounts, absorbs and the fight so
//! far.

use serde_json::{Value, json};
use wanderdelve_protocol::messages::HitFromServer;

use crate::bags_tests::in_a_fight;
use crate::effects_tests::dispelling_with;
use crate::harness::{Fight, class_of, frost, frost_with};
use crate::time::secs;

/// A fight where the player can put each of these statuses on itself or the dummy, and has
/// something to do to a unit that holds one (effects_test.go's shielded).
fn shielded(statuses: Value) -> (Fight, i64) {
    let more = json!([
        {"id": "zapit", "name": "Zap", "school": "holy", "target": "enemy", "gcd": 0, "range": 100,
         "effects": [{"type": "damage", "affects": "target", "amount": 9}]},
        {"id": "coldit", "name": "Cold", "school": "frost", "target": "enemy", "gcd": 0, "range": 100,
         "effects": [{"type": "damage", "affects": "target", "amount": 9}]},
        {"id": "sick", "name": "Sick", "target": "enemy", "gcd": 0, "range": 100,
         "effects": [{"type": "status", "affects": "target", "status": "ill"}]}
    ]);
    let (mut f, p) = dispelling_with(statuses, json!({"type": "dispel", "affects": "self"}), more);
    f.add_statuses(
        p,
        json!([{"id": "ill", "name": "Ill", "kind": "debuff", "duration": 9}]),
    );
    (f, p)
}

fn immune(mut e: Value) -> Value {
    e["type"] = json!("immune");
    json!({"id": "ward", "name": "Ward", "kind": "buff", "effects": [e]})
}

#[test]
fn immune_to_damage_from_schools() {
    let (mut f, p) = shielded(json!([immune(json!({"schools": ["holy"]}))]));
    f.use_(p, "itward");
    f.pass(0.05);
    let was = f.damage(-1);
    f.heard(p, &[]);
    f.use_(p, "zapit");
    f.pass(0.05);
    assert_eq!(f.damage(-1), was, "holy got through");
    let got = f.heard(p, &["hit"]);
    assert!(
        got.len() == 1 && got[0]["avoided"] == "immune" && got[0]["missed"] == true,
        "hits = {got:?}"
    );
    f.use_(p, "coldit");
    f.pass(0.05);
    assert_ne!(f.damage(-1), was, "frost didn't");
}

#[test]
fn immune_to_harmful_statuses() {
    for e in [json!({"harmful": true}), json!({"all": true})] {
        let (mut f, p) = shielded(json!([immune(e.clone())]));
        f.use_(p, "itward");
        f.pass(0.05);
        f.heard(p, &[]);
        f.use_(p, "sick");
        f.pass(0.05);
        assert!(!f.holds(-1, "ill", p), "{e}: it landed");
        let got = f.heard(p, &["hit"]);
        assert!(
            got.len() == 1 && got[0]["avoided"] == "immune",
            "{e}: hits = {got:?}"
        );
    }
}

#[test]
fn immune_to_controls() {
    let (mut f, p) = shielded(json!([
        immune(json!({"controls": ["stun", "slow"]})),
        {"id": "daze", "name": "Daze", "kind": "buff", "effects": [{"type": "control", "control": "stun"}]},
        {"id": "drag", "name": "Drag", "kind": "buff", "effects": [{"type": "stat", "stat": "movementSpeed", "multiply": 0.5}]}
    ]));
    f.use_(p, "itward");
    f.pass(0.05);
    f.use_(p, "itdaze");
    f.use_(p, "itdrag");
    f.pass(0.05);
    assert!(!f.holds(-1, "daze", p) && !f.holds(-1, "drag", p), "they landed");
    // A stun you've already got doesn't count once you're immune.
    f.use_(p, "medaze");
    f.pass(0.05);
    assert_eq!(f.cm.controls_on(p).len(), 1);
    f.put_on(p, "ward", p);
    assert!(f.cm.controls_on(p).is_empty());
}

#[test]
fn spell_resist_stops_a_harmful_spell_whole_but_never_a_physical_ability() {
    let (mut f, p) = shielded(json!([
        {"id": "calm", "name": "Calm", "kind": "buff",
         "effects": [{"type": "stat", "stat": "spellResist", "add": 100}]}
    ]));
    f.use_(p, "itcalm");
    f.pass(0.05);
    let was = f.damage(-1);
    f.heard(p, &[]);
    f.use_(p, "zapit");
    f.pass(0.05);
    assert_eq!(f.damage(-1), was, "the holy spell got through");
    let got = f.heard(p, &["hit"]);
    assert!(
        got.len() == 1 && got[0]["avoided"] == "resist" && got[0]["missed"] == true,
        "hits = {got:?}"
    );
    f.use_(p, "sick");
    f.pass(0.05);
    assert!(f.holds(-1, "ill", p), "a physical ability isn't resisted");
}

#[test]
fn control_reduction_shortens_an_enemys_control_and_all_of_it_stops_it() {
    let lasting = |cut: f64| {
        let (mut f, p) = shielded(json!([
            {"id": "free", "name": "Free", "kind": "buff",
             "effects": [{"type": "stat", "stat": "controlReduction", "add": cut}]},
            {"id": "hold", "name": "Hold", "kind": "debuff", "duration": 8,
             "effects": [{"type": "control", "control": "root"}]},
            {"id": "slow", "name": "Slow", "kind": "debuff", "duration": 8,
             "effects": [{"type": "stat", "stat": "movementSpeed", "multiply": 0.5}]}
        ]));
        f.use_(p, "itfree");
        f.pass(0.05);
        f.heard(p, &[]);
        f.use_(p, "ithold");
        f.use_(p, "itslow");
        f.pass(0.05);
        let got = f.heard(p, &["hit"]);
        let of = |id: &str| got.iter().find(|h| h["status"] == id).map(|h| h["lasts"].clone());
        (of("hold"), of("slow"), f.holds(-1, "hold", p))
    };
    assert_eq!(
        lasting(25.0),
        (Some(json!(6.0)), Some(json!(8.0)), true),
        "a quarter off the root, and the slow's no control"
    );
    let (_, _, held) = lasting(100.0);
    assert!(!held, "all of it, and the root's never on");
}

#[test]
fn immune_to_interrupt_and_knockback() {
    let class = frost_with(
        json!([immune(json!({"controls": ["interrupt", "knockback"]}))]),
        json!([
            {"id": "guard", "name": "Guard", "target": "self", "gcd": 0, "effects": [{"type": "status", "affects": "self", "status": "ward"}]},
            {"id": "longcast", "name": "Long", "school": "frost", "target": "self", "gcd": 0, "castTime": 5},
            {"id": "hush", "name": "Hush", "target": "ally", "gcd": 0, "range": 100,
             "effects": [{"type": "interrupt", "affects": "target", "lockout": 4}]},
            {"id": "shove", "name": "Shove", "target": "ally", "gcd": 0, "range": 100,
             "effects": [{"type": "move", "affects": "target", "kind": "knockback"}]}
        ]),
    );
    let (mut f, p) = Fight::fighting_as(class.clone());
    let other = f.enter(2, Some(class), 1);
    f.tick();
    f.use_(other, "guard");
    f.pass(0.05);
    f.use_(other, "longcast");
    f.pass(0.05);
    f.use_on(p, "hush", other);
    f.pass(0.05);
    assert!(f.casting(other), "the cast stopped");
    let was = f.cm.get(other).unwrap().body.at;
    f.use_on(p, "shove", other);
    f.pass(0.05);
    assert_eq!(f.cm.get(other).unwrap().body.at, was, "it moved");
}

fn gone(mut e: Value) -> Value {
    e["type"] = json!("untargetable");
    json!([{"id": "gone", "name": "Gone", "kind": "buff", "effects": [e]}])
}

#[test]
fn untargetable() {
    let (mut f, p) = shielded(gone(json!({})));
    f.use_(p, "itgone");
    f.pass(0.1);
    let got = f.heard(p, &["targetable"]);
    assert!(
        got.len() == 1 && got[0]["targetable"] == false && got[0]["id"] == -1,
        "targetable = {got:?}"
    );
    f.use_(p, "zapit");
    f.pass(0.05);
    f.refusal(p, "you can't target that");

    let (mut f, p) = shielded(gone(json!({"afterSeconds": 2})));
    f.use_(p, "itgone");
    f.pass(0.1);
    f.use_(p, "zapit");
    f.pass(0.05);
    assert!(f.heard(p, &["refused"]).is_empty(), "too soon");
    f.pass(2.0);
    f.use_(p, "zapit");
    f.pass(0.05);
    f.refusal(p, "you can't target that");

    let (mut f, p) = shielded(gone(json!({"onlyBelow": 50})));
    f.use_(p, "itgone");
    f.pass(0.1);
    f.use_(p, "zapit");
    f.pass(0.05);
    assert!(f.heard(p, &["refused"]).is_empty(), "at full health");
    f.cm.get_mut(-1).unwrap().health = 10.0;
    f.pass(0.1);
    f.use_(p, "zapit");
    f.pass(0.05);
    f.refusal(p, "you can't target that");
}

fn kind(f: &mut Fight, k: &str) {
    f.cm.get_mut(-1).unwrap().body.creature_type = k.to_string();
}

/// An ability with creatureTypes goes only on a creature of one of them, and a modify can change
/// which; an effect with them lands only on those.
#[test]
fn creature_types_limit_who_an_ability_takes() {
    let (mut f, p) = shielded(json!([{"id": "wide", "name": "Wide", "kind": "buff", "effects": [
        {"type": "modify", "abilities": ["tame"], "overrides": {"creatureTypes": ["beast", "undead"]}}]}]));
    f.add_abilities(
        p,
        json!([
            {"id": "tame", "name": "Tame", "target": "enemy", "gcd": 0, "range": 100, "creatureTypes": ["beast"],
             "effects": [{"type": "status", "affects": "target", "status": "ill"}]},
            {"id": "smite", "name": "Smite", "target": "enemy", "gcd": 0, "range": 100,
             "effects": [{"type": "damage", "affects": "target", "amount": 9, "creatureTypes": ["undead"]}]}
        ]),
    );
    f.heard(p, &[]);
    f.use_(p, "tame");
    f.pass(0.05);
    f.refusal(p, "you can't use that on that");
    kind(&mut f, "undead");
    f.use_(p, "tame");
    f.pass(0.05);
    f.refusal(p, "you can't use that on an undead");
    let was = f.damage(-1);
    f.use_(p, "smite");
    f.pass(0.05);
    assert_ne!(f.damage(-1), was, "smite missed the undead");
    kind(&mut f, "beast");
    let was = f.damage(-1);
    f.use_(p, "smite");
    f.pass(0.05);
    assert_eq!(f.damage(-1), was, "smite hurt a beast");
    f.heard(p, &[]);
    f.use_(p, "tame");
    f.pass(0.05);
    assert!(f.heard(p, &["refused"]).is_empty(), "a beast");
    kind(&mut f, "undead");
    f.use_(p, "mewide");
    f.pass(0.05);
    f.heard(p, &[]);
    f.use_(p, "tame");
    f.pass(0.05);
    assert!(f.heard(p, &["refused"]).is_empty(), "widened to undead");
}

#[test]
fn haste_shortens_the_gcd_and_cooldowns_as_the_ability_says() {
    let (mut f, p) = dispelling_with(
        json!([{"id": "fast", "name": "Fast", "kind": "buff", "effects": [{"type": "stat", "stat": "haste", "add": 100}]}]),
        json!({"type": "dispel", "affects": "self"}),
        json!([
            {"id": "plain", "name": "Plain", "target": "self", "gcd": 2, "cooldown": 10},
            {"id": "fixed", "name": "Fixed", "target": "self", "gcd": 2, "gcdHasted": false},
            {"id": "cools", "name": "Cools", "target": "self", "gcd": 0, "cooldown": 10, "cooldownHasted": true}
        ]),
    );
    f.use_(p, "mefast");
    f.pass(0.05);
    f.heard(p, &[]);
    f.use_(p, "plain");
    f.pass(0.05);
    let got = f.heard(p, &["used", "cooldown"]);
    assert!(
        got[0]["gcd"] == 1.0 && got[1]["seconds"] == 10.0,
        "plain: {got:?}"
    );
    f.pass(1.0);
    f.use_(p, "fixed");
    f.pass(0.05);
    let got = f.heard(p, &["used"]);
    assert!(got[0]["gcd"] == 2.0, "fixed: {got:?}");
    f.use_(p, "cools");
    f.pass(0.05);
    let got = f.heard(p, &["cooldown"]);
    assert!(got[0]["seconds"] == 5.0, "cools: {got:?}");
}

#[test]
fn haste_shortens_a_channel_unless_it_says_no() {
    let (mut f, p) = dispelling_with(
        json!([{"id": "fast", "name": "Fast", "kind": "buff", "effects": [{"type": "stat", "stat": "haste", "add": 100}]}]),
        json!({"type": "dispel", "affects": "self"}),
        json!([
            {"id": "flows", "name": "Flows", "target": "self", "gcd": 0, "channel": {"duration": 6, "ticks": 3}},
            {"id": "holds", "name": "Holds", "target": "self", "gcd": 0, "channel": {"duration": 6, "ticks": 3, "hasted": false}}
        ]),
    );
    f.use_(p, "mefast");
    f.pass(0.05);
    f.use_(p, "flows");
    f.pass(3.5);
    assert!(!f.casting(p), "haste halves a channel");
    f.use_(p, "holds");
    f.pass(3.5);
    assert!(f.casting(p), "one that ignores haste goes on");
    f.pass(3.0);
    assert!(!f.casting(p), "and ends at its 6 s");
}

/// gcdHaste counts toward the global cooldown only: a status making it the holder's haste again
/// counts haste double there.
#[test]
fn gcd_haste_counts_haste_again_for_the_gcd() {
    let (mut f, p) = dispelling_with(
        json!([{"id": "fast", "name": "Fast", "kind": "buff", "effects": [
            {"type": "stat", "stat": "haste", "add": 25},
            {"type": "stat", "stat": "gcdHaste", "fromStat": "haste", "share": 1}]}]),
        json!({"type": "dispel", "affects": "self"}),
        json!([{"id": "plain", "name": "Plain", "target": "self", "castTime": 1}]),
    );
    f.use_(p, "mefast");
    f.pass(0.05);
    f.heard(p, &[]);
    f.use_(p, "plain");
    f.pass(0.05);
    let got = f.heard(p, &["used"]);
    assert!(
        got.len() == 1 && got[0]["gcd"] == 1.0 && got[0]["castTime"] == 0.8,
        "used {got:?}: want a 1.5 s global cooldown at 50% and a 1 s cast at 25%"
    );
}

/// A fight with a resource, 10 of it to hand (effects_test.go's spender).
pub(crate) fn spender(abilities: Value) -> (Fight, i64) {
    let mut v = frost();
    v["resources"]
        .as_array_mut()
        .unwrap()
        .push(json!({"key": "combo", "kind": "points", "max": 10}));
    for mut a in abilities.as_array().cloned().unwrap() {
        a["gcd"] = json!(0);
        a["range"] = json!(100);
        if a.get("target").is_none() {
            a["target"] = json!("enemy");
        }
        v["abilities"].as_array_mut().unwrap().push(a);
    }
    let (mut f, p) = Fight::fighting_as(class_of(v));
    f.set_resource(p, "combo", 10.0);
    (f, p)
}

fn dealing(per_spent: f64) -> Value {
    json!({"type": "damage", "affects": "target", "amount": {"perSpent": per_spent}})
}

#[test]
fn an_all_cost_spends_all_of_it() {
    let (mut f, p) = spender(json!([{"id": "finish", "name": "Finish",
        "cost": [{"resource": "combo", "amount": 1, "all": true}], "effects": [dealing(10.0)]}]));
    let was = f.damage(-1);
    f.set_resource(p, "combo", 4.0);
    f.use_(p, "finish");
    f.pass(0.5);
    assert_eq!(f.damage(-1) - was, 40.0, "for 4 points");
    assert_eq!(f.resource(p, "combo"), 0.0);
    f.heard(p, &[]);
    f.use_(p, "finish");
    f.pass(secs(crate::QUEUE_LASTS) + 0.05); // it waits for combo points first
    f.refusal(p, "not enough combo");
}

#[test]
fn an_up_to_cost_spends_what_it_can() {
    let (mut f, p) = spender(json!([{"id": "bite", "name": "Bite",
        "cost": [{"resource": "combo", "amount": 2, "upTo": 6}],
        "effects": [{"type": "damage", "affects": "target", "amount": 10, "byExtraSpent": 3}]}]));
    let was = f.damage(-1);
    f.set_resource(p, "combo", 4.0); // 2 past its 2, of the 4 it could
    f.use_(p, "bite");
    f.pass(0.5);
    assert_eq!(f.damage(-1) - was, 20.0);
    assert_eq!(f.resource(p, "combo"), 0.0);
}

#[test]
fn a_cost_only_counts_while_its_conditions_hold() {
    let (mut f, p) = spender(json!([{"id": "maybe", "name": "Maybe",
        "cost": [{"resource": "combo", "amount": 3, "when": [{"not": {"status": "free", "on": "self"}}]}]}]));
    f.use_(p, "maybe");
    f.pass(0.05);
    assert_eq!(f.resource(p, "combo"), 7.0);
    f.add_statuses(p, json!([{"id": "free", "name": "Free"}]));
    f.put_on(p, "free", p);
    f.use_(p, "maybe");
    f.pass(0.05);
    assert_eq!(f.resource(p, "combo"), 7.0, "with it free");
}

#[test]
fn channel_costs_end_it_when_you_cant_pay() {
    for (name, mut a) in [
        (
            "per tick",
            json!({"channel": {"duration": 5, "ticks": 5, "costPerTick": {"resource": "combo", "amount": 2}}}),
        ),
        (
            "per second",
            json!({"channel": {"duration": 5, "ticks": 5}, "cost": [{"resource": "combo", "perSecond": 2}]}),
        ),
    ] {
        a["id"] = json!("sipper");
        a["name"] = json!("Drain");
        a["target"] = json!("self");
        a["effects"] = json!([{"type": "resource", "affects": "self", "resource": "tally", "amount": 1}]);
        let (mut f, p) = spender(json!([a]));
        f.add_resource(p, json!({"key": "tally", "kind": "points", "max": 100}));
        f.set_resource(p, "combo", 5.0);
        f.use_(p, "sipper");
        f.pass(2.5);
        assert_eq!(f.resource(p, "tally"), 2.0, "{name}: ticks in 2.5 s");
        assert!(f.casting(p), "{name}: stopped early");
        f.pass(1.0);
        assert!(!f.casting(p), "{name}: went on unpaid");
        assert_eq!(f.resource(p, "combo"), 1.0, "{name}: left");
    }
}

#[test]
fn durations_and_stats_grow_with_what_was_spent() {
    let (mut f, p) = spender(json!([{"id": "rouse", "name": "Rouse", "target": "self",
        "cost": [{"resource": "combo", "amount": 1, "all": true}],
        "effects": [{"type": "status", "affects": "self", "status": "fury", "durationPerSpent": 2}]}]));
    f.add_statuses(
        p,
        json!([{"id": "fury", "name": "Fury", "duration": 4, "effects": [{"type": "stat", "stat": "strength", "addPerSpent": 3}]}]),
    );
    let now = f.now();
    let before = f.cm.stats_of(p, None, now).strength;
    f.set_resource(p, "combo", 5.0);
    f.use_(p, "rouse");
    f.pass(0.05);
    let held = f.held(p, "fury", p).expect("no status");
    assert_eq!(secs(held.until.sub(held.since)), 14.0);
    let now = f.now();
    assert_eq!(f.cm.stats_of(p, None, now).strength - before, 15.0);
}

#[test]
fn spent_as_counts_what_a_modify_says() {
    let (mut f, p) = spender(json!([{"id": "finish", "name": "Finish",
        "cost": [{"resource": "combo", "amount": 1, "all": true}], "effects": [dealing(10.0)]}]));
    f.add_statuses(
        p,
        json!([{"id": "ramp", "name": "Ramp", "effects": [{"type": "modify", "abilities": ["finish"], "spentAs": 7}]}]),
    );
    f.put_on(p, "ramp", p);
    let was = f.damage(-1);
    f.set_resource(p, "combo", 2.0);
    f.use_(p, "finish");
    f.pass(0.5);
    assert_eq!(f.damage(-1) - was, 70.0);
}

#[test]
fn effect_chance() {
    let (mut f, p) = spender(json!([
        {"id": "lucky", "name": "Lucky", "effects": [{"type": "damage", "affects": "target", "amount": 9, "chance": 0.25}]},
        {"id": "earned", "name": "Earned", "cost": [{"resource": "combo", "amount": 4}],
         "effects": [{"type": "damage", "affects": "target", "amount": 9, "chance": 0.25, "chancePerSpent": 0.1}]}
    ]));
    let was = f.damage(-1);
    f.use_(p, "lucky"); // the rolls are 0.5
    f.pass(0.5);
    assert_eq!(f.damage(-1), was, "it landed at a 25% chance");
    f.use_(p, "earned");
    f.pass(0.5);
    assert_eq!(f.damage(-1), was + 9.0, "it missed at 65%");
}

/// A fight with one ability, dealing whatever this effect does to the dummy (effects_test.go's
/// hitting).
fn hitting(mut e: Value) -> (Fight, i64) {
    e["type"] = json!("damage");
    e["affects"] = json!("target");
    let (mut f, p) = Fight::fighting();
    f.add_abilities(
        p,
        json!([{"id": "bonk", "name": "Bonk", "target": "enemy", "gcd": 0, "range": 100, "effects": [e]}]),
    );
    (f, p)
}

fn dealt(f: &mut Fight, p: i64) -> f64 {
    let was = f.damage(-1);
    f.use_(p, "bonk");
    f.pass(0.5);
    f.damage(-1) - was
}

fn base(mut e: Value) -> f64 {
    e["amount"] = json!(100);
    let (mut f, p) = hitting(e);
    dealt(&mut f, p)
}

#[test]
fn crit_rules() {
    let plain = base(json!({}));
    let got = base(json!({"alwaysCrit": true, "critMultiplier": 3}));
    assert_eq!(got, plain * 3.0, "always crits at 3x");
    let got = base(json!({"alwaysCritWhen": [{"health": "target", "below": 150}], "critMultiplier": 2}));
    assert_eq!(got, plain * 2.0, "crit when");
    assert_eq!(
        base(json!({"critMultiplier": 3})),
        plain,
        "a multiplier alone doesn't crit"
    );
}

#[test]
fn amount_limits() {
    let (mut f, p) = hitting(json!({"amount": {"base": 1, "minimum": 50}}));
    let got = dealt(&mut f, p);
    assert!(got >= 45.0, "minimum: {got}");
    let (mut f, p) = hitting(json!({"amount": {"base": 100, "maximum": 5}}));
    let got = dealt(&mut f, p);
    assert!(got <= 6.0, "maximum: {got}");
}

#[test]
fn by_missing_health() {
    let (mut f, p) = hitting(json!({"amount": {"base": 100, "byMissingHealth": {"upTo": 3}}}));
    let full = dealt(&mut f, p);
    let d = f.cm.get_mut(-1).unwrap();
    d.health = d.max_health / 2.0;
    let got = dealt(&mut f, p);
    assert!(got >= full * 1.9, "at half health {got}, at full {full}");
}

#[test]
fn share_of_what_the_fight_kept() {
    let (mut f, p) =
        hitting(json!({"amount": {"shareOf": {"of": "recentDamage", "share": 0.5, "seconds": 5}}}));
    let u = f.cm.get_mut(p).unwrap();
    u.health = u.max_health;
    let now = f.now();
    f.cm.harm(Some(p), p, 40.0, &mut HitFromServer::default(), None, now);
    let got = dealt(&mut f, p);
    assert!((15.0..=25.0).contains(&got), "dealt {got} for half of 40");
    f.pass(6.0);
    assert_eq!(dealt(&mut f, p), 0.0, "after it faded");
}

/// recentHealthLost is the damage taken less the healing had, in the time, and maxOfHealth caps a
/// share at part of the health of whoever it lands on.
#[test]
fn share_of_health_lost() {
    let (mut f, p) =
        hitting(json!({"amount": {"shareOf": {"of": "recentHealthLost", "share": 1, "seconds": 5}}}));
    let u = f.cm.get_mut(p).unwrap();
    u.health = u.max_health;
    let now = f.now();
    f.cm.harm(Some(p), p, 40.0, &mut HitFromServer::default(), None, now);
    f.cm.healed_by(p, p, 25.0, 10.0, &Default::default(), now); // 15 of it healed, 10 past full
    let got = dealt(&mut f, p);
    assert!(
        (20.0..=30.0).contains(&got),
        "dealt {got} for 40 lost less 15 healed"
    );
    let now = f.now();
    f.cm.healed_by(p, p, 100.0, 0.0, &Default::default(), now);
    assert_eq!(dealt(&mut f, p), 0.0, "once healing passed what was lost");

    let (mut f, p) = hitting(
        json!({"amount": {"shareOf": {"of": "recentDamage", "share": 1, "seconds": 5, "maxOfHealth": 0.01}}}),
    );
    let now = f.now();
    f.cm.harm(Some(p), p, 1e6, &mut HitFromServer::default(), None, now);
    let most = 0.01 * f.cm.get(-1).unwrap().max_health;
    let got = dealt(&mut f, p);
    assert!(got <= most * 1.2, "dealt {got}, capped at about {most}");
}

#[test]
fn share_of_the_effect_before() {
    let (mut f, p) = Fight::fighting();
    f.add_abilities(
        p,
        json!([{"id": "twice", "name": "Twice", "target": "enemy", "gcd": 0, "range": 100, "effects": [
            {"type": "damage", "affects": "target", "amount": 100},
            {"type": "heal", "affects": "self", "amount": {"shareOf": {"of": "effect", "share": 0.5}}}]}]),
    );
    f.roomy(p);
    f.cm.get_mut(p).unwrap().health = 1.0;
    f.use_(p, "twice");
    f.pass(0.5);
    assert!(f.health(p) >= 40.0, "health {}", f.health(p));
}

/// A fight with a status and an ability `put` to put it on the dummy, and these abilities on the
/// dummy too (consume_test.go's consuming).
pub(crate) fn consuming(status: Value, abilities: Value) -> (Fight, i64) {
    let mut list = vec![
        json!({"id": "put", "name": "Put", "target": "enemy", "gcd": 0, "range": 100,
        "effects": [{"type": "status", "affects": "target", "status": status["id"]}]}),
    ];
    for mut a in abilities.as_array().cloned().unwrap_or_default() {
        a["target"] = json!("enemy");
        a["gcd"] = json!(0);
        a["range"] = json!(100);
        list.push(a);
    }
    Fight::fighting_as(frost_with(json!([status]), Value::Array(list)))
}

/// An ability with these effects (consume_test.go's withEffects).
pub(crate) fn with_effects(id: &str, effects: Value) -> Value {
    json!({"id": id, "name": id, "effects": effects})
}

#[test]
fn per_count() {
    let (mut f, p) = consuming(
        json!({"id": "mark", "name": "Mark", "duration": 20}),
        json!([with_effects(
            "count",
            json!([{"type": "damage", "affects": "target", "amount": 10,
            "perCount": {"statusStacks": "mark", "max": 2}}])
        )]),
    );
    f.use_(p, "put");
    f.pass(0.1);
    f.held(-1, "mark", p).unwrap().stacks = 5;
    let was = f.damage(-1);
    f.use_(p, "count");
    f.pass(0.1);
    let got = f.damage(-1) - was;
    assert!((19.0..=21.0).contains(&got), "dealt {got}, want 2 counts of 10");
}

#[test]
fn absorb_soaks_then_ends() {
    let (mut f, p) = consuming(
        json!({"id": "ward", "name": "Ward", "kind": "buff", "effects": [{"type": "absorb", "amount": 30}]}),
        json!([with_effects(
            "slap",
            json!([{"type": "damage", "affects": "target", "amount": 20}])
        )]),
    );
    f.use_(p, "put");
    f.pass(0.1);
    let got = f.heard(p, &["absorb"]);
    assert!(got.len() == 1 && got[0]["absorb"] == 30.0, "absorb = {got:?}");
    let was = f.damage(-1);
    f.use_(p, "slap");
    f.pass(0.5);
    let hits = f.heard(p, &["hit"]);
    let last = hits.last().unwrap();
    assert!(
        f.damage(-1) == was && last.get("absorbed").is_some(),
        "first hit: {last:?}"
    );
    f.use_(p, "slap");
    f.pass(0.5);
    assert!(!f.holds(-1, "ward", p), "it stayed once spent");
    let got = f.damage(-1) - was;
    assert!(got >= 8.0, "second hit let {got} through");
}

#[test]
fn store_keeps_a_share_for_later() {
    let (mut f, p) = consuming(
        json!({"id": "keep", "name": "Keep", "kind": "buff", "duration": 2, "effects": [
            {"type": "store", "on": "dealDamage", "share": 0.5},
            {"type": "trigger", "on": "statusEnds", "effect": {"type": "heal", "affects": "caster",
                "amount": {"shareOf": {"of": "stored", "share": 1}}}}]}),
        json!([with_effects(
            "slap",
            json!([{"type": "damage", "affects": "target", "amount": 40}])
        )]),
    );
    f.use_(p, "put");
    f.pass(0.1);
    f.use_(p, "slap");
    f.pass(0.5);
    let stored = f.held(-1, "keep", p).map(|h| h.stored);
    assert!(stored.is_some_and(|s| s >= 15.0), "holding {stored:?}");
    f.cm.get_mut(p).unwrap().health = 1.0;
    f.pass(2.0);
    assert!(f.health(p) >= 15.0, "health {} after it ended", f.health(p));
}

#[test]
fn who_an_effect_reaches() {
    let (mut f, p) = Fight::fighting();
    let at = f.cm.get(p).unwrap().body.at;
    f.cm.add_dummy(-2, "main", [at[0] + 5.0, at[1], at[2]]);
    f.cm.get_mut(-1).unwrap().body.at = at;
    f.cm.get_mut(-1).unwrap().health = 900.0;
    f.cm.get_mut(-2).unwrap().health = 500.0;
    f.add_statuses(p, json!([{"id": "tag", "name": "Tag", "duration": 10}]));
    let mut abilities = Vec::new();
    for (id, mut e) in [
        ("near1", json!({"radius": 50, "max": 1})),
        ("low1", json!({"radius": 50, "max": 1, "prefers": "lowestHealth"})),
        ("far1", json!({"radius": 50, "max": 1, "prefers": "farthest"})),
        ("butone", json!({"radius": 50, "exceptTarget": true})),
        ("both", json!({"radius": 50, "split": true})),
        ("less", json!({"radius": 50, "others": 0.5})),
    ] {
        e["type"] = json!("damage");
        e["affects"] = json!("enemies");
        e["amount"] = json!(10);
        abilities
            .push(json!({"id": id, "name": id, "target": "enemy", "gcd": 0, "range": 100, "effects": [e]}));
    }
    f.add_abilities(p, Value::Array(abilities));
    for (id, want_first, want_second) in [
        ("near1", 10.0, 0.0),
        ("low1", 0.0, 10.0),
        ("far1", 0.0, 10.0),
        ("butone", 0.0, 10.0),
        ("both", 5.0, 5.0),
        ("less", 10.0, 5.0),
    ] {
        let (a, b) = (f.damage(-1), f.damage(-2));
        f.use_(p, id);
        f.pass(0.5);
        let (x, y) = (f.damage(-1) - a, f.damage(-2) - b);
        assert!(
            (x - want_first).abs() <= 1.5 && (y - want_second).abs() <= 1.5,
            "{id}: dealt {x} and {y}, want {want_first} and {want_second}"
        );
    }
}

#[test]
fn extra_targets_spill() {
    let (mut f, p) = Fight::fighting();
    let at = f.cm.get(-1).unwrap().body.at;
    f.cm.add_dummy(-2, "main", at);
    f.add_abilities(
        p,
        json!([{"id": "cleave", "name": "Cleave", "target": "enemy", "gcd": 0, "range": 1000,
            "effects": [{"type": "damage", "affects": "target", "amount": 100}],
            "extraTargets": {"max": 1, "radius": 10, "share": 0.5}}]),
    );
    let (a, b) = (f.damage(-1), f.damage(-2));
    f.use_(p, "cleave");
    f.pass(0.5);
    let (x, y) = (f.damage(-1) - a, f.damage(-2) - b);
    assert!(x != 0.0 && (y - x / 2.0).abs() <= 1.0, "dealt {x}, spilled {y}");
}

#[test]
fn while_casting_doesnt_stop_the_cast() {
    let (mut f, p) = spender(json!([
        {"id": "longone", "name": "Long", "target": "self", "castTime": 3},
        {"id": "aside", "name": "Aside", "target": "self", "whileCasting": true},
        {"id": "notaside", "name": "Not", "target": "self"}
    ]));
    f.use_(p, "longone");
    f.pass(0.05);
    f.heard(p, &[]);
    f.use_(p, "notaside");
    f.pass(0.05);
    f.refusal(p, "you're busy");
    f.use_(p, "aside");
    f.pass(0.05);
    assert!(f.heard(p, &["refused"]).is_empty());
    assert!(f.casting(p), "the cast stopped");
}

#[test]
fn becomes_swaps_while_it_holds() {
    let (mut f, p) = spender(json!([
        {"id": "weakone", "name": "Weak", "effects": [{"type": "damage", "affects": "target", "amount": 1}]},
        {"id": "bigone", "name": "Big", "level": 99, "effects": [{"type": "damage", "affects": "target", "amount": 500}]}
    ]));
    f.add_statuses(
        p,
        json!([{"id": "form", "name": "Form", "effects": [{"type": "modify", "abilities": ["weakone"], "becomes": "bigone"}]}]),
    );
    let was = f.damage(-1);
    f.use_(p, "weakone");
    f.pass(0.5);
    let got = f.damage(-1) - was;
    assert!(got <= 5.0, "before: dealt {got}");
    f.put_on(p, "form", p);
    let was = f.damage(-1);
    f.use_(p, "weakone");
    f.pass(0.5);
    let got = f.damage(-1) - was;
    assert!(got >= 400.0, "after: dealt {got}");
}

#[test]
fn cast_ability_at_once() {
    let (mut f, p) = spender(json!([
        {"id": "innerone", "name": "Inner", "cost": [{"resource": "combo", "amount": 3}],
         "effects": [{"type": "damage", "affects": "target", "amount": 100}]},
        {"id": "paid", "name": "Paid", "effects": [{"type": "castAbility", "affects": "target", "ability": "innerone"}]},
        {"id": "gratis", "name": "Gratis", "effects": [{"type": "castAbility", "affects": "target", "ability": "innerone", "free": true, "strength": 0.5}]},
        {"id": "selfish", "name": "Selfish", "effects": [{"type": "castAbility", "affects": "target", "ability": "selfish"}]}
    ]));
    let was = f.damage(-1);
    f.heard(p, &[]);
    f.use_(p, "paid");
    f.pass(0.5);
    assert_eq!(f.resource(p, "combo"), 7.0);
    let full = f.damage(-1) - was;
    assert!(full >= 90.0, "dealt {full}");
    let got = f.heard(p, &["used"]);
    assert!(
        got.len() == 2 && got[1]["ability"] == "innerone",
        "used = {got:?}"
    );
    let was = f.damage(-1);
    f.use_(p, "gratis");
    f.pass(0.5);
    assert_eq!(f.resource(p, "combo"), 7.0, "free cost");
    let got = f.damage(-1) - was;
    assert!(
        (got - full / 2.0).abs() <= 2.0,
        "at half strength dealt {got}, {full} at full"
    );
    f.use_(p, "selfish"); // it stops on its own
    f.pass(0.1);
}

fn one_when(id: &str, when: Value) -> Value {
    with_effects(
        id,
        json!([{"type": "damage", "affects": "target", "amount": 1, "when": when}]),
    )
}

fn lands(f: &mut Fight, p: i64, id: &str) -> bool {
    let was = f.damage(-1);
    f.use_(p, id);
    f.pass(0.5);
    f.damage(-1) > was
}

#[test]
fn conditions_on_the_fight_so_far() {
    let (mut f, p) = consuming(
        json!({"id": "mark", "name": "Mark", "duration": 20, "group": "marks"}),
        json!([
            one_when("gated", json!([{"holders": "mark", "atLeast": 1}])),
            one_when("tooMany", json!([{"holders": "mark", "atLeast": 2}])),
            one_when("oneHit", json!([{"targetsHitAtLeast": 1}])),
            one_when("marked", json!([{"group": "marks", "on": "target"}])),
            one_when("weaker", json!([{"targetHealthBelowMine": true}])),
            one_when("spent", json!([{"spentAtLeast": 2}])),
            with_effects(
                "afterCrit",
                json!([
                {"type": "damage", "affects": "target", "amount": 1},
                {"type": "damage", "affects": "target", "amount": 50, "when": [{"outcome": "crit"}]}])
            )
        ]),
    );
    for (id, want) in [("gated", false), ("marked", false)] {
        assert_eq!(lands(&mut f, p, id), want, "{id}");
    }
    f.use_(p, "put");
    f.pass(0.1);
    for (id, want) in [
        ("gated", true),
        ("tooMany", false),
        ("oneHit", true),
        ("marked", true),
        ("weaker", false),
        ("spent", false),
    ] {
        assert_eq!(lands(&mut f, p, id), want, "{id}");
    }
    f.cm.get_mut(-1).unwrap().health = 10.0;
    assert!(lands(&mut f, p, "weaker"), "weaker at 10 health");
    let d = f.cm.get_mut(-1).unwrap();
    d.health = d.max_health;
    let was = f.damage(-1);
    f.use_(p, "afterCrit"); // the fight never crits: only the first lands
    f.pass(0.5);
    let got = f.damage(-1) - was;
    assert!(got <= 5.0, "after a hit that didn't crit, dealt {got}");
}

#[test]
fn transform_changes_the_look_while_it_lasts() {
    let mut v = frost();
    v["statuses"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id": "bearform", "name": "Bear", "kind": "buff",
        "duration": 2, "effects": [{"type": "transform", "into": "bear"}]}));
    v["abilities"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id": "mebearform", "name": "Me", "target": "self",
        "gcd": 0, "effects": [{"type": "status", "affects": "self", "status": "bearform"}]}));
    v["units"] = json!([{"id": "bear", "name": "Bear", "look": {"body": "bear"}}]);
    let (mut f, p) = Fight::fighting_as(class_of(v));
    let other = f.enter(2, None, 1);
    f.tick();
    f.heard(other, &[]);
    f.use_(p, "mebearform");
    f.pass(0.1);
    let got = f.heard(other, &["look"]);
    assert!(
        got.len() == 1 && got[0]["id"] == p && got[0]["look"]["body"] == "bear",
        "look = {got:?}"
    );
    f.pass(2.1);
    let got = f.heard(other, &["look"]);
    assert!(
        got.len() == 1 && got[0]["look"].is_null(),
        "after it ended: {got:?}"
    );
}

#[test]
fn a_player_counts_as_a_humanoid() {
    use crate::casting::{of_types, wrong_type};
    let mut player = crate::Unit::new(1, wanderdelve_rules::combat::plain(100.0), 100.0);
    player.player = true;
    let mut mob = crate::Unit::new(-1, wanderdelve_rules::combat::plain(100.0), 100.0);
    mob.body.creature_type = "elemental".into();
    assert!(
        of_types(&player, &["humanoid".into()])
            && !of_types(&player, &["beast".into()])
            && of_types(&mob, &[])
    );
    assert_eq!(
        [wrong_type(&player), wrong_type(&mob)],
        [
            "you can't use that on a humanoid",
            "you can't use that on an elemental"
        ]
    );
}

/// A periodic's amount is worked out as each tick lands: more on a hurt holder by
/// byMissingHealth, and a share of what's stored that it can spend down.
#[test]
fn a_periodic_works_out_its_amount_on_each_tick() {
    let (mut f, p) = consuming(
        json!({"id": "bleed", "name": "Bleed", "kind": "debuff", "duration": 30, "effects": [
            {"type": "store", "on": "dealDamage", "share": 0.5, "hit": "direct"},
            {"type": "periodic", "every": 1, "does": "damage", "spendsStored": true,
             "amount": {"shareOf": {"of": "stored", "share": 0.5}}}]}),
        json!([with_effects(
            "slap",
            json!([{"type": "damage", "affects": "target", "amount": 40}])
        )]),
    );
    f.use_(p, "put");
    f.pass(0.1);
    f.use_(p, "slap");
    f.pass(0.3);
    let pool = |f: &mut Fight| f.held(-1, "bleed", p).map_or(0.0, |h| h.stored);
    let full = pool(&mut f);
    assert!(full > 0.0, "nothing stored");
    let was = f.damage(-1);
    f.pass(1.0);
    let ticked = f.damage(-1) - was;
    assert!(
        (pool(&mut f) - full / 2.0).abs() < 1e-6,
        "spent {} of {full}",
        full - pool(&mut f)
    );
    assert!(
        ticked > 0.0 && ticked <= full / 2.0 + 1e-6,
        "ticked {ticked} of {full}"
    );
    f.pass(1.0);
    assert!((pool(&mut f) - full / 4.0).abs() < 1e-6, "a share of what's left");

    // casterOnHolder keeps only what its caster does to its holder.
    let (mut f, p) = consuming(
        json!({"id": "bleed", "name": "Bleed", "kind": "debuff", "duration": 30, "effects": [
            {"type": "store", "on": "dealDamage", "share": 0.5, "hit": "direct", "from": "casterOnHolder"}]}),
        json!([
            with_effects(
                "slap",
                json!([{"type": "damage", "affects": "self", "amount": 40}])
            ),
            with_effects(
                "hit",
                json!([{"type": "damage", "affects": "target", "amount": 40}])
            )
        ]),
    );
    f.use_(p, "put");
    f.pass(0.1);
    f.use_(p, "slap");
    f.pass(0.3);
    assert_eq!(
        f.held(-1, "bleed", p).map(|h| h.stored),
        Some(0.0),
        "a hit elsewhere"
    );
    f.pass(1.5);
    f.use_(p, "hit");
    f.pass(0.3);
    assert!(
        f.held(-1, "bleed", p).is_some_and(|h| h.stored > 0.0),
        "a hit on its holder"
    );

    let (mut f, p) = Fight::fighting_as(frost_with(
        json!([{"id": "grow", "name": "Grow", "kind": "buff", "duration": 30, "effects": [
            {"type": "periodic", "every": 1, "does": "heal",
             "amount": {"maxHealth": 0.1, "byMissingHealth": {"upTo": 3}}}]}]),
        json!([{"id": "grow", "name": "Grow", "target": "self", "gcd": 0,
                "effects": [{"type": "status", "affects": "self", "status": "grow"}]}]),
    ));
    in_a_fight(&mut f, p);
    let most = f.cm.get(p).unwrap().max_health;
    f.cm.get_mut(p).unwrap().health = most / 2.0;
    f.heard(p, &[]);
    f.use_(p, "grow");
    f.pass(1.2);
    let healed = f.health(p) - most / 2.0;
    let want = most * 0.1 * 2.0;
    assert!(
        (healed - want).abs() < 1.0,
        "healed {healed} at half health, want {want}"
    );
}

/// A spend trigger with `every` fires once for each time the points spent get there, so a stack a
/// point spent.
#[test]
fn a_spend_trigger_fires_for_each_point_spent() {
    let (mut f, p) = spender(json!([
        {"id": "finish", "name": "Finish", "cost": [{"resource": "combo", "amount": 3}],
         "effects": [dealing(1.0)]},
        {"id": "watch", "name": "Watch", "target": "self",
         "effects": [{"type": "status", "affects": "self", "status": "count"}]}
    ]));
    f.add_statuses(
        p,
        json!([
            {"id": "count", "name": "Count", "effects": [{"type": "trigger", "on": "spend", "resource": "combo",
             "every": 1, "effect": {"type": "status", "affects": "self", "status": "mark"}}]},
            {"id": "mark", "name": "Mark", "duration": 30, "stacking": "stack", "maxStacks": 10}
        ]),
    );
    f.use_(p, "watch");
    f.pass(0.1);
    f.use_(p, "finish");
    f.pass(0.5);
    let stacks = f.held(p, "mark", p).map(|h| h.stacks);
    assert_eq!(stacks, Some(3), "a stack a point");
}

/// A modify whose conditions ask about the target is judged on each target as its ability lands
/// on it, so one cast does more to a burning enemy and not to another.
#[test]
fn a_modify_on_the_targets_statuses_is_judged_on_each_target() {
    let (mut f, p) = consuming(
        json!({"id": "burn", "name": "Burn", "kind": "debuff", "duration": 30}),
        json!([with_effects(
            "zap",
            json!([{"type": "damage", "affects": "target", "amount": 20}])
        )]),
    );
    f.add_statuses(
        p,
        json!([{"id": "arcana", "name": "Arcana", "effects": [
            {"type": "modify", "change": "damage", "multiply": 2,
             "when": [{"status": "burn", "on": "target"}]},
            {"type": "modify", "change": "damage", "multiply": 1.5,
             "when": [{"not": {"status": "burn", "on": "target"}}]}]}]),
    );
    f.set_dice(0.5);
    let zap = |f: &mut Fight| {
        let was = f.damage(-1);
        f.heard(p, &[]);
        f.use_(p, "zap");
        f.pass(0.5);
        let n = f.damage(-1) - was;
        (n, f.heard(p, &["refused"]))
    };
    let (plain, _) = zap(&mut f);
    assert!(plain > 0.0);
    f.put_on(p, "arcana", p);
    f.pass(1.6);
    assert_eq!(zap(&mut f), (plain * 1.5, vec![]), "not burning");
    f.use_(p, "put");
    f.pass(1.6);
    assert_eq!(zap(&mut f).0, plain * 2.0, "burning");
}

/// An ability can cost a share of your health, refused when it'd take you under its floor, and
/// `shareOf: healthSpent` reads what it took.
#[test]
fn an_ability_can_cost_health() {
    let (mut f, p) = spender(json!([{"id": "vein", "name": "Vein", "target": "self",
        "cost": [{"resource": "health", "percent": 20, "floor": 50}],
        "effects": [{"type": "resource", "affects": "self", "resource": "combo",
                     "amount": {"shareOf": {"of": "healthSpent", "share": 0.1}}}]}]));
    f.set_resource(p, "combo", 0.0);
    let most = f.cm.get(p).unwrap().max_health;
    f.cm.get_mut(p).unwrap().health = most;
    f.use_(p, "vein");
    f.pass(0.1);
    assert!((f.health(p) - most * 0.8).abs() < 1e-6, "health {}", f.health(p));
    assert!(
        (f.resource(p, "combo") - (most * 0.02).min(10.0)).abs() < 1e-6,
        "combo"
    );
    f.cm.get_mut(p).unwrap().health = most * 0.6;
    f.heard(p, &[]);
    f.use_(p, "vein");
    f.pass(secs(crate::QUEUE_LASTS) + 0.05);
    f.refusal(p, "not enough health");
    assert!(f.health(p) >= most * 0.6, "it took nothing");
}

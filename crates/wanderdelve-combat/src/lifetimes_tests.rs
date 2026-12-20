//! consume_test.go's and lifetimes_test.go's tests of how statuses come off, stack, last and
//! break.

use serde_json::{Value, json};
use wanderdelve_protocol::messages::Move;

use crate::amounts_tests::{consuming, with_effects};
use crate::harness::{Fight, frost_with};
use crate::time::secs;

fn left_on(f: &mut Fight, on: i64, id: &str, from: i64) -> f64 {
    let now = f.now();
    secs(f.held(on, id, from).expect("held").until.sub(now))
}

#[test]
fn consume_takes_a_status_off() {
    let (mut f, p) = consuming(
        json!({"id": "mark", "name": "Mark", "duration": 20}),
        json!([with_effects(
            "take",
            json!([{"type": "consume", "affects": "target", "statuses": ["mark"]}])
        )]),
    );
    f.use_(p, "put");
    f.pass(0.1);
    assert!(f.holds(-1, "mark", p), "the status never landed");
    f.use_(p, "take");
    f.pass(0.1);
    assert!(!f.holds(-1, "mark", p), "the status stayed on");
    let got = f.heard(p, &["statusGone"]);
    assert!(
        got.len() == 1 && got[0]["status"] == "mark",
        "statusGone = {got:?}"
    );
}

#[test]
fn consume_takes_stacks_and_seconds() {
    let (mut f, p) = consuming(
        json!({"id": "mark", "name": "Mark", "duration": 20}),
        json!([
            with_effects(
                "stack",
                json!([{"type": "consume", "affects": "target", "status": "mark", "stacks": 2}])
            ),
            with_effects(
                "time",
                json!([{"type": "consume", "affects": "target", "status": "mark", "seconds": 5}])
            )
        ]),
    );
    f.use_(p, "put");
    f.pass(0.1);
    f.held(-1, "mark", p).unwrap().stacks = 3;
    f.use_(p, "stack");
    f.pass(0.1);
    let stacks = f.held(-1, "mark", p).map(|h| h.stacks);
    assert_eq!(stacks, Some(1), "after taking 2 of 3 stacks");
    let before = f.held(-1, "mark", p).unwrap().until;
    f.use_(p, "time");
    f.pass(0.1);
    let after = f.held(-1, "mark", p).unwrap().until;
    assert_eq!(secs(before.sub(after)), 5.0);
    let got = f.heard(p, &["statusChanged"]);
    assert!(got.len() == 2 && got[0]["stacks"] == 1, "statusChanged = {got:?}");
}

#[test]
fn consume_deals_what_was_left() {
    let bleed = json!({"id": "bleed", "name": "Bleed", "duration": 12, "effects": [
        {"type": "periodic", "every": 2, "does": "damage", "amount": 10}]});
    for keeps in [false, true] {
        let (mut f, p) = consuming(
            bleed.clone(),
            json!([with_effects(
                "dry",
                json!([{"type": "consume", "affects": "target", "status": "bleed",
                "dealsLeft": 0.5, "keeps": keeps}])
            )]),
        );
        f.use_(p, "put");
        f.pass(0.1);
        let was = f.damage(-1);
        f.use_(p, "dry");
        f.pass(0.1);
        // It has all 6 of its ticks to come, 10 each, and half of that is 30.
        assert_eq!(f.damage(-1) - was, 30.0, "keeps {keeps}");
        assert_eq!(f.holds(-1, "bleed", p), keeps, "keeps {keeps}");
    }
}

/// A heal over time with stronger ticks on whoever's under half health deals what its ticks would
/// have, at the level its class's curve makes them: one band's, though healing it lifts its holder
/// into the other's.
#[test]
fn consume_deals_ticks_by_their_bands_and_level() {
    let tick = |amount: i64, when: Value| json!({"type": "periodic", "every": 2, "does": "heal", "amount": amount, "when": [when]});
    let growth = json!({"id": "growth", "name": "Growth", "duration": 6, "kind": "buff", "effects": [
        tick(4, json!({"health": "self", "below": 50})),
        tick(1, json!({"health": "self", "above": 50}))]});
    let on_self = |id: &str, effect: Value| json!({"id": id, "name": id, "target": "self", "gcd": 0, "effects": [effect]});
    for (share, curve, want) in [(0.49, 1.0, 12.0), (0.49, 2.0, 24.0), (0.6, 2.0, 6.0)] {
        let (mut f, p) = Fight::fighting_as(frost_with(
            json!([growth]),
            json!([
                on_self(
                    "grow",
                    json!({"type": "status", "affects": "self", "status": "growth"})
                ),
                on_self(
                    "reap",
                    json!({"type": "consume", "affects": "self", "status": "growth", "dealsLeft": 1})
                )
            ]),
        ));
        f.class_mut(p).level_curve = serde_json::from_value(json!([[1, curve]])).unwrap();
        f.roomy(p);
        let most = f.cm.get(p).unwrap().max_health;
        f.cm.set_health(p, (most * share).round());
        f.use_(p, "grow");
        f.pass(0.1);
        let was = f.health(p);
        f.use_(p, "reap");
        f.pass(0.1);
        assert_eq!(
            f.health(p) - was,
            want,
            "at {share} of health, levelled by {curve}"
        );
    }
}

#[test]
fn consume_does_something_per_stack() {
    let (mut f, p) = consuming(
        json!({"id": "mark", "name": "Mark", "duration": 20}),
        json!([with_effects(
            "burst",
            json!([{"type": "consume", "affects": "target", "status": "mark",
            "perStack": {"type": "damage", "affects": "target", "amount": 7}}])
        )]),
    );
    f.use_(p, "put");
    f.pass(0.1);
    f.held(-1, "mark", p).unwrap().stacks = 3;
    let was = f.damage(-1);
    f.use_(p, "burst");
    f.pass(0.1);
    assert_eq!(f.damage(-1) - was, 21.0);
}

#[test]
fn extend() {
    let ext = |id: &str, e: Value| {
        let mut e = e;
        e["type"] = json!("extend");
        e["affects"] = json!("target");
        e["status"] = json!("mark");
        with_effects(id, json!([e]))
    };
    let (mut f, p) = consuming(
        json!({"id": "mark", "name": "Mark", "duration": 20}),
        json!([
            ext("more", json!({"seconds": 4})),
            ext("capped", json!({"seconds": 100, "maxShare": 1.3})),
            ext("over", json!({"refresh": true})),
            ext("spent", json!({"perSpent": 2})),
            ext("onto", json!({"seconds": 4, "apply": true})),
            ext("miss", json!({"seconds": 4}))
        ]),
    );
    f.use_(p, "miss");
    f.pass(0.1);
    assert!(!f.holds(-1, "mark", p), "extend put on a status without apply");
    f.use_(p, "onto");
    f.pass(0.1);
    assert!(f.holds(-1, "mark", p), "apply didn't put it on");
    let was = left_on(&mut f, -1, "mark", p);
    f.use_(p, "more");
    f.pass(0.05);
    let got = left_on(&mut f, -1, "mark", p) - was;
    assert!((3.9..=4.0).contains(&got), "extended by {got}, want about 4");
    f.use_(p, "capped");
    f.pass(0.05);
    let got = left_on(&mut f, -1, "mark", p);
    assert!((25.8..=26.0).contains(&got), "capped at {got}, want about 26");
    f.use_(p, "over");
    f.pass(0.05);
    let got = left_on(&mut f, -1, "mark", p);
    assert!((19.8..=20.0).contains(&got), "refreshed to {got}, want about 20");
    f.add_resource(p, json!({"key": "rage", "max": 100}));
    f.set_resource(p, "rage", 10.0);
    for a in f.class_mut(p).abilities.iter_mut() {
        if a.id == "spent" {
            a.cost = vec![serde_json::from_value(json!({"resource": "rage", "amount": 3})).unwrap()];
        }
    }
    let was = left_on(&mut f, -1, "mark", p);
    f.use_(p, "spent");
    f.pass(0.05);
    let got = left_on(&mut f, -1, "mark", p) - was;
    assert!(
        (5.9..=6.0).contains(&got),
        "3 points at 2 s each extended by {got}, want about 6"
    );
    assert_eq!(f.heard(p, &["statusChanged"]).len(), 4);
}

/// An oath's button swears it, then ends it, and the count goes up and back down.
#[test]
fn oath_button_swears_and_ends() {
    let (mut f, p) = Fight::fighting();
    f.add_resource(p, json!({"key": "oath", "max": 3}));
    let have = json!({"status": "oath", "on": "self"});
    let not_have = json!({"not": have});
    f.add_statuses(p, json!([{"id": "oath", "name": "Oath"}]));
    f.add_abilities(
        p,
        json!([{"id": "swear", "name": "Swear", "target": "self", "gcd": 0, "effects": [
            {"type": "resource", "affects": "self", "resource": "oath", "amount": 1, "when": [not_have]},
            {"type": "status", "affects": "self", "status": "oath", "when": [not_have]},
            {"type": "resource", "affects": "self", "resource": "oath", "amount": -1, "when": [have]},
            {"type": "consume", "affects": "self", "statuses": ["oath"], "when": [have]}]}]),
    );
    f.use_(p, "swear");
    f.pass(0.1);
    assert!(
        f.holds(p, "oath", p) && f.resource(p, "oath") == 1.0,
        "after swearing"
    );
    f.use_(p, "swear");
    f.pass(0.1);
    assert!(
        !f.holds(p, "oath", p) && f.resource(p, "oath") == 0.0,
        "after ending"
    );
}

fn self_buff(id: &str, effects: Value) -> Value {
    json!({"id": id, "name": id, "target": "self", "gcd": 0, "effects": effects})
}

fn gaining(id: &str) -> Value {
    json!({"type": "status", "affects": "self", "status": id})
}

/// A fight where the player has these statuses and abilities (lifetimes_test.go's lifetimes).
fn lifetimes(statuses: Value, abilities: Value) -> (Fight, i64) {
    Fight::fighting_as(frost_with(statuses, abilities))
}

#[test]
fn stacking() {
    let (mut f, p) = lifetimes(
        json!([
            {"id": "pile", "name": "Pile", "duration": 10, "stacking": "stack", "maxStacks": 2},
            {"id": "keep", "name": "Keep", "duration": 10, "stacking": "refresh"},
            {"id": "over", "name": "Over", "duration": 10}
        ]),
        json!([
            self_buff("pile", json!([gaining("pile")])),
            self_buff("keep", json!([gaining("keep")])),
            self_buff("over", json!([gaining("over")]))
        ]),
    );
    for want in [1, 2, 2] {
        f.use_(p, "pile");
        f.pass(0.1);
        assert_eq!(f.held(p, "pile", p).unwrap().stacks, want);
    }
    let got = f.heard(p, &["hit"]);
    assert_eq!(got.last().unwrap()["stacks"], 2);
    for id in ["keep", "over"] {
        f.use_(p, id);
        f.pass(0.1);
        f.use_(p, id);
        f.pass(0.05);
    }
    let got = left_on(&mut f, p, "keep", p);
    assert!(
        (12.8..=13.0).contains(&got),
        "a refresh with nearly 10 s left came to {got}, want about 13"
    );
    let got = left_on(&mut f, p, "over", p);
    assert!(got <= 10.0, "starting over came to {got}");
}

#[test]
fn limit_takes_it_off_the_oldest() {
    let (mut f, p) = consuming(
        json!({"id": "mark", "name": "Mark", "duration": 60, "limit": 1}),
        json!([with_effects(
            "mine",
            json!([{"type": "status", "affects": "self", "status": "mark"}])
        )]),
    );
    f.use_(p, "put");
    f.pass(0.1);
    f.use_(p, "put");
    f.pass(0.1);
    assert!(
        f.holds(-1, "mark", p),
        "putting it on the same unit again took it off"
    );
    f.use_(p, "mine");
    f.pass(0.1);
    assert!(!f.holds(-1, "mark", p), "the first holder kept it");
    assert!(f.holds(p, "mark", p), "the second holder didn't get it");
    let got = f.heard(p, &["statusGone"]);
    assert!(got.len() == 1 && got[0]["id"] == -1, "statusGone = {got:?}");
}

#[test]
fn leash_ends_it_when_the_holder_is_too_far() {
    let (mut f, p) = consuming(json!({"id": "tie", "name": "Tie", "leash": 40}), json!([]));
    f.use_(p, "put");
    f.pass(0.1);
    f.cm.get_mut(p).unwrap().body.at[0] += 30.0;
    f.pass(0.1);
    assert!(f.holds(-1, "tie", p), "it ended inside the leash");
    f.cm.get_mut(p).unwrap().body.at[0] += 60.0;
    f.pass(0.1);
    assert!(!f.holds(-1, "tie", p), "it stayed past the leash");
}

#[test]
fn a_group_holds_one_status() {
    let (mut f, p) = lifetimes(
        json!([{"id": "bear", "name": "Bear", "group": "form"}, {"id": "cat", "name": "Cat", "group": "form"}]),
        json!([
            self_buff("bear", json!([gaining("bear")])),
            self_buff("cat", json!([gaining("cat")]))
        ]),
    );
    f.use_(p, "bear");
    f.pass(0.1);
    f.use_(p, "cat");
    f.pass(0.1);
    assert!(!f.holds(p, "bear", p) && f.holds(p, "cat", p));
}

fn moving(f: &mut Fight, p: i64, forward: i64) {
    let u = f.cm.get(p).unwrap();
    let (at, yaw) = (u.body.at, u.body.yaw);
    let mv = Move {
        forward,
        gait: "run".into(),
        ..Move::default()
    };
    f.cm.place(p, "main", at, yaw, mv);
    f.cm.interrupt_moving(p);
}

#[test]
fn breaks_on() {
    let (mut f, p) = lifetimes(
        json!([
            {"id": "food", "name": "Food", "breaksOn": ["move", "damage"]},
            {"id": "hide", "name": "Hide", "breaksOn": ["action"], "keptBy": {"abilities": ["sneak"], "tags": ["quiet"]}},
            {"id": "wait", "name": "Wait", "breaksOn": ["action"]}
        ]),
        json!([
            self_buff("food", json!([gaining("food")])),
            self_buff("hide", json!([gaining("hide")])),
            self_buff("wait", json!([gaining("wait")])),
            self_buff("sneak", json!([])),
            {"id": "hush", "name": "hush", "target": "self", "tags": ["quiet"], "gcd": 0},
            self_buff("loud", json!([])),
            self_buff("ouch", json!([{"type": "damage", "affects": "self", "amount": 1}]))
        ]),
    );
    f.use_(p, "food");
    f.pass(0.1);
    moving(&mut f, p, 0);
    assert!(f.holds(p, "food", p), "standing still broke it");
    f.use_(p, "ouch");
    f.pass(0.5);
    assert!(!f.holds(p, "food", p), "damage didn't break it");
    f.use_(p, "food");
    f.pass(0.1);
    moving(&mut f, p, 1);
    assert!(!f.holds(p, "food", p), "moving didn't break it");
    moving(&mut f, p, 0);

    f.use_(p, "hide");
    f.pass(0.1);
    for kept in ["sneak", "hush"] {
        f.use_(p, kept);
        f.pass(0.1);
        assert!(f.holds(p, "hide", p), "{kept} broke it");
    }
    f.use_(p, "loud");
    f.pass(0.1);
    assert!(!f.holds(p, "hide", p), "another ability didn't break it");
}

#[test]
fn a_swing_breaks_action_statuses_but_not_kept_ones() {
    let (mut f, p) = lifetimes(
        json!([
            {"id": "hide", "name": "Hide", "breaksOn": ["action"]},
            {"id": "form", "name": "Form", "breaksOn": ["action"], "keptBy": {"tags": ["form"]}}
        ]),
        json!([{"id": "both", "name": "both", "target": "self", "gcd": 0, "effects": [gaining("hide"), gaining("form")]}]),
    );
    f.use_(p, "both");
    f.pass(0.1);
    let at = f.cm.get(-1).unwrap().body.at;
    let u = f.cm.get_mut(p).unwrap();
    u.body.yaw = 0.0;
    u.body.at = at;
    f.cm.attack(p, -1);
    f.pass(0.1);
    assert!(!f.holds(p, "hide", p) && f.holds(p, "form", p));
}

#[test]
fn consumed_by() {
    let (mut f, p) = lifetimes(
        json!([
            {"id": "once", "name": "Once", "consumedBy": {"abilities": ["blast"]}},
            {"id": "thrice", "name": "Thrice", "consumedBy": {"tag": "spell", "uses": 3}},
            {"id": "pile", "name": "Pile", "stacking": "stack", "consumedBy": {"tag": "spell", "stacks": 2}},
            {"id": "self", "name": "Self", "consumedBy": {"abilities": ["selfish"]}}
        ]),
        json!([
            self_buff("gain", json!([gaining("once"), gaining("thrice"), gaining("pile"), gaining("pile"), gaining("pile")])),
            self_buff("selfish", json!([gaining("self")])),
            {"id": "blast", "name": "blast", "target": "self", "gcd": 0, "tags": ["spell"]},
            self_buff("other", json!([]))
        ]),
    );
    f.use_(p, "gain");
    f.pass(0.1);
    f.use_(p, "other");
    f.pass(0.1);
    assert!(f.holds(p, "once", p), "another ability used it");
    f.use_(p, "blast");
    f.pass(0.1);
    assert!(!f.holds(p, "once", p), "the ability didn't use it");
    assert_eq!(f.held(p, "thrice", p).map(|h| h.uses), Some(2));
    assert_eq!(f.held(p, "pile", p).map(|h| h.stacks), Some(1));
    f.use_(p, "blast");
    f.pass(0.1);
    assert!(!f.holds(p, "pile", p), "the stacks ran out but it stayed");
    f.use_(p, "blast");
    f.pass(0.1);
    assert!(!f.holds(p, "thrice", p), "three uses didn't end it");
    f.use_(p, "selfish");
    f.pass(0.1);
    assert!(f.holds(p, "self", p), "the use that put it on spent it");
}

/// A use's own effects still see a status it's about to spend.
#[test]
fn a_status_lasts_through_the_use_that_spends_it() {
    let (mut f, p) = lifetimes(
        json!([{"id": "ready", "name": "Ready", "consumedBy": {"abilities": ["strike"]}}]),
        json!([
            self_buff("gain", json!([gaining("ready")])),
            self_buff(
                "strike",
                json!([{"type": "heal", "affects": "self", "amount": 1,
                "when": [{"status": "ready", "on": "self"}]}])
            )
        ]),
    );
    f.use_(p, "gain");
    f.pass(0.1);
    f.heard(p, &[]);
    f.use_(p, "strike");
    f.pass(0.5);
    assert_eq!(f.heard(p, &["hit"]).len(), 1);
    assert!(!f.holds(p, "ready", p), "it wasn't spent");
}

fn on_dummy(id: &str, effects: Value) -> Value {
    json!({"id": id, "name": id, "target": "enemy", "gcd": 0, "range": 100, "effects": effects})
}

/// A fight between a player with these abilities and a second one of the same class
/// (lifetimes_test.go's two).
fn two(statuses: Value, abilities: Value) -> (Fight, i64, i64) {
    let class = frost_with(statuses, abilities);
    let (mut f, p) = Fight::fighting_as(class.clone());
    let other = f.enter(2, Some(class), 1);
    f.tick();
    (f, p, other)
}

#[test]
fn two_casters_keep_their_own_copies() {
    let (mut f, p, other) = two(
        json!([{"id": "mark", "name": "Mark", "duration": 20}]),
        json!([
            on_dummy("put", json!([{"type": "status", "affects": "target", "status": "mark"}])),
            on_dummy("take", json!([{"type": "consume", "affects": "target", "status": "mark"}])),
            on_dummy("more", json!([{"type": "extend", "affects": "target", "status": "mark", "seconds": 5}])),
            {"id": "needs", "name": "needs", "target": "enemy", "gcd": 0, "range": 100,
             "requires": [{"status": "mark", "on": "target"}]}
        ]),
    );
    f.use_(p, "put");
    f.use_(other, "put");
    f.pass(0.1);
    assert!(f.holds(-1, "mark", p) && f.holds(-1, "mark", other));
    let was = f.held(-1, "mark", other).unwrap().until;
    f.use_(p, "more");
    f.pass(0.1);
    assert_eq!(
        f.held(-1, "mark", other).unwrap().until,
        was,
        "extending mine moved theirs"
    );
    f.use_(p, "take");
    f.pass(0.1);
    assert!(
        !f.holds(-1, "mark", p) && f.holds(-1, "mark", other),
        "after taking mine"
    );
    let got = f.heard(p, &["statusGone"]);
    assert!(got.len() == 1 && got[0]["from"] == p, "statusGone = {got:?}");
    f.use_(p, "needs");
    assert_eq!(
        f.heard(p, &["refused"]).len(),
        1,
        "another caster's copy met my condition"
    );
    f.use_(other, "needs");
    assert!(
        f.heard(other, &["refused"]).is_empty(),
        "my own copy didn't meet my condition"
    );
}

#[test]
fn limit_counts_only_your_own_copies() {
    let (mut f, p, other) = two(
        json!([{"id": "mark", "name": "Mark", "duration": 60, "limit": 1}]),
        json!([on_dummy(
            "put",
            json!([{"type": "status", "affects": "target", "status": "mark"}])
        )]),
    );
    f.use_(p, "put");
    f.use_(other, "put");
    f.pass(0.1);
    assert_eq!(f.cm.get(-1).unwrap().statuses.len(), 2);
}

#[test]
fn a_group_holds_one_status_whoever_put_it_on() {
    let (mut f, p, other) = two(
        json!([{"id": "aura", "name": "Aura", "group": "aura"}]),
        json!([on_dummy(
            "put",
            json!([{"type": "status", "affects": "target", "status": "aura"}])
        )]),
    );
    f.use_(p, "put");
    f.pass(0.1);
    f.use_(other, "put");
    f.pass(0.1);
    assert_eq!(f.cm.get(-1).unwrap().statuses.len(), 1);
    assert!(f.holds(-1, "aura", other));
}

#[test]
fn leaving_takes_off_what_you_put_on() {
    let (mut f, p, other) = two(
        json!([{"id": "mark", "name": "Mark"}]),
        json!([on_dummy(
            "put",
            json!([{"type": "status", "affects": "target", "status": "mark"}])
        )]),
    );
    f.use_(p, "put");
    f.use_(other, "put");
    f.pass(0.1);
    f.heard(other, &[]);
    f.cm.state.players.remove(&p);
    f.cm.remove(p);
    assert!(!f.holds(-1, "mark", p) && f.holds(-1, "mark", other));
    let got = f.heard(other, &["statusGone"]);
    assert!(got.len() == 1 && got[0]["from"] == p, "statusGone = {got:?}");
}

/// A status the swing ends still shows on the swing, so the swing has to be said first.
#[test]
fn swing_is_said_before_what_it_ends() {
    let (mut f, p) = lifetimes(
        json!([{"id": "next", "name": "Next", "breaksOn": ["action"]}]),
        json!([self_buff("next", json!([gaining("next")]))]),
    );
    f.use_(p, "next");
    f.pass(0.1);
    f.heard(p, &[]);
    f.cm.get_mut(p).unwrap().body.at[2] += 12.0;
    f.cm.attack(p, -1);
    f.pass(0.1);
    let got = f.heard(p, &["swung", "statusGone"]);
    assert!(
        got.len() == 2 && got[0]["type"] == "swung" && got[1]["type"] == "statusGone",
        "heard = {got:?}"
    );
}

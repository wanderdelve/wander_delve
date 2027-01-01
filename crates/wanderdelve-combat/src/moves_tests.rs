//! moves_test.go's tests of the moves abilities make: charges, dashes, blinks, leaps,
//! knockbacks and pulls. Walking and the movement checks are the server's.

use serde_json::{Value, json};

use crate::Use;
use crate::harness::{Fight, frost_with};

/// A fight with the dummy 30 ft ahead of the player and an ability doing this move
/// (moves_test.go's moving).
fn moving(mut e: Value, target: &str) -> (Fight, i64) {
    e["type"] = json!("move");
    if e.get("affects").is_none() {
        e["affects"] = json!("self");
    }
    let (mut f, p) = Fight::fighting();
    f.add_abilities(
        p,
        json!([{"id": "shift", "name": "Shift", "target": target, "gcd": 0, "range": 1000, "effects": [e]}]),
    );
    let at = f.cm.get(p).unwrap().body.at;
    f.cm.get_mut(-1).unwrap().body.at = [at[0], at[1], at[2] + 30.0];
    f.cm.get_mut(p).unwrap().body.yaw = 0.0;
    (f, p)
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() < 0.01)
}

fn at(f: &Fight, id: i64) -> [f64; 3] {
    f.cm.get(id).unwrap().body.at
}

#[test]
fn charge_stops_in_melee_range() {
    let (mut f, p) = moving(json!({"kind": "charge", "to": "target"}), "any");
    let from = at(&f, p);
    f.heard(p, &[]);
    f.use_(p, "shift");
    f.pass(0.05);
    let want = [from[0], from[1], from[2] + 25.0];
    assert!(near(at(&f, p), want), "at {:?}, want {want:?}", at(&f, p));
    let got = f.heard(p, &["forced"]);
    assert!(
        got.len() == 1
            && got[0]["kind"] == "charge"
            && (got[0]["seconds"].as_f64().unwrap() - 25.0 / 60.0).abs() <= 0.01,
        "forced = {got:?}"
    );
}

#[test]
fn move_kinds() {
    for (e, target, dx, dz, seconds, arc) in [
        (
            json!({"kind": "dash", "distance": 10, "speed": 20}),
            "self",
            0.0,
            10.0,
            0.5,
            0.0,
        ),
        (
            json!({"kind": "blink", "distance": 12}),
            "self",
            0.0,
            12.0,
            0.0,
            0.0,
        ),
        (
            json!({"kind": "leapBack", "distance": 15}),
            "self",
            0.0,
            -15.0,
            0.5,
            8.0,
        ),
        (
            json!({"kind": "glide", "distance": 30}),
            "self",
            0.0,
            30.0,
            2.0,
            3.0,
        ),
        (
            json!({"kind": "knockup", "height": 6}),
            "self",
            0.0,
            0.0,
            0.4,
            6.0,
        ),
        (
            json!({"kind": "behind", "to": "target"}),
            "enemy",
            0.0,
            27.0,
            0.0,
            0.0,
        ),
        (
            json!({"kind": "leap", "to": "target", "height": 20}),
            "enemy",
            0.0,
            25.0,
            25.0 / 40.0,
            20.0,
        ),
    ] {
        let kind = e["kind"].clone();
        let (mut f, p) = moving(e, target);
        if kind == "behind" {
            f.cm.get_mut(-1).unwrap().body.yaw = 0.0;
        }
        let from = at(&f, p);
        f.heard(p, &[]);
        f.use_(p, "shift");
        f.pass(0.05);
        let want = [from[0] + dx, from[1], from[2] + dz];
        assert!(near(at(&f, p), want), "{kind}: at {:?}, want {want:?}", at(&f, p));
        let got = f.heard(p, &["forced"]);
        assert!(
            got.len() == 1 && (got[0]["seconds"].as_f64().unwrap_or(0.0) - seconds).abs() <= 0.01,
            "{kind}: forced = {got:?}, want {seconds} s"
        );
        assert_eq!(got[0]["height"].as_f64().unwrap_or(0.0), arc, "{kind}: height");
    }
}

#[test]
fn leap_goes_to_the_ground_point() {
    let (mut f, p) = moving(json!({"kind": "leap"}), "ground");
    let from = at(&f, p);
    let spot = [from[0] + 7.0, from[1], from[2] + 7.0];
    f.cm.use_ability(
        p,
        &Use {
            ability: "shift".into(),
            target: 0,
            spot: Some(spot),
        },
    );
    f.pass(0.05);
    assert!(near(at(&f, p), spot), "at {:?}, want {spot:?}", at(&f, p));
}

/// Two players of one class with these abilities.
fn two(abilities: Value) -> (Fight, i64, i64) {
    let class = frost_with(json!([]), abilities);
    let (mut f, p) = Fight::fighting_as(class.clone());
    let other = f.enter(2, Some(class), 1);
    f.tick();
    (f, p, other)
}

#[test]
fn knockback_and_pull_move_others() {
    let (mut f, p, other) = two(json!([
        {"id": "shove", "name": "Shove", "target": "ally", "gcd": 0, "range": 1000,
         "effects": [{"type": "move", "affects": "target", "kind": "knockback", "distance": 10}]},
        {"id": "yank", "name": "Yank", "target": "ally", "gcd": 0, "range": 1000,
         "effects": [{"type": "move", "affects": "target", "kind": "pull"}]}
    ]));
    let mine = at(&f, p);
    f.cm.get_mut(other).unwrap().body.at = [mine[0], mine[1], mine[2] + 20.0];
    f.heard(p, &[]);
    f.heard(other, &[]);
    f.use_on(p, "shove", other);
    f.pass(0.05);
    let want = [mine[0], mine[1], mine[2] + 30.0];
    assert!(
        near(at(&f, other), want),
        "knocked to {:?}, want {want:?}",
        at(&f, other)
    );
    assert_eq!(f.heard(other, &["forced"]).len(), 1, "they heard");
    let got = f.heard(p, &["forced"]);
    assert!(got.len() == 1 && got[0]["id"] == other, "you heard {got:?}");
    f.use_on(p, "yank", other);
    f.pass(0.05);
    let want = [mine[0], mine[1], mine[2] + 5.0];
    assert!(
        near(at(&f, other), want),
        "pulled to {:?}, want {want:?}",
        at(&f, other)
    );
}

#[test]
fn moves_leave_dummies_where_they_are() {
    let (mut f, p) = moving(json!({"kind": "knockback", "affects": "target"}), "enemy");
    let was = at(&f, -1);
    f.use_(p, "shift");
    f.pass(0.05);
    assert_eq!(at(&f, -1), was, "the dummy moved");
}

#[test]
fn a_move_stops_other_casts() {
    let (mut f, p, other) = two(json!([
        {"id": "shove", "name": "Shove", "target": "ally", "gcd": 0, "range": 1000,
         "effects": [{"type": "move", "affects": "target", "kind": "knockback"}]},
        {"id": "slowcast", "name": "Slow", "target": "self", "gcd": 0, "castTime": 2}
    ]));
    f.use_(other, "slowcast");
    f.pass(0.1);
    f.use_on(p, "shove", other);
    f.pass(0.05);
    assert!(!f.casting(other), "the cast went on");
}

/// An amount can grow with how far its user's last forced move took them.
#[test]
fn an_amount_grows_with_the_distance_just_moved() {
    let (mut f, p) = moving(json!({"kind": "charge", "to": "target"}), "any");
    f.add_abilities(
        p,
        json!([{"id": "wreck", "name": "Wreck", "target": "enemy", "gcd": 0, "range": 100,
            "effects": [{"type": "damage", "affects": "target",
                         "amount": {"base": 10, "byDistanceMoved": {"perFoot": 0.02, "upTo": 1.3}}}]}]),
    );
    f.set_dice(0.5);
    let wreck = |f: &mut Fight| {
        let was = f.damage(-1);
        f.use_(p, "wreck");
        f.pass(0.2);
        f.damage(-1) - was
    };
    let plain = wreck(&mut f);
    f.use_(p, "shift"); // 25 ft
    f.pass(0.6);
    assert_eq!(f.cm.get(p).unwrap().last_moved.round(), 25.0);
    let after = wreck(&mut f);
    assert!(
        (after - plain * 1.3).abs() < 1e-6,
        "{after} after a charge, {plain} before: 1.5 capped at 1.3"
    );
}

/// A mark notes where its user stands, and a move to the mark takes them back there once.
#[test]
fn a_move_can_go_back_to_a_marked_spot() {
    let (mut f, p) = moving(json!({"kind": "blink", "to": "mark"}), "self");
    f.add_abilities(
        p,
        json!([
            {"id": "markit", "name": "Mark", "target": "self", "gcd": 0,
             "effects": [{"type": "mark", "affects": "self", "duration": 8}]},
            {"id": "away", "name": "Away", "target": "self", "gcd": 0,
             "effects": [{"type": "move", "affects": "self", "kind": "blink", "distance": 20}]}
        ]),
    );
    let home = at(&f, p);
    f.use_(p, "markit");
    f.use_(p, "away");
    f.pass(0.1);
    assert!(!near(at(&f, p), home), "it didn't go");
    f.use_(p, "shift");
    f.pass(0.5);
    assert!(near(at(&f, p), home), "at {:?}, home {home:?}", at(&f, p));
    f.use_(p, "away");
    f.pass(0.1);
    let there = at(&f, p);
    f.use_(p, "shift");
    f.pass(0.5);
    assert!(near(at(&f, p), there), "a mark takes you back once");
}

/// An ability's effects find who they reach before any lands, so one around `self` lands where a
/// blink leaves from, and one around `landing` where it arrives.
#[test]
fn an_effect_around_the_landing_lands_where_the_casters_move_ends() {
    for (around, behind, ahead) in [("self", 5.0, 0.0), ("landing", 0.0, 5.0)] {
        let talent = json!([{"type": "modify", "abilities": ["step"],
            "addEffects": [{"type": "damage", "affects": "enemies", "around": around, "radius": 10, "amount": 5}]}]);
        let (mut f, p) = crate::harness::status_fight(&[("talent", &talent.to_string())]);
        f.add_abilities(
            p,
            json!([{"id": "step", "name": "Step", "target": "self", "gcd": 0,
                "effects": [{"type": "move", "affects": "self", "kind": "blink", "distance": 60}]}]),
        );
        let at = f.cm.get(p).unwrap().body.at;
        let far = -9;
        f.cm.add_dummy(far, "main", [at[0], at[1], at[2] + 63.0]);
        f.cm.get_mut(-1).unwrap().body.at = [at[0], at[1], at[2] - 4.0];
        f.cm.get_mut(p).unwrap().body.yaw = 0.0;
        f.use_(p, "talent");
        f.pass(0.1);
        let (was_behind, was_ahead) = (f.damage(-1), f.damage(far));
        f.use_(p, "step");
        f.pass(0.1);
        let moved = f.cm.get(p).unwrap().body.at[2] - at[2];
        assert!((moved - 60.0).abs() < 0.5, "{around}: blinked {moved}");
        assert_eq!(
            (f.damage(-1) - was_behind, f.damage(far) - was_ahead),
            (behind, ahead),
            "{around}: where it left, where it landed"
        );
    }
}

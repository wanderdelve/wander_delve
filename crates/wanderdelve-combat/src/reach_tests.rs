//! beforehit_test.go's, reach_test.go's and size_test.go's tests: triggers before a hit lands,
//! reaches from edge to edge, and size.

use std::sync::Arc;

use serde_json::{Value, json};
use wanderdelve_protocol::messages::HitFromServer;
use wanderdelve_rules::combat::{MELEE_FT, MELEE_GAP_FT, PLAYER_REACH, Stats, StatusEffect};

use crate::facts::{SMALLEST_SIZE, melee_reach, range_reach, reach_from, reach_of, size_on};
use crate::harness::{Fight, class_of, frost};
use crate::time::seconds;
use crate::{Held, StatusKey, Unit};

/// Puts a status, from its JSON, on a unit, from `from`, as beforehit_test.go's putOnFor.
fn put_on_for(f: &mut Fight, on: i64, from: i64, status: Value, stacks: i64, lasts: f64) {
    let def: wanderdelve_rules::combat::Status = serde_json::from_value(status).unwrap();
    let id = def.id.clone();
    let now = f.now();
    let mut held = Held::new(Arc::new(def), "", None, now);
    held.stacks = stacks;
    if lasts > 0.0 {
        held.until = now.add(seconds(lasts));
    }
    held.serial = f.cm.serial();
    f.cm.get_mut(on)
        .unwrap()
        .statuses
        .insert(StatusKey::new(&id, from), held);
}

#[test]
fn triggers_before_a_hit_lands() {
    let (mut f, p) = Fight::fighting();
    f.roomy(p);
    f.pass(0.1);
    let hurt = |f: &mut Fight, share: f64| {
        let n = f.cm.get(p).unwrap().max_health * share;
        let now = f.now();
        f.cm.harm(None, p, n, &mut HitFromServer::default(), None, now);
    };
    put_on_for(
        &mut f,
        p,
        p,
        json!({"id": "watch", "effects": [{"type": "trigger", "on": "wouldFallBelow", "threshold": 40,
            "effect": {"type": "status", "affects": "self", "status": "chill001"}}]}),
        1,
        0.0,
    );
    let u = f.cm.get_mut(p).unwrap();
    u.health = u.max_health;
    hurt(&mut f, 0.3); // to 70%: not below 40
    assert!(!f.holds(p, "chill001", p), "a hit that stays above 40% fired it");
    hurt(&mut f, 0.4); // to 30%
    assert!(
        f.holds(p, "chill001", p),
        "a hit that takes you below 40% didn't fire it"
    );

    f.cm.get_mut(p)
        .unwrap()
        .statuses
        .remove(&StatusKey::new("watch", p));
    put_on_for(
        &mut f,
        p,
        p,
        json!({"id": "save", "effects": [{"type": "trigger", "on": "wouldDie",
            "effect": {"type": "heal", "affects": "self", "amount": {"maxHealth": 0.5}}}]}),
        1,
        0.0,
    );
    let u = f.cm.get_mut(p).unwrap();
    u.health = u.max_health * 0.3;
    hurt(&mut f, 0.4);
    let u = f.cm.get(p).unwrap();
    let got = u.health / u.max_health;
    assert!(
        (0.35..=0.45).contains(&got),
        "healed before a killing hit, it's at {got:.2} of its health"
    );
}

fn unit(reach: f64, size_shown: f64) -> Unit {
    let mut u = Unit::new(0, Stats::default(), 0.0);
    u.reach = reach;
    u.size_shown = size_shown;
    u
}

#[test]
fn ranges_run_from_edge_to_edge() {
    let you = unit(0.0, 0.0);
    let cat = unit(1.0, 0.0);
    let tyrant = unit(12.0, 0.0);
    assert_eq!(melee_reach(Some(&you), Some(&cat)), MELEE_FT, "melee to a cat");
    assert_eq!(
        melee_reach(Some(&you), Some(&tyrant)),
        PLAYER_REACH + 12.0 + MELEE_GAP_FT,
        "melee to a tyrant"
    );
    assert_eq!(
        range_reach(40.0, Some(&you), Some(&tyrant)),
        40.0 + PLAYER_REACH + 12.0,
        "40 ft to a tyrant"
    );
    assert_eq!(
        range_reach(40.0, Some(&you), None),
        40.0 + PLAYER_REACH,
        "40 ft to a spot"
    );
    assert_eq!(
        reach_of(Some(&unit(12.0, 1.5))),
        18.0,
        "a tyrant grown half again"
    );
    let big = unit(0.0, 2.0);
    assert_eq!(
        melee_reach(Some(&big), Some(&you)),
        9.0 + 2.0 * 4.5 + PLAYER_REACH + MELEE_GAP_FT,
        "grown twice: your body, twice its growth again, theirs and the gap"
    );
    assert_eq!(
        melee_reach(Some(&you), Some(&big)),
        PLAYER_REACH + 9.0 + MELEE_GAP_FT,
        "melee to someone grown twice: only their body grows"
    );
    assert_eq!(reach_from(Some(&unit(0.0, 0.5))), 2.25, "shrunk to half");
}

#[test]
fn a_size_status_resizes_its_holder_for_all_to_see() {
    let (mut f, p) = Fight::fighting();
    let o = f.enter(2, Some(class_of(frost())), 1);
    f.tick();
    f.heard(p, &[]);
    f.heard(o, &[]);
    put_on_for(
        &mut f,
        p,
        p,
        json!({"id": "growth", "name": "Growth", "kind": "buff", "duration": 60,
            "effects": [{"type": "size", "multiply": 1.5}]}),
        2,
        60.0,
    );
    let now = f.now();
    f.cm.refit(p, now);
    let reach = melee_reach(f.cm.get(o), f.cm.get(p));
    let got = f.heard(o, &["size"]);
    assert!(
        got.len() == 1 && got[0]["size"] == 2.0 && got[0]["id"] == p,
        "others heard {got:?}; two stacks of 1.5 should stop at the most, 2"
    );
    assert_eq!(f.cm.get(p).unwrap().size_shown, 2.0);
    assert_eq!(
        reach,
        PLAYER_REACH * 3.0 + MELEE_GAP_FT,
        "its reach doubled, and the other's"
    );
    f.cm.get_mut(p)
        .unwrap()
        .statuses
        .remove(&StatusKey::new("growth", p));
    let now = f.now();
    f.cm.refit(p, now);
    let got = f.heard(o, &["size"]);
    assert!(
        got.len() == 1 && got[0]["size"] == 1.0,
        "after it ends: heard {got:?}"
    );
    // Go's layer shows a size of 1 as none; what's kept is 1.
    assert_eq!(f.cm.get(p).unwrap().size_shown, 1.0);
}

#[test]
fn size_stays_within_its_least_and_most() {
    let (mut f, _) = Fight::fighting();
    put_on_for(
        &mut f,
        -1,
        1,
        json!({"id": "shrink", "effects": [{"type": "size", "multiply": 0.2}]}),
        1,
        0.0,
    );
    assert_eq!(size_on(f.cm.get(-1).unwrap()), SMALLEST_SIZE);
}

#[test]
fn a_size_effect_reads_its_multiply() {
    let e: StatusEffect = serde_json::from_value(json!({"type": "size", "multiply": 1.25})).unwrap();
    assert_eq!(e.multiply, Some(1.25));
}

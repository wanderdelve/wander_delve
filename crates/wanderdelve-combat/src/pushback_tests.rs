//! Pushback: hits on someone casting delay the cast, or cut a channel short.

use serde_json::json;

use crate::combat::hit;
use crate::harness::{Fight, frost_with};

/// A player with a 2 s cast and a 3 s channel that heals each second, and another player.
fn casting() -> (Fight, i64, i64) {
    let class = frost_with(
        json!([{"id": "nopush", "name": "Steady", "kind": "buff", "duration": 60, "effects": [{"type": "immune", "controls": ["pushback"]}]}]),
        json!([
            {"id": "slowcast", "name": "Bolt", "school": "frost", "target": "self", "gcd": 0, "castTime": 2},
            {"id": "drain", "name": "Drain", "school": "frost", "target": "self", "gcd": 0,
             "channel": {"duration": 3, "ticks": 3},
             "effects": [{"type": "heal", "affects": "self", "amount": 1}]},
            {"id": "steady", "name": "Steady", "target": "self", "gcd": 0,
             "effects": [{"type": "status", "affects": "self", "status": "nopush"}]}
        ]),
    );
    let (mut f, p) = Fight::fighting_as(class.clone());
    let other = f.enter(2, Some(class), 1);
    f.tick();
    (f, p, other)
}

/// `from` hits `on` for 1, as a hit of `ticked` if that isn't empty.
fn strike(f: &mut Fight, from: i64, on: i64, ticked: &str) {
    let now = f.now();
    let mut h = hit(from, on, "damage");
    h.ticked = ticked.to_string();
    f.cm.harm(Some(from), on, 1.0, &mut h, None, now);
}

fn casting_now(f: &Fight, p: i64) -> bool {
    f.cm.get(p).unwrap().fighter.as_ref().unwrap().cast.is_some()
}

#[test]
fn the_first_two_hits_of_a_cast_each_delay_it_half_a_second() {
    let (mut f, p, other) = casting();
    f.use_(p, "slowcast");
    f.pass(0.5);
    f.heard(p, &[]);
    for _ in 0..3 {
        strike(&mut f, other, p, "");
    }
    let pushed = f.heard(p, &["pushedBack"]);
    assert!(
        pushed.len() == 2 && pushed[0]["seconds"] == 0.5 && pushed[0]["id"] == p,
        "heard {pushed:?}"
    );
    f.pass(2.4);
    assert!(casting_now(&f, p), "let go before its 3 s");
    f.pass(0.2);
    assert!(!casting_now(&f, p), "still casting past 3 s");
}

#[test]
fn ticks_your_own_damage_and_immunity_dont_push_back() {
    let (mut f, p, other) = casting();
    f.use_(p, "steady");
    f.pass(0.05);
    f.use_(p, "slowcast");
    f.pass(0.5);
    strike(&mut f, other, p, "");
    let (mut g, q, other2) = casting();
    g.use_(q, "slowcast");
    g.pass(0.5);
    strike(&mut g, other2, q, "burn");
    strike(&mut g, q, q, "");
    g.heard(q, &[]);
    for (fight, who) in [(&mut f, p), (&mut g, q)] {
        assert!(fight.heard(who, &["pushedBack"]).is_empty(), "pushed back");
        fight.pass(1.6);
        assert!(!casting_now(fight, who), "the cast was delayed");
    }
}

#[test]
fn a_hit_cuts_a_channel_short_instead() {
    let (mut f, p, other) = casting();
    f.use_(p, "drain");
    f.pass(0.5);
    strike(&mut f, other, p, "");
    strike(&mut f, other, p, "");
    f.heard(p, &[]);
    f.pass(1.4);
    assert!(casting_now(&f, p), "ended before its cut end at 2 s");
    f.pass(0.2);
    assert!(!casting_now(&f, p), "still channelling past its cut end");
    let stopped = f.heard(p, &["stopped"]);
    assert_eq!(stopped.len(), 1, "heard {stopped:?}");
    f.pass(1.5);
    let heals = f
        .heard(p, &["hit"])
        .iter()
        .filter(|h| h["effect"] == "heal")
        .count();
    assert_eq!(heals, 0, "a tick landed after the channel was cut");
}

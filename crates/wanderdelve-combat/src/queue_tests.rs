//! queue_test.go's tests of presses waiting to fire, and smoothing_test.go's of smoothing and
//! periodic chances.

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use wanderdelve_protocol::messages::HitFromServer;

use crate::harness::{Fight, status_fight};
use crate::time::{MILLISECOND, secs};
use crate::{QUEUE_LASTS, smoothed_left};

/// What p's been told waits to fire, in order, "" for none (queue_test.go's queuedNow).
fn queued_now(f: &mut Fight, p: i64) -> Vec<Value> {
    f.heard(p, &["queued"])
        .into_iter()
        .map(|m| m["ability"].clone())
        .collect()
}

fn used_now(f: &mut Fight, p: i64) -> Vec<Value> {
    f.heard(p, &["used"])
        .into_iter()
        .map(|m| m["ability"].clone())
        .collect()
}

#[test]
fn a_press_near_the_global_cooldowns_end_waits_and_fires() {
    let (mut f, p) = Fight::fighting();
    f.use_(p, "zap");
    f.pass(1.2);
    f.heard(p, &[]);
    f.use_(p, "zap");
    let got = f.heard(p, &["queued", "refused"]);
    assert!(
        got.len() == 1 && got[0]["type"] == "queued" && got[0]["ability"] == "zap",
        "pressed: {got:?}"
    );
    f.pass(0.15);
    assert!(used_now(&mut f, p).is_empty(), "fired early");
    f.pass(0.2);
    let got = f.heard(p, &["used", "queued"]);
    assert!(
        got.len() == 2 && got[0]["ability"] == "" && got[1]["ability"] == "zap",
        "fired: {got:?}"
    );
}

#[test]
fn a_press_too_early_is_refused() {
    let (mut f, p) = Fight::fighting();
    f.use_(p, "zap");
    f.pass(0.5);
    f.heard(p, &[]);
    f.use_(p, "zap");
    f.refusal(p, "not ready yet");
}

#[test]
fn a_later_press_takes_the_queued_ones_place() {
    let (mut f, p) = Fight::fighting();
    f.use_(p, "zap");
    f.pass(1.2);
    f.heard(p, &[]);
    f.use_(p, "zap");
    f.use_(p, "nova");
    let got = queued_now(&mut f, p);
    assert!(got.len() == 2 && got[1] == "nova", "queued {got:?}");
    f.pass(0.5);
    assert_eq!(used_now(&mut f, p), [json!("nova")]);
}

#[test]
fn a_press_near_a_casts_end_fires_as_it_lands() {
    let (mut f, p) = Fight::fighting();
    f.use_(p, "bolt");
    f.pass(1.7);
    f.heard(p, &[]);
    f.use_(p, "zap");
    assert_eq!(queued_now(&mut f, p), [json!("zap")]);
    f.pass(0.35); // the bolt lets go at 2 s
    assert_eq!(used_now(&mut f, p), [json!("zap")]);
}

#[test]
fn a_press_short_of_its_cost_waits_for_it_then_gives_up() {
    let (mut f, p) = Fight::fighting();
    f.set_resource(p, "mana", 50.0);
    f.use_(p, "zap");
    assert_eq!(queued_now(&mut f, p), [json!("zap")]);
    f.set_resource(p, "mana", 200.0);
    f.pass(0.05);
    assert_eq!(used_now(&mut f, p), [json!("zap")]);
    f.pass(2.0);
    f.set_resource(p, "mana", 0.0);
    f.heard(p, &[]);
    f.use_(p, "zap");
    f.pass(secs(QUEUE_LASTS) + 0.05);
    let got = f.heard(p, &["queued", "refused"]);
    assert!(
        got.len() == 3 && got[1]["ability"] == "" && got[2]["why"] == "not enough mana",
        "gave up: {got:?}"
    );
}

#[test]
fn a_press_waiting_on_time_fires_when_it_ends_not_at_the_tick() {
    let (mut f, p) = Fight::fighting();
    let waited = Arc::new(Mutex::new(0));
    let w = waited.clone();
    f.cm.wake = Some(Box::new(move |_, wait| *w.lock().unwrap() = wait));
    f.use_(p, "zap");
    f.pass(1.2);
    f.heard(p, &[]);
    f.use_(p, "zap");
    let got = *waited.lock().unwrap();
    assert!(
        (290 * MILLISECOND..=310 * MILLISECOND).contains(&got),
        "waits {got} ns, want 300ms"
    );
    f.wait(0.3);
    let now = f.now();
    f.cm.fire_queued(p, now);
    assert_eq!(used_now(&mut f, p), [json!("zap")]);
}

/// A `smooth` holds back its share of each hit and lands it evenly over its seconds.
#[test]
fn smoothing_spreads_a_hit() {
    let (mut f, p) = status_fight(&[("tide", r#"[{"type":"smooth","share":0.5,"seconds":4}]"#)]);
    f.use_(p, "tide");
    f.pass(0.5);
    let full = f.health(p);
    let now = f.now();
    f.cm.harm(None, p, 20.0, &mut HitFromServer::default(), None, now);
    let lost = full - f.health(p);
    assert!(
        (lost - 10.0).abs() <= 1e-6,
        "lost {lost} at once, want half of 20"
    );
    let left = smoothed_left(f.cm.get(p).unwrap());
    assert!((left - 10.0).abs() <= 1e-6, "{left} held back, want 10");
    f.pass(2.0);
    let left = smoothed_left(f.cm.get(p).unwrap());
    assert!(
        (4.0..=6.0).contains(&left),
        "{left} held back halfway through, want about 5"
    );
    f.pass(2.5);
    assert_eq!(
        smoothed_left(f.cm.get(p).unwrap()),
        0.0,
        "still held back after its 4 s"
    );
}

fn dripping(fx: &str) -> (Fight, i64) {
    let (mut f, p) = status_fight(&[("drip", fx)]);
    f.add_resource(p, json!({"key": "grit", "kind": "points", "max": 10}));
    f.use_(p, "drip");
    (f, p)
}

/// A periodic with a `chance` ticks only that often, and one with `when` only while it holds.
#[test]
fn periodic_chance_and_conditions() {
    for (name, fx, want) in [
        (
            "a chance that fails",
            r#"[{"type":"periodic","every":1,"does":"resource","resource":"grit","amount":1,"chance":0.4}]"#,
            false,
        ),
        (
            "a chance that lands",
            r#"[{"type":"periodic","every":1,"does":"resource","resource":"grit","amount":1,"chance":0.6}]"#,
            true,
        ),
        (
            "a condition that fails",
            r#"[{"type":"periodic","every":1,"does":"resource","resource":"grit","amount":1,"when":[{"inCombat":true}]}]"#,
            false,
        ),
        (
            "no condition",
            r#"[{"type":"periodic","every":1,"does":"resource","resource":"grit","amount":1}]"#,
            true,
        ),
    ] {
        let (mut f, p) = dripping(fx);
        f.pass(3.0);
        assert_eq!(f.resource(p, "grit") > 0.0, want, "{name}: ticked");
    }
}

/// A pseudo-random periodic chance grows each tick it misses, so even a roll that a plain chance
/// never takes comes in the end, and starts over when it does.
#[test]
fn pseudo_random_periodic_chance() {
    for (name, fx, want) in [
        (
            "plain",
            r#"[{"type":"periodic","every":1,"does":"resource","resource":"grit","amount":1,"chance":0.2}]"#,
            0.0,
        ),
        (
            "pseudo-random",
            r#"[{"type":"periodic","every":1,"does":"resource","resource":"grit","amount":1,"chance":0.2,"pseudoRandom":true}]"#,
            2.0,
        ),
    ] {
        let (mut f, p) = dripping(fx);
        f.set_dice(0.3); // the sixth try, at 6 steps of about 0.056, takes it
        f.pass(12.5);
        assert_eq!(f.resource(p, "grit"), want, "{name}");
    }
}

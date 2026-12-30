//! A hireling's orders: stopped it does nothing, sent to a spot it waits there and fights from
//! it, sent to an object it uses it once, and told whom to attack it starts the fight.

use serde_json::json;
use wanderdelve_protocol::messages::{AttackFromClient, ClientMessage, UseFromClient, UseObjectFromClient};

use super::controls::Controls;
use super::fight_tests::{arena, fight};
use super::hireling::{Hireling, Order};
use super::state::State;
use super::strategies::Strategy;
use super::trail::Trail;

/// A hireling in the arena, following Arwen, its party not fighting, the goblin 50 ft east its
/// party's target.
fn hireling() -> (Hireling, State, Controls) {
    let (s, c) = arena();
    let mut h = Hireling::new(
        fight(json!({"notice_feet": 120.0})),
        Trail::new("Arwen".into(), 500.0, 10.0, 0.0),
    );
    h.target = Some(-1);
    (h, s, c)
}

/// Ticks it `n` times a tenth of a second apart, and gives what it sent that wasn't a move.
fn run(h: &mut Hireling, s: &mut State, c: &mut Controls, n: usize) -> Vec<ClientMessage> {
    let mut sent = Vec::new();
    for k in 0..n {
        let now = k as f64 * 0.1;
        s.now = now;
        h.tick(s, c, now);
        c.advance(0.1);
        c.report(now);
        sent.extend(c.outbox.drain(..).filter(|m| {
            !matches!(
                m,
                ClientMessage::Move(_) | ClientMessage::Heartbeat(_) | ClientMessage::FindPath(_)
            )
        }));
    }
    sent
}

/// Whether it attacked `target` or used an ability on it.
fn attacks(sent: &[ClientMessage], target: i64) -> bool {
    sent.iter().any(|m| match m {
        ClientMessage::Attack(AttackFromClient { target: t }) => *t == target,
        ClientMessage::Use(UseFromClient { target: t, .. }) => *t == target,
        _ => false,
    })
}

/// Where it's walking to by the server's way, if anywhere.
fn walking_to(c: &Controls) -> Option<[f64; 3]> {
    c.walk.as_ref().map(|w| w.to)
}

#[test]
fn stopped_it_stands_and_fights_nothing_even_in_a_fight() {
    let (mut h, mut s, mut c) = hireling();
    h.order = Order::Stop;
    h.engaged = true;
    let sent = run(&mut h, &mut s, &mut c, 20);
    assert!(!attacks(&sent, -1), "{sent:?}");
    assert_eq!(c.at, [0.0; 3]);
    h.order = Order::Follow;
    assert!(attacks(&run(&mut h, &mut s, &mut c, 40), -1), "let go, it fights");
}

#[test]
fn sent_to_a_spot_it_waits_there_and_fights_from_it_once_its_party_does() {
    let (mut h, mut s, mut c) = hireling();
    let spot = [-30.0, 0.0, 20.0];
    h.order = Order::Spot(spot);
    run(&mut h, &mut s, &mut c, 1);
    assert_eq!(walking_to(&c), Some(spot));
    c.at = spot;
    let sent = run(&mut h, &mut s, &mut c, 5);
    assert!(!attacks(&sent, -1), "it starts nothing: {sent:?}");
    h.engaged = true;
    assert!(
        attacks(&run(&mut h, &mut s, &mut c, 40), -1),
        "it steps out to cast"
    );
}

#[test]
fn sent_to_an_object_it_goes_to_it_uses_it_once_and_waits_by_it() {
    let (mut h, mut s, mut c) = hireling();
    let lever = [20.0, 0.0, 30.0];
    h.order = Order::Use {
        key: "lever".into(),
        at: lever,
    };
    let used = |sent: &[ClientMessage]| {
        sent.iter()
            .filter(|m| matches!(m, ClientMessage::UseObject(UseObjectFromClient { key }) if key == "lever"))
            .count()
    };
    assert_eq!(used(&run(&mut h, &mut s, &mut c, 1)), 0, "too far off yet");
    assert_eq!(walking_to(&c), Some(lever));
    c.at = [19.0, 0.0, 28.0];
    assert_eq!(used(&run(&mut h, &mut s, &mut c, 10)), 1);
    assert_eq!(used(&run(&mut h, &mut s, &mut c, 10)), 0, "once");
    h.order = Order::Follow;
    run(&mut h, &mut s, &mut c, 1);
    h.order = Order::Use {
        key: "lever".into(),
        at: lever,
    };
    assert_eq!(used(&run(&mut h, &mut s, &mut c, 1)), 1, "again when told again");
}

#[test]
fn told_whom_to_attack_it_starts_the_fight_and_takes_it_over_the_marks() {
    let (mut h, mut s, mut c) = hireling();
    s.others
        .insert(-4, super::fight_tests::character(-4, "Goblin", [0.0, 0.0, -40.0]));
    h.attack = Some(-4);
    let sent = run(&mut h, &mut s, &mut c, 20);
    assert!(attacks(&sent, -4), "{sent:?}");
    assert!(!attacks(&sent, -1));
}

#[test]
fn following_it_starts_nothing() {
    let (mut h, mut s, mut c) = hireling();
    let sent = run(&mut h, &mut s, &mut c, 20);
    assert!(!attacks(&sent, -1), "{sent:?}");
}

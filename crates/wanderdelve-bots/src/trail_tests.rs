//! Following along the leader's way: the bot keeps its own spot back along it, goes round the
//! corners the leader did, and asks the way back when it's knocked off.

use wanderdelve_protocol::messages::{Character, ClientMessage};

use super::controls::Controls;
use super::fight_tests::character;
use super::state::{State, distance};
use super::trail::Trail;

fn state() -> State {
    let mut s = State {
        me: Some(character(1, "Wren", [0.0; 3])),
        ..State::default()
    };
    s.others.insert(2, character(2, "Ada", [0.0; 3]));
    s
}

fn ada(s: &mut State) -> &mut Character {
    s.others.get_mut(&2).unwrap()
}

/// Walks Ada at a run to each of `to` in turn, the follower ticking and moving 10 times a second,
/// and gives every place the follower was.
fn lead(s: &mut State, c: &mut Controls, t: &mut Trail, to: &[[f64; 2]]) -> Vec<[f64; 3]> {
    let mut been = Vec::new();
    for p in to {
        loop {
            let at = ada(s).at;
            let (dx, dz) = (p[0] - at[0], p[1] - at[2]);
            let left = dx.hypot(dz);
            let step = left.min(2.1);
            if left > 0.0 {
                ada(s).at = [at[0] + dx / left * step, 0.0, at[2] + dz / left * step];
            }
            t.tick(s, c);
            c.advance(0.1);
            been.push(c.at);
            if left <= 0.0 {
                break;
            }
        }
    }
    been
}

/// Lets the follower catch up for `n` ticks with Ada standing still.
fn settle(s: &mut State, c: &mut Controls, t: &mut Trail, n: usize) {
    for _ in 0..n {
        t.tick(s, c);
        c.advance(0.1);
    }
}

#[test]
fn it_follows_round_the_corners_its_leader_went_round_and_keeps_its_spot_behind() {
    let mut s = state();
    let mut c = Controls::new();
    let mut t = Trail::new("Ada".into(), 500.0, 10.0, 0.0);
    let been = lead(&mut s, &mut c, &mut t, &[[40.0, 0.0], [40.0, 40.0]]);
    settle(&mut s, &mut c, &mut t, 30);
    // It never cut across the corner at (40, 0).
    let cut = been.iter().any(|p| p[0] < 36.0 && p[2] > 4.0);
    assert!(!cut, "cut the corner");
    let at = c.at;
    assert!(
        (at[0] - 40.0).abs() < 1.0 && (at[2] - 30.0).abs() < 2.0,
        "10 ft back along the way, at {at:?}"
    );
}

#[test]
fn followers_keep_spots_of_their_own_a_few_feet_apart() {
    let mut s = state();
    let (mut c1, mut c2) = (Controls::new(), Controls::new());
    let mut t1 = Trail::new("Ada".into(), 500.0, 10.0, -2.0);
    let mut t2 = Trail::new("Ada".into(), 500.0, 13.0, 2.0);
    for _ in 0..20 {
        let at = ada(&mut s).at;
        ada(&mut s).at = [at[0] + 2.1, 0.0, 0.0];
        t1.tick(&s, &mut c1);
        t2.tick(&s, &mut c2);
        c1.advance(0.1);
        c2.advance(0.1);
    }
    for _ in 0..30 {
        t1.tick(&s, &mut c1);
        t2.tick(&s, &mut c2);
        c1.advance(0.1);
        c2.advance(0.1);
    }
    let gap = distance(c1.at, c2.at);
    assert!(gap >= 3.0, "only {gap} ft apart, at {:?} and {:?}", c1.at, c2.at);
    let lead = ada(&mut s).at;
    for c in [&c1, &c2] {
        let back = lead[0] - c.at[0];
        assert!((9.0..=20.0).contains(&back), "{back} ft behind");
    }
}

#[test]
fn knocked_off_its_leaders_way_it_asks_the_way_back() {
    let mut s = state();
    let mut c = Controls::new();
    let mut t = Trail::new("Ada".into(), 500.0, 10.0, 0.0);
    lead(&mut s, &mut c, &mut t, &[[40.0, 0.0]]);
    c.outbox.clear();
    c.adopt([20.0, 0.0, 25.0], 0.0);
    t.tick(&s, &mut c);
    c.report(30.0);
    let asked = c.outbox.iter().any(|m| matches!(m, ClientMessage::FindPath(_)));
    assert!(asked, "it asked the way back");
}

#[test]
fn a_leader_come_from_afar_is_walked_to() {
    let mut s = state();
    let mut c = Controls::new();
    let mut t = Trail::new("Ada".into(), 500.0, 10.0, 0.0);
    settle(&mut s, &mut c, &mut t, 1);
    ada(&mut s).at = [100.0, 0.0, 0.0];
    t.tick(&s, &mut c);
    c.report(1.0);
    let asked = c.outbox.iter().any(|m| matches!(m, ClientMessage::FindPath(_)));
    assert!(asked, "it asked the way to her");
}

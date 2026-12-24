//! Climbing a ladder: it takes 1 s, then puts you at the other end, climbing a second more there,
//! unless you're hurt or move.

use crate::climbing::{ARRIVE_S, CLIMB_S, Climb};
use crate::combat::hit;
use crate::harness::Fight;

const TOP: Climb = Climb {
    to: [100.0, 20.0, 98.0],
    yaw: 3.0,
    up: true,
};

/// A player and another, the player starting up a ladder.
fn climbing() -> (Fight, i64, i64) {
    let (mut f, p) = Fight::fighting();
    let other = f.enter(2, None, 1);
    f.tick();
    f.heard(p, &[]);
    f.cm.start_climb(p, "ladder:up", TOP);
    (f, p, other)
}

fn at(f: &Fight, p: i64) -> [f64; 3] {
    f.cm.get(p).unwrap().body.at
}

#[test]
fn a_climb_puts_you_at_the_ladder_s_other_end_facing_away_still_climbing() {
    let (mut f, p, other) = climbing();
    let using = f.heard(p, &["objectUsing", "climbing"]);
    assert_eq!(using[0]["label"], "Climbing");
    assert_eq!(
        (using[1]["key"].as_str(), using[1]["up"].as_bool()),
        (Some("ladder:up"), Some(true))
    );
    assert_eq!(using[1]["seconds"], CLIMB_S);
    assert_eq!(f.heard(other, &["climbing"]).len(), 1, "those near see it climb");
    let from = at(&f, p);
    f.pass(CLIMB_S - 0.2);
    assert_eq!(at(&f, p), from, "it's still climbing");
    f.pass(0.3);
    assert_eq!(at(&f, p), TOP.to);
    assert_eq!(f.cm.get(p).unwrap().body.yaw, TOP.yaw);
    let heard = f.heard(p, &["climbing", "teleport"]);
    let kinds: Vec<_> = heard
        .iter()
        .map(|m| (m["type"].as_str(), m["seconds"].as_f64()))
        .collect();
    assert_eq!(
        kinds,
        [
            (Some("climbing"), Some(0.0)),
            (Some("teleport"), None),
            (Some("climbing"), Some(ARRIVE_S))
        ]
    );
}

#[test]
fn being_hurt_or_moving_stops_a_climb_where_it_began() {
    for hurt in [true, false] {
        let (mut f, p, other) = climbing();
        let from = at(&f, p);
        f.pass(CLIMB_S / 2.0);
        if hurt {
            let now = f.now();
            f.cm.harm(Some(other), p, 1.0, &mut hit(other, p, "damage"), None, now);
        } else {
            f.cm.stop_using(p); // as a move does
        }
        f.pass(CLIMB_S);
        assert_eq!(at(&f, p), from, "hurt {hurt}");
        let stopped = f.heard(other, &["climbing"]);
        assert_eq!(stopped.last().unwrap()["seconds"], 0.0, "hurt {hurt}");
    }
}

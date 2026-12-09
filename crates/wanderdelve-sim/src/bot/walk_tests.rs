//! walk_test.go's tests: the bot walks by the way the server finds, asking again only as it must.

use std::sync::Arc;

use wanderdelve_protocol::messages::{ClientMessage, FindPathFromClient, PathFromServer};

use super::controls::Controls;
use super::test_grounds::{Level, WalledOff};
use super::walk::horizontal;

/// Controls on no ground at (0, 0, 0).
fn walker() -> Controls {
    let mut c = Controls::new();
    c.adopt([0.0, 0.0, 0.0], 0.0);
    c
}

/// Has the controls walk to `to` for a tick at now, and report.
fn walk_tick(c: &mut Controls, to: [f64; 3], now: f64) {
    c.now = now; // as the runner has it
    c.walk_to(to, 1.0);
    c.advance(0.05);
    c.report(now);
}

/// The asks for the way the controls have sent.
fn asks(c: &Controls) -> Vec<FindPathFromClient> {
    c.outbox
        .iter()
        .filter_map(|m| match m {
            ClientMessage::FindPath(f) => Some(f.clone()),
            _ => None,
        })
        .collect()
}

fn path_to(spot: [f64; 3], places: &[[f64; 3]]) -> PathFromServer {
    PathFromServer {
        spot,
        places: places.to_vec(),
        ..PathFromServer::default()
    }
}

#[test]
fn a_bot_walks_the_way_its_told() {
    let mut c = walker();
    let to = [0.0, 0.0, 40.0];
    walk_tick(&mut c, to, 0.0);
    let a = asks(&c);
    assert_eq!(a.len(), 1);
    assert_eq!((a[0].spot, a[0].short), (to, 1.0));
    assert_eq!((c.yaw, c.forward), (0.0, 1), "it runs straight while it waits");
    c.path(&path_to([9.0, 9.0, 9.0], &[[5.0, 0.0, 0.0]])); // to somewhere it didn't ask
    c.path(&path_to(to, &[[20.0, 0.0, 0.0], [20.0, 0.0, 40.0], to]));
    let mut now = 0.05;
    while now < 5.0 && c.forward != 0 {
        walk_tick(&mut c, to, now);
        assert!(c.at[0] <= 20.0 + 1e-9, "it cut across to {:?}", c.at);
        now += 0.05;
    }
    assert!(horizontal(c.at, to) <= 1.0 + 1e-9, "at {:?} at {now:.2} s", c.at);
    assert_eq!(asks(&c).len(), 1);
    walk_tick(&mut c, [0.0, 0.0, 41.0], now); // there, and it's moved a little: no need to ask
    assert_eq!(asks(&c).len(), 1, "it asked again, there");
}

#[test]
fn a_bot_asks_again_when_the_place_moves_or_its_knocked_off() {
    let mut c = walker();
    let to = [0.0, 0.0, 100.0];
    walk_tick(&mut c, to, 0.0);
    c.path(&path_to(to, &[[10.0, 0.0, 50.0], to]));
    walk_tick(&mut c, [0.0, 0.0, 105.0], 0.5); // moved less than REPATH_FT
    walk_tick(&mut c, [0.0, 0.0, 110.0], 0.6); // moved further, but it asked too lately
    assert_eq!(asks(&c).len(), 1);
    walk_tick(&mut c, [0.0, 0.0, 110.0], 1.0);
    let a = asks(&c);
    assert_eq!((a.len(), a[1].spot), (2, [0.0, 0.0, 110.0]), "after it moved");
    c.adopt([-5.0, 0.0, 0.0], 0.0); // put back by the server
    walk_tick(&mut c, [0.0, 0.0, 110.0], 2.0);
    assert_eq!(asks(&c).len(), 3, "after it was put back");
    c.move_toward(5.0, 5.0, 0.0, None);
    assert!(c.walk.is_none(), "walking straight, it still has a way");
    c.stop();
    assert!(
        c.goal.is_none() && c.walk.is_none(),
        "stopped, it still has somewhere to go"
    );
}

#[test]
fn a_bot_told_theres_no_way_runs_straight_and_asks_less() {
    let mut c = walker();
    let to = [0.0, 0.0, 100.0];
    walk_tick(&mut c, to, 0.0);
    c.path(&path_to(to, &[]));
    let w = c.walk.as_ref().unwrap();
    assert!(w.places.is_empty() && w.no_way);
    assert_eq!(c.goal.as_ref().map(|g| g.z), Some(100.0));
    walk_tick(&mut c, to, 2.0);
    assert_eq!(asks(&c).len(), 1, "asked again soon");
    walk_tick(&mut c, to, 5.0);
    assert_eq!(asks(&c).len(), 2, "asked again after a wait");
    c.path(&path_to(to, &[]));
    walk_tick(&mut c, [0.0, 0.0, 120.0], 6.0); // moved: it asks sooner
    assert_eq!(asks(&c).len(), 3, "asked again when it moved");
}

#[test]
fn a_bot_stopped_on_the_way_asks_again() {
    let mut c = walker();
    c.ground = Some(Arc::new(Level));
    c.adopt([0.0, 0.0, 0.0], 0.0);
    let to = [0.0, 7.0, 100.0];
    walk_tick(&mut c, to, 0.0);
    c.ground = Some(Arc::new(WalledOff));
    walk_tick(&mut c, to, 0.05);
    assert_eq!(c.forward, 0);
    assert!(c.walk.as_ref().unwrap().lost);
    c.ground = Some(Arc::new(Level));
    walk_tick(&mut c, to, 1.0);
    assert_eq!(asks(&c).len(), 2);
}

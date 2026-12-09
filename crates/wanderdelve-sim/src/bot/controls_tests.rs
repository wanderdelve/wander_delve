//! controls_test.go's tests: the bot reports its moves, and keeps to the ground as it walks.

use std::sync::Arc;

use wanderdelve_ground::{Result, Sample};
use wanderdelve_nav::NavGround;
use wanderdelve_protocol::messages::ClientMessage;

use super::controls::Controls;
use super::test_grounds::dry;

fn controls_at(at: [f64; 3], yaw: f64, g: Option<Arc<dyn NavGround>>) -> Controls {
    let mut c = Controls::new();
    c.ground = g;
    c.adopt(at, yaw);
    c
}

/// What was sent: each message's type, and the moves' fields.
fn types(c: &Controls) -> Vec<&'static str> {
    c.outbox
        .iter()
        .map(|m| match m {
            ClientMessage::Move(_) => "move",
            ClientMessage::Heartbeat(_) => "heartbeat",
            _ => "other",
        })
        .collect()
}

fn last_move(c: &Controls) -> &wanderdelve_protocol::messages::MoveFromClient {
    c.outbox
        .iter()
        .rev()
        .find_map(|m| match m {
            ClientMessage::Move(m) => Some(m),
            _ => None,
        })
        .expect("a move")
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn reports_a_move_then_heartbeats() {
    let mut c = controls_at([0.0, 10.0, 0.0], 0.5, None);
    c.report(0.0);
    c.report(0.5);
    c.report(1.0);
    assert_eq!(types(&c), ["move", "heartbeat"]);
    let m = last_move(&c);
    assert_eq!((m.t, m.at, m.yaw), (0.0, [0.0, 10.0, 0.0], 0.5));
    let mv = m.r#move.as_ref().unwrap();
    assert_eq!((mv.forward, mv.gait.as_str()), (0, "run"));
    let ClientMessage::Heartbeat(h) = &c.outbox[1] else {
        panic!()
    };
    assert_eq!(h.t, 1000.0);
}

#[test]
fn climbs_toward_a_goals_height_no_faster_than_it_moves() {
    let mut c = controls_at([0.0, 10.0, 0.0], 0.0, None);
    c.move_toward(0.0, 100.0, 0.0, Some(100.0));
    c.advance(1.0);
    assert_eq!(c.at, [0.0, 31.0, 21.0]);
}

#[test]
fn reports_afresh_from_where_the_server_puts_it() {
    let mut c = controls_at([0.0, 10.0, 0.0], 0.0, None);
    c.report(0.0);
    c.adopt([5.0, 10.0, 5.0], 1.0);
    c.report(0.1);
    assert_eq!(types(&c), ["move", "move"]);
    assert_eq!((last_move(&c).at, last_move(&c).yaw), ([5.0, 10.0, 5.0], 1.0));
}

#[test]
fn runs_to_a_goal_and_stops() {
    let mut c = controls_at([0.0, 10.0, 0.0], 0.0, None);
    c.move_toward(0.0, 42.0, 0.0, Some(20.0));
    c.advance(1.0);
    c.report(0.0);
    assert_eq!(c.at, [0.0, 20.0, 21.0]);
    assert_eq!(last_move(&c).r#move.as_ref().unwrap().forward, 1);
    c.report(0.5);
    assert_eq!(
        types(&c).last(),
        Some(&"heartbeat"),
        "a heartbeat at 0.5 s moving"
    );
    c.advance(1.0);
    c.advance(1.0);
    c.report(1.0);
    assert_eq!(c.at, [0.0, 20.0, 42.0]);
    assert_eq!(types(&c).last(), Some(&"move"));
    assert_eq!(last_move(&c).r#move.as_ref().unwrap().forward, 0);
}

#[test]
fn stops_short_of_a_goal() {
    let mut c = controls_at([0.0, 10.0, 0.0], 0.0, None);
    c.move_toward(100.0, 0.0, 5.0, None);
    for _ in 0..50 {
        c.advance(0.1);
    }
    assert_eq!(c.forward, 0);
    assert!((c.at[0] - 95.0).abs() < 0.001, "{:?}", c.at);
}

/// Ground rising `rise` feet a foot east of x = 10, a lake 10 ft deep west of x = -10, and the
/// land ending at x = 100, with a slab standing across x = wall if wall isn't 0.
struct Slope {
    rise: f64,
    wall: f64,
}

impl NavGround for Slope {
    fn at(&self, x: f64, _: f64) -> Result<Option<Sample>> {
        if x > 100.0 {
            return Ok(None);
        }
        if x < -10.0 {
            return Ok(Some(Sample {
                ground: 0.0,
                water: 10.0,
                ..Sample::default()
            }));
        }
        Ok(Some(dry(10.0 + self.rise * (x - 10.0).max(0.0), 0.0)))
    }
    fn enters(&self, a: [f64; 3], b: [f64; 3]) -> Result<Option<String>> {
        let crosses = self.wall != 0.0 && (a[0] < self.wall) != (b[0] < self.wall);
        Ok(crosses.then(|| "a slab".to_string()))
    }
    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> Result<bool> {
        Ok(true)
    }
}

fn slope(rise: f64, wall: f64) -> Option<Arc<dyn NavGround>> {
    Some(Arc::new(Slope { rise, wall }))
}

#[test]
fn keeps_to_the_ground() {
    let mut c = controls_at([0.0, 10.0, 0.0], 0.0, slope(1.0, 0.0));
    c.move_toward(50.0, 0.0, 0.0, Some(500.0));
    c.advance(1.0);
    assert_eq!((c.at[0], c.at[1]), (21.0, 21.0));
}

#[test]
fn stops_at_the_end_of_the_land_or_a_steep_slope() {
    let mut c = controls_at([0.0, 10.0, 0.0], 0.0, slope(1.0, 0.0));
    c.move_toward(200.0, 0.0, 0.0, None);
    for _ in 0..6 {
        c.advance(1.0);
    }
    assert!(c.at[0] <= 100.0 && c.forward == 0, "off the land: {:?}", c.at);
    let mut steep = controls_at([0.0, 10.0, 0.0], 0.0, slope(2.0, 0.0));
    steep.move_toward(50.0, 0.0, 0.0, None);
    for _ in 0..3 {
        steep.advance(0.25);
    }
    assert!(
        steep.at[0] < 15.0 && steep.forward == 0,
        "up the steep: {:?}",
        steep.at
    );
}

/// Ground rising 2.75 ft a foot south of z = 0, a 70° face, and flat to the north.
struct Face;

impl NavGround for Face {
    fn at(&self, _: f64, z: f64) -> Result<Option<Sample>> {
        if z <= 0.0 {
            return Ok(Some(dry(10.0, 0.0)));
        }
        Ok(Some(dry(10.0 + 2.75 * z, 2.75)))
    }
    fn enters(&self, _: [f64; 3], _: [f64; 3]) -> Result<Option<String>> {
        Ok(None)
    }
    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> Result<bool> {
        Ok(true)
    }
}

#[test]
fn doesnt_slant_up_a_steep_face() {
    // Each step climbs about 0.11 ft a foot, but onto a face too steep to walk.
    let mut c = controls_at([0.0, 10.0 + 2.75 * 0.1, 0.1], 0.0, Some(Arc::new(Face)));
    c.move_toward(50.0, 2.0, 0.0, None);
    c.advance(1.0);
    assert!(c.at[0] <= 1.0 && c.forward == 0, "{:?}", c.at);
}

#[test]
fn stops_at_a_slab() {
    let mut c = controls_at([0.0, 10.0, 0.0], 0.0, slope(0.0, 30.0));
    c.move_toward(50.0, 0.0, 0.0, None);
    for _ in 0..10 {
        c.advance(0.25);
    }
    assert!(c.at[0] < 30.0 && c.forward == 0, "{:?}", c.at);
}

#[test]
fn swims_in_deep_water() {
    let mut c = controls_at([0.0, 10.0, 0.0], 0.0, slope(1.0, 0.0));
    c.move_toward(-100.0, 0.0, 0.0, None);
    c.advance(0.5);
    c.advance(1.0);
    assert_eq!(c.at[1], 5.5);
    assert!(near(c.at[0], -10.5 - 14.2), "{:?}", c.at);
    c.report(0.0);
    assert!(last_move(&c).r#move.as_ref().unwrap().swim);
}

#[test]
fn sinks_and_swims_where_its_put_in_deep_water() {
    let mut c = controls_at([-50.0, 10.8, 0.0], 0.0, slope(1.0, 0.0));
    c.report(0.0);
    let m = last_move(&c);
    assert!(m.r#move.as_ref().unwrap().swim);
    assert_eq!(m.at[1], 5.5);
}

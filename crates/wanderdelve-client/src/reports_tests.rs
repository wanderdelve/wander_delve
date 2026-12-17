use wanderdelve_ground::Sample;
use wanderdelve_protocol::messages::{
    ClientMessage, CorrectFromServer, ForcedFromServer, ServerMessage, SpeedFromServer,
};

use crate::reports::Reporter;
use crate::walker::{Controls, WalkGround, Walker};

struct Flat;

impl WalkGround for Flat {
    fn sample(&self, _x: f64, _z: f64) -> Option<Sample> {
        Some(Sample {
            water: f64::NAN,
            ..Default::default()
        })
    }

    fn blocks(&self, _a: [f64; 3], _b: [f64; 3]) -> bool {
        false
    }
}

fn kind(m: &Option<ClientMessage>) -> &'static str {
    match m {
        Some(ClientMessage::Move(_)) => "move",
        Some(ClientMessage::Heartbeat(_)) => "heartbeat",
        Some(_) => "other",
        None => "",
    }
}

#[test]
fn sends_a_move_when_movement_changes_and_heartbeats_between() {
    let mut w = Walker::new([0.0; 3], 0.0, &Flat);
    let mut r = Reporter::default();
    let still = Controls::default();
    assert_eq!(kind(&r.next(&w, &still, 0.0)), "move", "the first report");
    assert_eq!(kind(&r.next(&w, &still, 900.0)), "");
    assert_eq!(
        kind(&r.next(&w, &still, 1000.0)),
        "heartbeat",
        "a second standing still"
    );

    let forward = Controls {
        forward: true,
        ..Controls::default()
    };
    w.step(0.1, &forward, &Flat);
    let sent = r.next(&w, &forward, 1100.0);
    let Some(ClientMessage::Move(m)) = &sent else {
        panic!("{sent:?}");
    };
    assert_eq!(m.r#move.as_ref().unwrap().forward, 1);
    assert_eq!(m.at, w.at);
    assert_eq!(m.t, 1100.0);
    assert_eq!(kind(&r.next(&w, &forward, 1500.0)), "");
    assert_eq!(
        kind(&r.next(&w, &forward, 1600.0)),
        "heartbeat",
        "half a second moving"
    );
}

#[test]
fn a_jump_is_a_move_saying_so() {
    let mut w = Walker::new([0.0; 3], 0.0, &Flat);
    let mut r = Reporter::default();
    let still = Controls::default();
    r.next(&w, &still, 0.0);
    w.step(0.1, &Controls { jump: true, ..still }, &Flat);
    let Some(ClientMessage::Move(m)) = r.next(&w, &still, 100.0) else {
        panic!("a move");
    };
    assert!(m.r#move.unwrap().jump);
}

#[test]
fn a_step_round_something_is_reported_at_once() {
    let mut w = Walker::new([0.0; 3], 0.0, &Flat);
    let mut r = Reporter::default();
    let still = Controls::default();
    r.next(&w, &still, 0.0);
    w.slid = true;
    assert_eq!(kind(&r.next(&w, &still, 20.0)), "heartbeat");
}

#[test]
fn the_server_puts_you_back_carries_you_and_slows_you() {
    let mut w = Walker::new([0.0; 3], 0.0, &Flat);
    let mut r = Reporter::default();
    let still = Controls::default();
    r.next(&w, &still, 0.0);
    let correct = ServerMessage::Correct(CorrectFromServer {
        at: [5.0, 0.0, 6.0],
        yaw: 1.0,
    });
    assert!(r.hear(&correct, 7, &mut w));
    assert_eq!((w.at, w.yaw), ([5.0, 0.0, 6.0], 1.0));
    assert_eq!(
        kind(&r.next(&w, &still, 10.0)),
        "move",
        "reports afresh from there"
    );

    let someone_else = ServerMessage::Forced(ForcedFromServer {
        id: 8,
        ..Default::default()
    });
    assert!(!r.hear(&someone_else, 7, &mut w));
    let forced = ServerMessage::Forced(ForcedFromServer {
        id: 7,
        from: w.at,
        at: [25.0, 0.0, 6.0],
        seconds: 0.5,
        ..Default::default()
    });
    r.hear(&forced, 7, &mut w);
    assert!(w.trip.is_some());
    assert_eq!(kind(&r.next(&w, &still, 20.0)), "", "nothing while carried");

    r.hear(
        &ServerMessage::Speed(SpeedFromServer {
            movement_speed: 50.0,
            swim_speed: 100.0,
        }),
        7,
        &mut w,
    );
    assert_eq!(w.speed_share, 0.5);
}

#[test]
fn a_corner_steered_round_is_reported_at_once() {
    let w = Walker::new([0.0; 3], 0.0, &Flat);
    let mut r = Reporter::default();
    let still = Controls::default();
    r.next(&w, &still, 0.0);
    assert_eq!(kind(&r.next(&w, &still, 100.0)), "");
    r.report_soon();
    assert_eq!(kind(&r.next(&w, &still, 100.0)), "heartbeat");
}

#[test]
fn at_a_frame_every_few_seconds_it_still_sends_a_heartbeat_each_second() {
    let w = Walker::new([0.0; 3], 0.0, &Flat);
    let mut r = Reporter::default();
    let still = Controls::default();
    r.next(&w, &still, 0.0);
    // Each frame moves the client's clock on only a little.
    for frame in 1..5 {
        r.waited(1.5);
        assert_eq!(kind(&r.next(&w, &still, f64::from(frame) * 50.0)), "heartbeat");
    }
    r.waited(0.4);
    assert_eq!(kind(&r.next(&w, &still, 250.0)), "");
}

//! Climbers drawn on their ladders, and ladders as right-click targets.

use wanderdelve_protocol::messages::{ClimbingFromServer, LadderSpot, ServerMessage};

use crate::clickables::{Does, LADDER_REACH_FT, Stands, clickables};
use crate::climbs::Climbs;
use crate::cursors::Kind;
use crate::loot::Loot;
use crate::mail::Mail;
use crate::objects::Objects;
use crate::professions::Crafts;

/// A 10 ft ladder leant back 2 ft, its front facing south (+z).
fn ladder() -> LadderSpot {
    LadderSpot {
        key: "ladder:a".into(),
        foot: [100.0, 10.0, 100.0],
        top: [100.0, 20.0, 98.0],
        yaw: 0.0,
    }
}

fn climbing(id: i64, up: bool, seconds: f64) -> ServerMessage {
    ServerMessage::Climbing(ClimbingFromServer {
        id,
        key: "ladder:a".into(),
        up,
        seconds,
    })
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9)
}

#[test]
fn a_climber_s_drawn_going_up_or_down_the_ladder_in_front_of_it_facing_it() {
    let mut climbs = Climbs::default();
    let ladders = [ladder()];
    climbs.hear(&climbing(7, true, 3.0), 50.0);
    let (at, yaw) = climbs.drawn(7, &ladders, 51.5).unwrap();
    assert!(
        near(at, [100.0, 15.0, 100.1]),
        "halfway up, 1.1 ft out in front: {at:?}"
    );
    assert!((yaw - std::f64::consts::PI).abs() < 1e-9, "facing it, north");
    assert!(
        near(climbs.drawn(7, &ladders, 60.0).unwrap().0, [100.0, 20.0, 99.1]),
        "at the top, and staying"
    );
    climbs.hear(&climbing(8, false, 3.0), 50.0);
    assert!(near(
        climbs.drawn(8, &ladders, 51.0).unwrap().0,
        [100.0, 50.0 / 3.0, 99.1 + 2.0 / 3.0]
    ));
    climbs.hear(&climbing(7, true, 0.0), 52.0);
    assert_eq!(climbs.drawn(7, &ladders, 52.0), None, "it stopped");
    assert_eq!(climbs.drawn(9, &ladders, 52.0), None, "never climbing");
    assert_eq!(climbs.drawn(8, &[], 52.0), None, "a ladder it isn't told of");
}

#[test]
fn a_ladder_is_climbed_by_a_right_click_from_near_either_end() {
    let objects = Objects {
        ladders: vec![ladder()],
        ..Default::default()
    };
    let all = clickables(
        &objects,
        &Crafts::default(),
        &Loot::default(),
        &Mail::default(),
        &[],
    );
    let l = &all[0];
    assert_eq!(
        (&l.does, l.pointer, l.words.as_str()),
        (&Does::Use("ladder:a".into()), Some(Kind::Use), "Climb")
    );
    assert_eq!((l.at, l.reach), ([100.0, 99.0], LADDER_REACH_FT + 1.0));
    assert_eq!(l.stands, Stands::Other(10.0, 10.0));
}

//! Climbers climbing in place, and ladders as right-click targets.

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

#[test]
fn a_climber_climbs_in_place_for_as_long_as_the_server_says_or_till_it_stops() {
    let mut climbs = Climbs::default();
    climbs.hear(&climbing(7, true, 1.0), 50.0);
    assert!(climbs.climbing(7, 50.9));
    assert!(!climbs.climbing(7, 51.1), "done");
    assert!(!climbs.climbing(8, 50.5), "never climbing");
    climbs.hear(&climbing(7, true, 1.0), 52.0);
    climbs.hear(&climbing(7, true, 0.0), 52.5);
    assert!(!climbs.climbing(7, 52.6), "it stopped");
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

use wanderdelve_protocol::messages::Move;
use wanderdelve_render::characters::cast::Way;

use crate::cast::their_stance;

fn moving(forward: i64, strafe: i64, gait: &str) -> Move {
    Move {
        forward,
        strafe,
        gait: gait.into(),
        ..Move::default()
    }
}

#[test]
fn others_move_the_way_they_said_they_were_going() {
    let ahead = their_stance(&moving(1, 0, "run"), false, false);
    assert_eq!((ahead.way, ahead.walking), (Way::Ahead, false));
    assert!(ahead.speed > 0.0);
    assert_eq!(their_stance(&moving(-1, 1, "run"), false, false).way, Way::Back);
    assert_eq!(their_stance(&moving(1, 1, "run"), false, false).way, Way::Ahead);
    assert_eq!(their_stance(&moving(0, 1, "walk"), false, false).way, Way::Left);
    assert_eq!(their_stance(&moving(0, -1, "walk"), false, false).way, Way::Right);
    assert!(their_stance(&moving(0, -1, "walk"), false, false).walking);
    let still = their_stance(&Move::default(), false, false);
    assert_eq!(still.speed, 0.0);
    // In the air, but not swimming; and dead.
    assert!(their_stance(&Move::default(), true, false).airborne);
    let swim = Move {
        swim: true,
        forward: 1,
        ..Move::default()
    };
    let swimming = their_stance(&swim, true, false);
    assert!(swimming.swimming && !swimming.airborne);
    assert!(their_stance(&Move::default(), false, true).dead);
}

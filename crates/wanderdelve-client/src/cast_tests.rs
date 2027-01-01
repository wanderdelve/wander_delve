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

#[test]
fn bodies_are_needed_yours_first_then_those_in_view_then_the_rest_nearest_first() {
    use wanderdelve_render::characters::cast::{Stance, Unit};
    let camera = wanderdelve_render::Camera {
        at: glam::Vec3::ZERO,
        heading: 0.7,
        tilt: -0.2,
        fov: 60.0,
        aspect: 2.0,
    };
    let ahead = camera.forward();
    let ahead = glam::DVec2::new(ahead.x as f64, ahead.z as f64).normalize();
    let look = serde_json::json!({});
    let at = |along: f64, across: f64| {
        let p = ahead * along + ahead.perp() * across;
        [p.x, 0.0, p.y]
    };
    let unit = |id: i64, at: [f64; 3]| Unit {
        id,
        look: &look,
        npc: true,
        variants: 0,
        at,
        yaw: 0.0,
        stance: Stance::default(),
        act: None,
        hidden: false,
        stealthed: false,
        size: 0.0,
    };
    let mut units = [
        unit(1, at(-5.0, 0.0)),
        unit(2, at(80.0, 0.0)),
        unit(3, at(0.0, 0.0)),
        unit(4, at(20.0, 5.0)),
        unit(5, at(0.0, 30.0)),
    ];
    crate::cast::by_need(&mut units, Some(3), &camera);
    let order: Vec<i64> = units.iter().map(|u| u.id).collect();
    assert_eq!(
        order,
        [3, 4, 2, 1, 5],
        "yours, then ahead nearest first, then behind and beside"
    );
}

#[test]
fn someone_in_a_form_is_drawn_in_it_and_otherwise_in_their_own_look() {
    let mut c = wanderdelve_protocol::messages::Character {
        look: serde_json::json!({"body": "people"}),
        ..Default::default()
    };
    assert_eq!(crate::cast::shown_look(&c)["body"], "people");
    c.form = serde_json::json!({"body": "lizard"});
    assert_eq!(crate::cast::shown_look(&c)["body"], "lizard");
}

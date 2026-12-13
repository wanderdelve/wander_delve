use glam::Vec3;

use super::fly::{Fly, Moving};

fn fly() -> Fly {
    Fly {
        at: Vec3::new(0.0, 100.0, 0.0),
        heading: 0.0,
        tilt: 0.0,
    }
}

#[test]
fn it_starts_over_the_middle_looking_down() {
    let f = Fly::over([0.0, 0.0, 4096.0, 8192.0], Some(50.0));
    assert_eq!(f.at, Vec3::new(2048.0, 850.0, 4096.0));
    assert!(f.tilt < 0.0);
}

#[test]
fn forward_is_where_it_heads_and_right_its_right() {
    let mut f = fly();
    f.fly(
        Moving {
            forward: 1.0,
            ..Moving::default()
        },
        1.0,
        Some(0.0),
    );
    assert!(f.at.z > 100.0 && f.at.x.abs() < 1e-3, "{:?}", f.at);
    let camera = fly().camera(1.0);
    assert!(camera.forward().z > 0.99, "it looks the way it flies");

    let mut f = fly();
    f.fly(
        Moving {
            right: 1.0,
            ..Moving::default()
        },
        1.0,
        Some(0.0),
    );
    // Looking toward +z with y up, the right is -x.
    assert!(f.at.x < -100.0, "{:?}", f.at);
}

#[test]
fn it_flies_faster_higher_and_never_into_the_ground() {
    assert!(Fly::speed(1000.0) > Fly::speed(100.0));
    assert_eq!(Fly::speed(0.0), Fly::speed(1.0), "it keeps a least speed");

    let mut f = fly();
    f.fly(
        Moving {
            up: -1.0,
            ..Moving::default()
        },
        10.0,
        Some(90.0),
    );
    assert_eq!(f.at.y, 96.0);
}

#[test]
fn dragging_turns_it_and_it_never_looks_past_straight_down() {
    let mut f = fly();
    f.turn(40.0, 1000.0);
    assert_eq!(f.heading, 350.0);
    assert_eq!(f.tilt, -89.0);
}

#[test]
fn looking_at_a_spot_puts_it_ahead_at_the_distance_asked_and_looks_down_on_it() {
    let mut fly = Fly::over([0.0, 0.0, 1000.0, 1000.0], Some(0.0));
    fly.tilt = 10.0;
    let target = Vec3::new(200.0, 30.0, 700.0);
    fly.look_at(target, 300.0);
    assert!(fly.tilt < 0.0, "looks down");
    assert!((fly.at.distance(target) - 300.0).abs() < 0.01);
    let ahead = (target - fly.at).normalize();
    assert!(ahead.dot(fly.camera(1.0).forward()) > 0.999, "straight ahead");
}

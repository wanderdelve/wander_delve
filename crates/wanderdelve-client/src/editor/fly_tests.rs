use glam::Vec3;

use wanderdelve_edit::terrain::Terrain;

use super::fly::{Fly, Moving, Room};

fn fly() -> Fly {
    Fly::at(Vec3::new(0.0, 100.0, 0.0), 0.0, 0.0)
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

/// Ground at 50 ft from x = 0, over a tunnel along z = 0 from there to x = 100, 0 to 20 ft up and
/// 20 ft wide, and level at 0 ft west of it.
#[derive(Clone, Copy)]
struct Hill;

impl Room for Hill {
    fn ground(&self, x: f32, _z: f32) -> Option<f32> {
        Some(if x < 0.0 { 0.0 } else { 50.0 })
    }

    fn air(&self, x: f32, z: f32) -> Vec<[f32; 2]> {
        let inside = (0.0..=100.0).contains(&x) && z.abs() <= 10.0;
        inside.then_some([0.0, 20.0]).into_iter().collect()
    }
}

#[test]
fn it_flies_into_a_cave_by_its_mouth_and_stays_in_its_air() {
    let east = Fly::at(Vec3::new(-20.0, 8.0, 0.0), 90.0, 0.0);
    let go = |f: &mut Fly, moving: Moving, frames: usize| {
        for _ in 0..frames {
            f.fly(moving, 1.0 / 60.0, Hill);
        }
    };
    let ahead = Moving {
        forward: 1.0,
        ..Moving::default()
    };
    let mut f = east;
    go(&mut f, ahead, 60);
    assert!(f.in_cave(Hill) && f.at.x > 5.0 && f.at.y == 8.0, "{:?}", f.at);
    let up = Moving {
        up: 1.0,
        ..Moving::default()
    };
    go(&mut f, up, 120);
    assert_eq!(f.at.y, 18.5, "under its roof");
    go(&mut f, Moving { up: -1.0, ..up }, 120);
    assert_eq!(f.at.y, 1.5, "over its floor");
    go(&mut f, ahead, 600);
    assert!((99.0..=100.0).contains(&f.at.x), "its end stops it: {:?}", f.at);
    let back = Moving {
        forward: -1.0,
        right: 1.0,
        ..Moving::default()
    };
    go(&mut f, back, 600);
    assert!(
        f.at.x < 0.0 && f.at.y >= 6.0,
        "sliding along its wall, and out: {:?}",
        f.at
    );

    // Over the hill, it doesn't sink into the cave.
    let mut f = Fly::at(Vec3::new(50.0, 60.0, 0.0), east.heading, east.tilt);
    go(&mut f, Moving { up: -1.0, ..up }, 120);
    assert_eq!(f.at.y, 56.0);
}

/// Flies `f` straight up or down for a second from `clock` on, its key tapped `taps` times first
/// and then held.
fn hold(f: &mut Fly, clock: &mut f64, up: bool, taps: usize) {
    for k in 0..taps {
        f.tap(up, *clock + k as f64 * 0.2);
    }
    *clock += 10.0;
    for _ in 0..60 {
        let up = if up { 1.0 } else { -1.0 };
        f.fly(
            Moving {
                up,
                ..Moving::default()
            },
            1.0 / 60.0,
            Hill,
        );
    }
    f.let_go();
}

#[test]
fn tapped_twice_it_goes_through_the_ground_and_flies_anywhere_in_the_rock() {
    let mut clock = 0.0;
    let over = Fly::at(Vec3::new(50.0, 56.0, 40.0), 0.0, 0.0);
    let mut f = over;
    hold(&mut f, &mut clock, false, 1);
    assert_eq!(f.at.y, 56.0, "once, the ground stops it");
    let mut slow = over;
    slow.tap(false, 0.0);
    slow.tap(false, 1.0);
    hold(&mut slow, &mut clock, false, 0);
    assert_eq!(slow.at.y, 56.0, "two taps apart aren't one after the other");

    hold(&mut f, &mut clock, false, 2);
    assert!(f.at.y < 45.0 && f.in_rock(Hill) && !f.in_cave(Hill), "{:?}", f.at);
    // Anywhere, without tapping again.
    let deep = f.at.y;
    hold(&mut f, &mut clock, false, 1);
    assert!(f.at.y < deep - 5.0 && f.in_rock(Hill));
    // Up out of the ground, which stops it again after.
    for _ in 0..4 {
        hold(&mut f, &mut clock, true, 1);
    }
    assert!(f.at.y > 56.0 && !f.in_rock(Hill), "{:?}", f.at);
    for _ in 0..5 {
        hold(&mut f, &mut clock, false, 1);
    }
    assert_eq!(f.at.y, 56.0);
}

#[test]
fn tapped_twice_it_goes_through_a_caves_roof_and_a_cave_it_comes_to_keeps_it() {
    let mut clock = 0.0;
    let mut f = Fly::at(Vec3::new(50.0, 10.0, 0.0), 0.0, 0.0);
    hold(&mut f, &mut clock, true, 1);
    assert_eq!(f.at.y, 18.5, "once, its roof stops it");
    for now in [clock, clock + 0.1] {
        f.tap(true, now);
    }
    let up = Moving {
        up: 1.0,
        ..Moving::default()
    };
    (0..20).for_each(|_| f.fly(up, 1.0 / 60.0, Hill));
    f.let_go();
    assert!(f.in_rock(Hill) && f.at.y > 20.0, "{:?}", f.at);
    for _ in 0..4 {
        hold(&mut f, &mut clock, false, 1);
    }
    assert!(f.in_cave(Hill));
    assert_eq!(f.at.y, 1.5, "back in the cave, its floor stops it");
}

#[test]
fn ground_raised_over_it_isnt_rock_its_gone_into() {
    let f = Fly::at(Vec3::new(50.0, 40.0, 40.0), 0.0, 0.0);
    assert!(!f.in_rock(Hill));
}

#[test]
fn its_in_the_water_under_its_surface_and_in_the_rock_only_if_it_went_there() {
    use wanderdelve_render::Within;
    use wanderdelve_source::land::{Chunk, Ground};
    let mut ground = Ground::default();
    ground.insert(0, 0, Chunk::flat(40));
    let terrain = Terrain::new(ground);
    let within = |y: f32| Fly::at(Vec3::new(20.0, y, 20.0), 0.0, 0.0).within(&terrain);
    assert_eq!(within(16.0), Within::Air, "dry");
    terrain.edit(|g| {
        let (kind, level, wet) = (2, 120, u64::MAX);
        g.set_water(0, 0, wanderdelve_source::grid::Water { kind, level, wet });
        vec![(0, 0)]
    });
    assert_eq!(within(16.0), Within::Water);
    assert_eq!(within(31.0), Within::Air, "over its surface");
    assert_eq!(within(5.0), Within::Air, "under its bed, where it didn't go");
    let mut f = Fly::at(Vec3::new(20.0, 16.0, 20.0), 0.0, 0.0);
    f.tap(false, 0.0);
    f.tap(false, 0.1);
    for _ in 0..60 {
        f.fly(
            Moving {
                up: -1.0,
                ..Moving::default()
            },
            1.0 / 60.0,
            &terrain,
        );
    }
    assert_eq!(f.within(&terrain), Within::Rock);
}

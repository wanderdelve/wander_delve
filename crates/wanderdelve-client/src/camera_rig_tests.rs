use wanderdelve_ground::Sample;

use crate::camera_rig::{
    DISTANCE_FT, Drag, FIRST_PERSON_FT, MAX_FT, MIN_FT, PITCH, Rig, eye_of, follow_step, reach_step,
    swim_pitch,
};
use crate::walker::{WalkGround, Walker};

/// Ground of a height at each point, and a wall along z = `wall`.
struct Land {
    height: fn(f64, f64) -> f64,
    wall: Option<f64>,
}

impl WalkGround for Land {
    fn sample(&self, x: f64, z: f64) -> Option<Sample> {
        Some(Sample {
            ground: (self.height)(x, z),
            water: f64::NAN,
            ..Default::default()
        })
    }

    fn blocks(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        self.wall.is_some_and(|w| (a[2] < w) != (b[2] < w))
    }
}

const FLAT: Land = Land {
    height: |_, _| 0.0,
    wall: None,
};

#[test]
fn swings_back_as_the_old_client_does() {
    let mut s = (1.0, 0.0);
    for _ in 0..30 {
        s = follow_step(s.0, s.1, 1.0 / 60.0);
    }
    assert!((s.0 - 0.22228768812336086).abs() < 1e-12);
    assert!((s.1 + 0.9409002671888288).abs() < 1e-12);
    assert!((swim_pitch(0.9) - std::f64::consts::FRAC_PI_4).abs() < 1e-12);
    assert!((swim_pitch(-0.5) + 1.3744467859455345).abs() < 1e-12);
    assert_eq!(swim_pitch(0.4), 0.0);
}

#[test]
fn comes_in_at_once_and_goes_out_after_a_moment() {
    assert_eq!(reach_step(20.0, 5.0, 0.0, 0.016), 5.0);
    assert_eq!(reach_step(5.0, 20.0, 0.1, 0.016), 5.0);
    let out = reach_step(5.0, 20.0, 0.5, 0.016);
    assert!(out > 5.0 && out < 20.0);
}

#[test]
fn looks_at_you_from_behind_and_above() {
    let walker = Walker::new([0.0; 3], 0.0, &FLAT);
    let mut rig = Rig::default();
    let camera = rig.place(0.0, &walker, eye_of(6.0), &FLAT, 1.5);
    let up = 5.5 + DISTANCE_FT * PITCH.sin();
    assert!((camera.at.y as f64 - up).abs() < 1e-4, "{camera:?}");
    assert!((camera.at.z as f64 + DISTANCE_FT * PITCH.cos()).abs() < 1e-4);
    assert_eq!(camera.heading, 0.0);
    assert!((camera.tilt as f64 + PITCH.to_degrees()).abs() < 1e-4);
    // Looking back, it's in front.
    rig.look_back = true;
    let camera = rig.place(0.0, &walker, 5.5, &FLAT, 1.5);
    assert!(camera.at.z > 0.0);
}

#[test]
fn stops_short_of_a_ridge_and_a_wall_behind_you() {
    // A ridge 30 ft high behind you, from z = -8 to -12.
    let hill = Land {
        height: |_, z| if (-12.0..-8.0).contains(&z) { 30.0 } else { 0.0 },
        wall: None,
    };
    let walker = Walker::new([0.0; 3], 0.0, &hill);
    let camera = Rig::default().place(0.0, &walker, 5.5, &hill, 1.5);
    // At most onto its near edge.
    assert!(camera.at.z > -9.0, "{camera:?}");
    let wall = Land {
        height: |_, _| 0.0,
        wall: Some(-6.0),
    };
    let camera = Rig::default().place(0.0, &walker, 5.5, &wall, 1.5);
    assert!(camera.at.z > -6.0, "{camera:?}");
}

#[test]
fn drags_swing_it_or_turn_you_and_the_wheel_zooms() {
    let mut walker = Walker::new([0.0; 3], 0.0, &FLAT);
    let mut rig = Rig::default();
    rig.drag(100.0, 0.0, Drag::Swing, &mut walker);
    assert!(rig.swung < 0.0);
    assert_eq!(walker.yaw, 0.0);
    rig.drag(100.0, 50.0, Drag::Turn, &mut walker);
    assert!(walker.yaw < 0.0);
    assert_eq!(rig.swung, 0.0);
    assert!(rig.pitch > PITCH);
    rig.zoom(100_000.0);
    assert_eq!(rig.distance, MAX_FT);
    rig.zoom(-100_000.0);
    assert_eq!(rig.distance, MIN_FT);
}

#[test]
fn spreading_two_fingers_brings_it_in_as_far_as_they_spread() {
    let mut rig = Rig::default();
    rig.distance = 20.0;
    rig.pinch(100.0, 200.0);
    assert!((rig.distance - 10.0).abs() < 1e-9, "{}", rig.distance);
    rig.pinch(200.0, 100.0);
    assert!((rig.distance - 20.0).abs() < 1e-9, "{}", rig.distance);
    rig.pinch(0.0, 100.0);
    assert!((rig.distance - 20.0).abs() < 1e-9);
}

#[test]
fn zoomed_out_in_the_open_it_goes_out_at_once() {
    let walker = Walker::new([0.0; 3], 0.0, &FLAT);
    let mut rig = Rig::default();
    let away = |rig: &mut Rig| -rig.place(0.016, &walker, 5.5, &FLAT, 1.5).at.z as f64;
    let near = away(&mut rig);
    rig.zoom(500.0);
    let far = away(&mut rig);
    assert!((far / near - 0.5f64.exp()).abs() < 1e-3, "{near} then {far}");
}

#[test]
fn zoomed_out_against_a_wall_it_waits_a_moment_clear() {
    let walker = Walker::new([0.0; 3], 0.0, &FLAT);
    let wall = Land {
        height: |_, _| 0.0,
        wall: Some(-6.0),
    };
    let mut rig = Rig::default();
    let pushed = -rig.place(0.016, &walker, 5.5, &wall, 1.5).at.z as f64;
    rig.zoom(500.0);
    // The wall's gone, but it was pushed in, so it holds a moment.
    let held = -rig.place(0.016, &walker, 5.5, &FLAT, 1.5).at.z as f64;
    assert!((held - pushed).abs() < 1e-4, "{pushed} then {held}");
}

#[test]
fn a_swung_camera_drifts_back_as_soon_as_you_move() {
    let walker = Walker::new([0.0; 3], 0.0, &FLAT);
    let mut rig = Rig::default();
    rig.swung = 1.0;
    rig.follow(1.0 / 60.0, false);
    assert_eq!(rig.swung, 1.0, "not while you stand");
    rig.follow(1.0 / 60.0, true);
    assert!(rig.swung < 1.0, "from the first step");
    for _ in 0..120 {
        rig.follow(1.0 / 60.0, true);
    }
    assert!(rig.swung.abs() < 0.05, "{}", rig.swung);
    let _ = walker;
}

#[test]
fn pushed_in_to_your_head_it_sees_from_your_eyes_till_theres_room() {
    let walker = Walker::new([0.0; 3], 0.0, &FLAT);
    let flush = Land {
        height: |_, _| 0.0,
        wall: Some(-0.5),
    };
    let mut rig = Rig::default();
    assert!(!rig.first_person());
    let camera = rig.place(0.016, &walker, 5.5, &flush, 1.5);
    assert!(rig.first_person());
    assert_eq!([camera.at.x, camera.at.y, camera.at.z], [0.0, 5.5, 0.0]);

    // Zoomed all the way in, with room, it stays behind you.
    let mut zoomed = Rig::default();
    zoomed.zoom(-100_000.0);
    zoomed.place(0.016, &walker, 5.5, &FLAT, 1.5);
    assert!(MIN_FT > FIRST_PERSON_FT && !zoomed.first_person());

    // Once there's room, it eases back out behind you.
    for _ in 0..120 {
        rig.place(0.016, &walker, 5.5, &FLAT, 1.5);
    }
    assert!(!rig.first_person());
}

#[test]
fn it_keeps_as_far_from_a_wall_beside_it_as_the_corners_of_its_view() {
    // You stand half a foot from a wall along z = 0.5, the camera looking along it.
    let beside = Land {
        height: |_, _| 0.0,
        wall: Some(0.5),
    };
    let walker = Walker::new([0.0; 3], -std::f64::consts::FRAC_PI_2, &beside);
    let aspect = 2.2;
    let camera = Rig::default().place(0.0, &walker, 5.5, &beside, aspect);
    let ball = crate::camera_rig::ball_ft(aspect);
    assert!(ball > 0.8, "a wide phone's view reaches {ball} ft out");
    assert!(
        0.5 - camera.at.z as f64 >= ball - 1e-3,
        "it's {} ft from the wall: {camera:?}",
        0.5 - camera.at.z
    );
    assert!(camera.at.x > 15.0, "it's still behind you: {camera:?}");
}

#[test]
fn it_stops_as_far_short_of_a_wall_it_meets_aslant_as_the_corners_of_its_view() {
    // A wall across behind you, the camera swung to meet it aslant.
    let wall = Land {
        height: |_, _| 0.0,
        wall: Some(-6.0),
    };
    let walker = Walker::new([0.0; 3], 0.0, &FLAT);
    let mut rig = Rig::default();
    rig.swung = 1.2;
    let aspect = 2.2;
    let camera = rig.place(0.0, &walker, 5.5, &wall, aspect);
    let ball = crate::camera_rig::ball_ft(aspect);
    assert!(
        camera.at.z as f64 + 6.0 >= ball - 1e-3,
        "it's {} ft from the wall: {camera:?}",
        camera.at.z + 6.0
    );
}

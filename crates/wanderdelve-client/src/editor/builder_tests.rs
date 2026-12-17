use glam::Vec3;
use wanderdelve_ground::Sample;

use super::builder::{BuildGround, Builder, Go, Keys};
use super::fly::Fly;
use crate::camera_rig::Drag;
use crate::walker::{RUN_FT, WalkGround};

const DT: f64 = 1.0 / 60.0;
const CEILING: f64 = 4000.0;
/// How far the eyes are over the feet.
const EYE: f64 = 5.5;

/// Ground at 50 ft from x = 0, over a tunnel along z = 0 from there to x = 100, 0 to 20 ft up and
/// 20 ft wide, and level at 0 ft west of it. A slab lies 30 ft over the ground round x -200, 1 ft
/// thick and 40 ft across, and a wall 30 ft tall runs along x -300.
struct Hill;

impl Hill {
    fn inside(x: f64, z: f64) -> bool {
        (0.0..=100.0).contains(&x) && z.abs() <= 10.0
    }

    fn land(x: f64) -> f64 {
        if x < 0.0 { 0.0 } else { 50.0 }
    }

    fn slab(x: f64) -> bool {
        (x + 200.0).abs() <= 20.0
    }
}

impl WalkGround for Hill {
    fn sample(&self, x: f64, z: f64) -> Option<Sample> {
        let inside = Hill::inside(x, z);
        Some(Sample {
            ground: Hill::land(x),
            water: f64::NAN,
            floors: inside.then_some(0.0).into_iter().collect(),
            floor_slopes: inside.then_some(0.0).into_iter().collect(),
            footholds: Hill::slab(x).then_some(30.0).into_iter().collect(),
            ..Sample::default()
        })
    }

    fn blocks(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        let head = |p: [f64; 3]| [p[0], p[1] + 5.0, p[2]];
        let into_rock = !self.buried(head(a)) && self.buried(head(b));
        let wall = (a[0] > -300.0) != (b[0] > -300.0) && a[1].min(b[1]) < 30.0;
        let (low, high) = (a[1].min(b[1]), a[1].max(b[1]) + 5.0);
        let slab = Hill::slab(b[0]) && a[1] + 5.0 < 29.0 && low < 30.0 && high > 29.0;
        into_rock || wall || slab
    }
}

impl BuildGround for Hill {
    fn buried(&self, [x, y, z]: [f64; 3]) -> bool {
        y < Hill::land(x) && !(Hill::inside(x, z) && (0.0..20.0).contains(&y))
    }

    fn roof(&self, [x, y, z]: [f64; 3]) -> Option<f64> {
        (Hill::inside(x, z) && (0.0..20.0).contains(&y)).then_some(20.0)
    }
}

/// You, with a clock.
struct Test {
    you: Builder,
    fly: Fly,
    now: f64,
}

impl Test {
    /// With your eyes at `at`, looking along `heading` from over your shoulder, level.
    fn at(at: [f32; 3], heading: f32) -> Test {
        let mut fly = Fly::at(Vec3::from_array(at), heading, -20.0);
        fly.at -= fly.camera(1.0).forward() * 22.0;
        Test {
            you: Builder::at(&fly, &Hill),
            fly,
            now: 0.0,
        }
    }

    fn feet(&self) -> [f64; 3] {
        self.you.walker.at
    }

    fn step(&mut self, keys: &Keys, frames: usize) {
        for _ in 0..frames {
            self.you.step(DT, keys, &Hill, CEILING, &mut self.fly);
            self.now += DT;
        }
    }

    /// Holds `go` for `frames` frames, pressed `taps` times first.
    fn hold(&mut self, go: Go, taps: usize, frames: usize) {
        self.now += 10.0;
        for k in 0..taps {
            self.you.tap(go, self.now + k as f64 * 0.2, &Hill);
        }
        self.step(&held(go), frames);
        self.step(&Keys::default(), 1);
    }
}

fn held(go: Go) -> Keys {
    let mut keys = Keys::default();
    keys.going[go as usize] = true;
    keys
}

#[test]
fn you_come_to_where_the_camera_looks_over_your_shoulder_and_it_stays_till_you_move() {
    let t = Test::at([-100.0, 100.0, 0.0], 90.0);
    let [x, y, z] = t.feet();
    assert!(t.you.flying && (x + 100.0).abs() < 0.01 && (y - 94.5).abs() < 0.01 && z.abs() < 0.01);

    // Near the ground you stand on it, and it doesn't move the camera.
    let mut t = Test::at([-100.0, 5.6, 0.0], 90.0);
    let before = t.fly;
    assert!(!t.you.flying && t.feet()[1] == 0.0);
    t.step(&Keys::default(), 10);
    assert_eq!(t.fly, before);
    // Put somewhere else, you go along.
    t.fly.at.x -= 60.0;
    t.step(&Keys::default(), 1);
    assert!((t.feet()[0] + 160.0).abs() < 0.01, "{:?}", t.feet());

    // Looking down from just over the ground, you're no further off than that.
    let low = Fly::at(Vec3::new(-100.0, 6.0, 0.0), 0.0, -89.0);
    let you = Builder::at(&low, &Hill);
    assert!(!you.flying && you.walker.at[1] == 0.0);
}

#[test]
fn on_the_ground_you_run_as_in_play_and_three_times_as_fast_tapped_twice() {
    let mut t = Test::at([-150.0, 5.5, 0.0], 270.0);
    t.hold(Go::Ahead, 1, 60);
    let ran = -150.0 - t.feet()[0];
    assert!((ran - RUN_FT).abs() < 0.5, "{ran}");
    let mut t = Test::at([-100.0, 5.5, 0.0], 0.0);
    t.hold(Go::Left, 2, 60);
    let [x, y, _] = t.feet();
    assert!((x + 100.0 - 3.0 * RUN_FT).abs() < 1.0 && y == 0.0, "{x}");
    // Let go, it's as fast as before.
    let z = t.feet()[2];
    t.hold(Go::Ahead, 1, 60);
    assert!((t.feet()[2] - z - RUN_FT).abs() < 0.5);
    // Faster doesn't go through the wall.
    let mut t = Test::at([-280.0, 5.5, 0.0], 270.0);
    t.hold(Go::Ahead, 2, 120);
    assert!(t.feet()[0] > -300.0, "{:?}", t.feet());
}

#[test]
fn keys_turn_you_and_the_camera_with_you() {
    let mut t = Test::at([-100.0, 100.0, 0.0], 90.0);
    let keys = Keys {
        turn_left: true,
        ..Keys::default()
    };
    t.step(&keys, 10);
    let turned = t.you.walker.yaw.to_degrees() as f32;
    assert!(turned > 100.0 && (t.fly.heading - turned).abs() < 0.1, "{turned}");
    let mut t = Test::at([-100.0, 5.5, 0.0], 90.0);
    t.step(&keys, 10);
    assert!(t.fly.heading > 100.0);
}

#[test]
fn space_takes_off_f_comes_down_and_the_ground_lands_you() {
    let mut t = Test::at([-100.0, 5.5, 0.0], 0.0);
    t.hold(Go::Up, 1, 60);
    let high = t.feet()[1];
    assert!(t.you.flying && high > 35.0, "{high}");
    t.step(&Keys::default(), 60);
    assert_eq!(t.feet()[1], high, "you stay up");
    t.hold(Go::Down, 1, 300);
    assert!(!t.you.flying && t.feet()[1] == 0.0);
    // A tap let go at once still takes off.
    t.hold(Go::Up, 1, 0);
    assert!(t.you.flying);
    // However long it's held, you stop where you see the whole Land.
    t.hold(Go::Up, 2, 1200);
    assert_eq!(t.feet()[1], CEILING);
}

#[test]
fn flying_is_faster_higher_and_ahead_is_the_way_you_look() {
    assert!(Builder::speed(1000.0) > Builder::speed(100.0));
    assert_eq!(Builder::speed(0.0), Builder::speed(1.0), "it keeps a least speed");
    // Looking over your shoulder as it rests, it's level.
    let mut t = Test::at([-200.0, 205.5, 0.0], 0.0);
    t.hold(Go::Ahead, 1, 10);
    assert!(
        (t.feet()[1] - 200.0).abs() < 1e-3 && t.feet()[2] > 40.0,
        "{:?}",
        t.feet()
    );
    // Turned to look down with the right button, it goes down, and back goes up.
    t.you.drag(0.0, 120.0, Drag::Turn);
    t.hold(Go::Ahead, 1, 10);
    let down = t.feet()[1];
    assert!(down < 195.0, "{down}");
    t.hold(Go::Back, 1, 10);
    assert!(t.feet()[1] > down);
    // Up and down are straight up and down however you look.
    let [x, _, z] = t.feet();
    t.hold(Go::Up, 1, 10);
    assert_eq!([x, z], [t.feet()[0], t.feet()[2]]);
}

#[test]
fn swinging_the_camera_round_doesnt_change_the_way_youre_going() {
    let mut t = Test::at([-100.0, 305.5, 0.0], 0.0);
    t.you.rig.dragging = Some(Drag::Swing);
    t.step(&held(Go::Ahead), 5);
    t.you.drag(200.0, 150.0, Drag::Swing);
    let before = t.feet();
    t.step(&held(Go::Ahead), 10);
    let after = t.feet();
    assert!((after[0] - before[0]).abs() < 1e-6 && after[1] == before[1] && after[2] > before[2]);
    assert!(t.fly.heading > 200.0, "it looks round: {}", t.fly.heading);
    // Let go, it comes back behind you as you go.
    t.you.rig.dragging = None;
    t.step(&held(Go::Ahead), 120);
    let off = t.fly.heading.min(360.0 - t.fly.heading);
    assert!(off < 1.0, "{off}");
}

#[test]
fn flying_stops_at_walls_slabs_and_roofs_till_up_or_down_is_tapped_twice() {
    let mut t = Test::at([-280.0, 15.5, 0.0], 270.0);
    t.hold(Go::Ahead, 2, 120);
    assert!(t.feet()[0] > -300.0, "the wall stops you: {:?}", t.feet());

    let mut t = Test::at([-200.0, 15.5, 0.0], 0.0);
    t.hold(Go::Up, 1, 120);
    let under = t.feet()[1];
    assert!((23.0..24.5).contains(&under), "the slab's overhead: {under}");
    t.hold(Go::Up, 2, 30);
    assert!(t.feet()[1] > 30.0, "through it");
    t.hold(Go::Down, 1, 300);
    assert!(!t.you.flying && t.feet()[1] == 30.0, "on top of it");
    t.hold(Go::Down, 2, 10);
    assert!(t.feet()[1] < 29.0, "and down through it: {:?}", t.feet());
}

#[test]
fn you_go_into_a_cave_by_its_mouth_and_stay_in_its_air() {
    let mut t = Test::at([-20.0, 13.5, 0.0], 90.0);
    t.hold(Go::Ahead, 1, 60);
    let [x, y, _] = t.feet();
    assert!(x > 5.0 && (y - 8.0).abs() < 1e-3, "{:?}", t.feet());
    t.hold(Go::Up, 1, 120);
    assert!(
        (13.5..15.0).contains(&t.feet()[1]),
        "under its roof: {:?}",
        t.feet()
    );
    t.hold(Go::Ahead, 1, 600);
    assert!((95.0..=100.0).contains(&t.feet()[0]), "its end: {:?}", t.feet());
    t.hold(Go::Down, 1, 120);
    assert!(!t.you.flying && t.feet()[1] == 0.0, "its floor: {:?}", t.feet());
    // Over the hill, you don't sink into it.
    let mut t = Test::at([50.0, 70.0, 0.0], 90.0);
    t.hold(Go::Down, 1, 120);
    assert_eq!(t.feet()[1], 50.0);
}

#[test]
fn tapped_twice_down_goes_into_the_rock_anywhere_till_a_cave_or_the_open_air() {
    // Standing, two taps apart aren't one after the other.
    let mut t = Test::at([50.0, 55.5, 40.0], 90.0);
    t.hold(Go::Down, 1, 30);
    t.hold(Go::Down, 1, 30);
    assert_eq!(t.feet()[1], 50.0);
    t.hold(Go::Down, 2, 30);
    let deep = t.feet()[1];
    assert!(deep < 35.0 && t.you.in_rock() && t.fly.through, "{deep}");
    // Anywhere, without tapping again.
    t.hold(Go::Down, 1, 10);
    assert!(t.feet()[1] < deep - 5.0 && t.you.in_rock());
    t.hold(Go::Ahead, 1, 10);
    assert!(t.feet()[0] > 55.0 && t.you.in_rock());
    t.hold(Go::Up, 1, 200);
    assert!(t.feet()[1] > 50.0 && !t.you.in_rock(), "{:?}", t.feet());
    t.hold(Go::Down, 1, 300);
    assert_eq!(t.feet()[1], 50.0, "the ground stops you again");

    // However long it's held, you don't get lost down there.
    t.hold(Go::Down, 2, 1200);
    assert!((-951.0..-949.0).contains(&t.feet()[1]), "{:?}", t.feet());

    // Down over a cave, it keeps you, and you stand in it.
    let mut t = Test::at([50.0, 55.5, 0.0], 90.0);
    t.hold(Go::Down, 2, 300);
    assert!(
        !t.you.in_rock() && !t.you.flying && t.feet()[1] == 0.0,
        "{:?}",
        t.feet()
    );
    // And up through its roof and out of the hill in one go.
    t.hold(Go::Up, 2, 200);
    assert!(t.feet()[1] > 100.0 && !t.you.in_rock());
}

#[test]
fn the_wheel_zooms_out_over_the_land_and_in_to_your_own_eyes() {
    let mut t = Test::at([-100.0, 5.5, 0.0], 0.0);
    t.you.zoom(-100_000.0);
    t.you.zoom(-10.0);
    t.step(&Keys::default(), 2);
    assert!(t.you.rig.first_person());
    assert!((f64::from(t.fly.at.y) - EYE).abs() < 0.01, "{:?}", t.fly.at);
    t.you.zoom(100.0);
    t.step(&Keys::default(), 1);
    assert!(!t.you.rig.first_person());
    let mut t = Test::at([-100.0, 305.5, 0.0], 0.0);
    t.you.zoom(100_000.0);
    t.step(&Keys::default(), 2);
    assert!(t.fly.at.y > 500.0, "{:?}", t.fly.at);
    t.you.drag(0.0, 100_000.0, Drag::Swing);
    t.step(&Keys::default(), 1);
    assert!(t.fly.tilt < -88.0, "straight down: {}", t.fly.tilt);
}

/// The same with the tunnel filled in, and the level ground raised to 50 ft.
struct Raised;

impl WalkGround for Raised {
    fn sample(&self, _x: f64, _z: f64) -> Option<Sample> {
        Some(Sample {
            ground: 50.0,
            water: f64::NAN,
            ..Sample::default()
        })
    }

    fn blocks(&self, _a: [f64; 3], _b: [f64; 3]) -> bool {
        false
    }
}

impl BuildGround for Raised {
    fn buried(&self, at: [f64; 3]) -> bool {
        at[1] < 50.0
    }

    fn roof(&self, _at: [f64; 3]) -> Option<f64> {
        None
    }
}

#[test]
fn ground_raised_over_you_lifts_you_and_a_cave_filled_in_round_you_lets_you_out() {
    let mut t = Test::at([-100.0, 15.5, 0.0], 0.0);
    t.you.step(DT, &Keys::default(), &Raised, CEILING, &mut t.fly);
    assert_eq!(t.feet()[1], 50.0);

    let mut t = Test::at([50.0, 8.0, 0.0], 90.0);
    t.step(&held(Go::Ahead), 2);
    t.you.step(DT, &Keys::default(), &Raised, CEILING, &mut t.fly);
    assert!(t.you.in_rock() && t.feet()[1] < 10.0, "{:?}", t.feet());
    for _ in 0..200 {
        t.you.step(DT, &held(Go::Up), &Raised, CEILING, &mut t.fly);
    }
    assert!(!t.you.in_rock() && t.feet()[1] > 50.0);
}

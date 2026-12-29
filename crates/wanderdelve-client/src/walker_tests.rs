use wanderdelve_ground::{SWIM_DEPTH, Sample, max_climb};

use crate::walker::{
    BACK_FT, Controls, GRAVITY, Gait, JUMP_FT, RUN_FT, TURN_RATE, WALK_FT, WalkGround, Walker,
};

/// Ground made of a height and water level at each point, and a wall along x = `wall`.
struct Land {
    height: fn(f64, f64) -> f64,
    water: f64,
    wall: Option<f64>,
}

impl Land {
    fn flat() -> Land {
        Land {
            height: |_, _| 0.0,
            water: f64::NAN,
            wall: None,
        }
    }
}

impl WalkGround for Land {
    fn sample(&self, x: f64, z: f64) -> Option<Sample> {
        let h = self.height;
        let d = 0.25;
        let steep = ((h(x + d, z) - h(x - d, z)).hypot(h(x, z + d) - h(x, z - d))) / (2.0 * d);
        Some(Sample {
            ground: h(x, z),
            steep,
            water: self.water,
            ..Default::default()
        })
    }

    fn blocks(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        self.wall.is_some_and(|w| (a[0] < w) != (b[0] < w))
    }
}

const DT: f64 = 1.0 / 60.0;

fn run(walker: &mut Walker, seconds: f64, controls: Controls, land: &dyn WalkGround) {
    for _ in 0..(seconds / DT).round() as usize {
        walker.step(DT, &controls, land);
    }
}

fn held(f: impl FnOnce(&mut Controls)) -> Controls {
    let mut c = Controls::default();
    f(&mut c);
    c
}

#[test]
fn runs_walks_and_backs_up_at_their_speeds() {
    let land = Land::flat();
    let mut w = Walker::new([0.0, 0.0, 0.0], 0.0, &land);
    run(&mut w, 1.0, held(|c| c.forward = true), &land);
    assert!((w.at[2] - RUN_FT).abs() < 0.01, "{:?}", w.at);
    assert_eq!(w.motion.speed, RUN_FT);
    run(&mut w, 1.0, held(|c| c.back = true), &land);
    assert!((w.at[2] - (RUN_FT - BACK_FT)).abs() < 0.01, "{:?}", w.at);
    w.toggle_gait();
    assert_eq!(w.gait, Gait::Walk);
    let z = w.at[2];
    run(&mut w, 1.0, held(|c| c.forward = true), &land);
    assert!((w.at[2] - z - WALK_FT).abs() < 0.01);
    // Strafing left at yaw 0 goes toward +x.
    w.toggle_gait();
    run(&mut w, 1.0, held(|c| c.strafe_left = true), &land);
    assert!((w.at[0] - RUN_FT).abs() < 0.01);
}

#[test]
fn turns_at_its_rate_and_says_so() {
    let land = Land::flat();
    let mut w = Walker::new([0.0; 3], 0.0, &land);
    run(&mut w, 0.5, held(|c| c.turn_left = true), &land);
    assert!((w.yaw - TURN_RATE * 0.5).abs() < 1e-9);
    assert_eq!(w.motion.turn, 1);
    run(&mut w, 0.1, Controls::default(), &land);
    assert_eq!(w.motion.turn, 0);
}

#[test]
fn jumps_about_five_feet_and_comes_down() {
    let land = Land::flat();
    let mut w = Walker::new([0.0; 3], 0.0, &land);
    w.step(DT, &held(|c| c.jump = true), &land);
    assert!(w.jumped_at > 0.0);
    let mut top: f64 = 0.0;
    for _ in 0..120 {
        w.step(DT, &Controls::default(), &land);
        top = top.max(w.at[1]);
    }
    let rise = JUMP_FT * JUMP_FT / (2.0 * GRAVITY);
    assert!((top - rise).abs() < 0.5, "{top}");
    assert_eq!(w.at[1], 0.0);
    assert_eq!(w.air_time, 0.0);
}

#[test]
fn autorun_runs_on_till_you_press_back_or_forward() {
    let land = Land::flat();
    let mut w = Walker::new([0.0; 3], 0.0, &land);
    w.toggle_autorun();
    run(&mut w, 1.0, Controls::default(), &land);
    assert!((w.at[2] - RUN_FT).abs() < 0.01);
    w.step(DT, &held(|c| c.forward = true), &land);
    assert!(!w.autorun);
}

#[test]
fn walks_down_a_gentle_slope_without_leaving_it() {
    let land = Land {
        height: |_, z| -0.5 * z,
        ..Land::flat()
    };
    let mut w = Walker::new([0.0; 3], 0.0, &land);
    run(&mut w, 1.0, held(|c| c.forward = true), &land);
    assert_eq!(w.air_time, 0.0);
    assert!((w.at[1] + 0.5 * w.at[2]).abs() < 1e-9);
}

#[test]
fn cant_walk_up_a_face_too_steep_and_slides_down_it() {
    // A cliff from z = 10 on, rising 3 ft a foot.
    let land = Land {
        height: |_, z| if z > 10.0 { (z - 10.0) * 3.0 } else { 0.0 },
        ..Land::flat()
    };
    assert!(3.0 > max_climb());
    let mut w = Walker::new([0.0; 3], 0.0, &land);
    run(&mut w, 2.0, held(|c| c.forward = true), &land);
    assert!(w.at[2] < 10.5, "{:?}", w.at);
    // Put on it, it slides back down.
    w.put([0.0, 15.0, 15.0], 0.0);
    run(&mut w, 0.5, Controls::default(), &land);
    assert!(w.at[2] <= 10.0, "{:?}", w.at);
    assert_eq!(w.at[1], 0.0);
}

#[test]
fn doesnt_walk_through_what_the_ground_says_is_in_the_way() {
    let land = Land {
        wall: Some(5.0),
        ..Land::flat()
    };
    // Heading half left, into the wall at x = 5: it goes on along it.
    let mut w = Walker::new([0.0; 3], std::f64::consts::FRAC_PI_4, &land);
    run(&mut w, 1.0, held(|c| c.forward = true), &land);
    assert!(w.at[0] < 5.0, "{:?}", w.at);
    assert!(w.at[2] > 10.0, "{:?}", w.at);
}

#[test]
fn swims_in_deep_water_up_and_down() {
    let land = Land {
        height: |_, _| -30.0,
        water: 0.0,
        ..Land::flat()
    };
    let mut w = Walker::new([0.0, 0.0, 0.0], 0.0, &land);
    assert_eq!(w.at[1], -SWIM_DEPTH);
    assert!(w.swimming(&land));
    run(&mut w, 1.0, held(|c| c.forward = true), &land);
    assert!(w.motion.swimming);
    assert!((w.at[2] - 14.2).abs() < 0.01, "{:?}", w.at);
    run(&mut w, 1.0, held(|c| c.down = true), &land);
    assert!(w.at[1] < -SWIM_DEPTH - 5.0, "{:?}", w.at);
    run(&mut w, 3.0, held(|c| c.jump = true), &land);
    assert_eq!(w.at[1], -SWIM_DEPTH);
}

#[test]
fn doesnt_move_when_something_holds_it() {
    let land = Land::flat();
    let mut w = Walker::new([0.0; 3], 0.0, &land);
    w.speed_share = 0.0;
    run(&mut w, 1.0, held(|c| c.forward = true), &land);
    assert_eq!(w.at, [0.0; 3]);
}

#[test]
fn sits_only_when_still_and_stands_up_to_move() {
    let land = Land::flat();
    let mut w = Walker::new([0.0; 3], 0.0, &land);
    w.toggle_sit();
    assert!(w.sitting);
    w.step(DT, &held(|c| c.forward = true), &land);
    assert!(!w.sitting);
    w.toggle_sit();
    assert!(!w.sitting, "not while moving");
}

#[test]
fn rides_a_trip_to_its_end() {
    let land = Land::flat();
    let mut w = Walker::new([0.0; 3], 0.0, &land);
    w.travel([0.0; 3], [30.0, 0.0, 0.0], 1.0, 0.5, 4.0);
    run(&mut w, 0.25, Controls::default(), &land);
    assert!((w.at[1] - 4.0).abs() < 0.1, "{:?}", w.at);
    run(&mut w, 0.5, Controls::default(), &land);
    assert_eq!(w.at[0], 30.0);
    assert!(w.trip.is_none());
}

/// A walk round the fixture world: running, turning, jumping, strafing, backing up and into its
/// rise past x = 600, too steep in places, each frame's place reported as the client reports it.
#[test]
fn the_server_takes_every_step_the_walker_makes_on_real_ground() {
    use std::sync::Arc;
    use wanderdelve_protocol::messages::Move;
    use wanderdelve_server::motion::{Motion, Report, Verdict};

    use wanderdelve_source::testing::{FIXTURE, fixture_set};
    let source = wanderdelve_world::source::Source::package(fixture_set(), FIXTURE).unwrap();
    let ground = wanderdelve_ground::Ground::of(Arc::new(source), "main");
    let start = 1_800_000_000.0;
    let mut motion = Motion::new(start);
    let mut walker = Walker::new([100.0, 100.0, 100.0], 0.8, &ground);
    let mut server_at = walker.at;
    let legs: [(f64, Controls); 9] = [
        (3.0, held(|c| c.forward = true)),
        (
            2.0,
            held(|c| {
                c.forward = true;
                c.turn_left = true;
            }),
        ),
        (
            2.0,
            held(|c| {
                c.forward = true;
                c.jump = true;
            }),
        ),
        (1.5, held(|c| c.strafe_right = true)),
        (1.5, held(|c| c.back = true)),
        (
            2.0,
            held(|c| {
                c.forward = true;
                c.turn_right = true;
            }),
        ),
        (12.0, held(|c| c.forward = true)),
        (
            3.0,
            held(|c| {
                c.forward = true;
                c.jump = true;
            }),
        ),
        (2.0, Controls::default()),
    ];
    let mut s = 0.0;
    let mut since_report = 0.0;
    let mut reports = 0;
    for (n, (seconds, controls)) in legs.iter().enumerate() {
        if n == 6 {
            // Put south of the buildings, as the server would, to head east over open ground,
            // clear of the trees and rocks there.
            walker = Walker::new([200.0, 100.0, 410.0], std::f64::consts::FRAC_PI_2, &ground);
            motion.teleported(start + s);
            server_at = walker.at;
        }
        let mut first = true;
        for _ in 0..(seconds / DT).round() as usize {
            walker.step(DT, controls, &ground);
            s += DT;
            since_report += DT;
            if !first && !walker.slid && since_report < 0.1 {
                continue;
            }
            let mv = first.then(|| Move {
                forward: walker.motion.forward,
                strafe: walker.motion.strafe,
                turn: walker.motion.turn,
                gait: "run".into(),
                swim: walker.motion.swimming,
                jump: controls.jump,
                sit: false,
                pace: 0.0,
            });
            first = false;
            since_report = 0.0;
            let report = Report {
                t: s * 1000.0 + 5000.0,
                at: walker.at,
                mv,
            };
            let (verdict, why) = motion.check(&report, server_at, start + s, Some(&ground));
            assert_eq!(verdict, Verdict::Accept, "leg {n} at {:?}: {why}", walker.at);
            server_at = walker.at;
            reports += 1;
        }
    }
    assert!(reports > 250);
    assert!(walker.at[0] > 500.0, "it got east: {:?}", walker.at);
}

#[test]
fn you_are_drawn_moving_as_your_walker_goes() {
    use wanderdelve_render::characters::cast::Way;
    let land = Land::flat();
    let mut w = Walker::new([0.0; 3], 0.0, &land);
    assert_eq!(crate::cast::your_stance(&w).speed, 0.0);
    run(&mut w, 0.5, held(|c| c.forward = true), &land);
    let stance = crate::cast::your_stance(&w);
    assert_eq!(
        (stance.way, stance.speed, stance.walking),
        (Way::Ahead, RUN_FT, false)
    );
    w.gait = Gait::Walk;
    w.dead = true;
    let stance = crate::cast::your_stance(&w);
    assert!(stance.walking && stance.dead);
}

/// A cave under ground at 50 ft, its floor at -39, flooded from -40 to `level` under a ceiling at
/// `ceiling`.
struct CavePool {
    level: f64,
    ceiling: f64,
    liquid: wanderdelve_ground::cave_pools::Liquid,
}

impl WalkGround for CavePool {
    fn sample(&self, _x: f64, _z: f64) -> Option<Sample> {
        let mut s = self.dry();
        s.footholds = wanderdelve_ground::lava_holds(&s);
        Some(s)
    }

    fn blocks(&self, _a: [f64; 3], _b: [f64; 3]) -> bool {
        false
    }
}

impl CavePool {
    fn water(level: f64, ceiling: f64) -> CavePool {
        CavePool {
            level,
            ceiling,
            liquid: wanderdelve_ground::cave_pools::Liquid::Water,
        }
    }

    fn dry(&self) -> Sample {
        Sample {
            ground: 50.0,
            water: f64::NAN,
            floors: vec![-39.0],
            floor_slopes: vec![0.0],
            pools: vec![wanderdelve_ground::cave_pools::Wet {
                bottom: -40.0,
                ceiling: self.ceiling,
                level: self.level,
                liquid: self.liquid,
                flow: None,
                pool: 0,
                light: Default::default(),
            }],
            ..Default::default()
        }
    }
}

#[test]
fn swims_in_a_caves_pool_and_under_a_sumps_rock() {
    let pool = CavePool::water(-30.0, -16.0);
    let mut w = Walker::new([0.0, -39.0, 0.0], 0.0, &pool);
    assert_eq!(w.at[1], -30.0 - SWIM_DEPTH, "it floats up to swim");
    assert!(w.swimming(&pool));
    run(&mut w, 1.0, held(|c| c.forward = true), &pool);
    assert!(w.motion.swimming);
    run(&mut w, 2.0, held(|c| c.down = true), &pool);
    assert!((w.at[1] + 39.0).abs() < 0.01, "down to the floor: {:?}", w.at);

    let sump = CavePool::water(-10.0, -30.0);
    let mut w = Walker::new([0.0, -39.0, 0.0], 0.0, &sump);
    run(&mut w, 3.0, held(|c| c.jump = true), &sump);
    assert_eq!(w.at[1], -36.0, "kept 6 ft under the rock");
    assert!(w.swimming(&sump));
}

#[test]
fn wades_through_a_caves_lava_slower_and_never_goes_under() {
    let lava = CavePool {
        liquid: wanderdelve_ground::cave_pools::Liquid::Lava,
        ..CavePool::water(-30.0, -16.0)
    };
    let mut w = Walker::new([0.0, -33.0, 0.0], 0.0, &lava);
    assert_eq!(w.at[1], -33.0, "held 3 ft into it");
    assert!(!w.swimming(&lava));
    run(&mut w, 1.0, held(|c| c.forward = true), &lava);
    assert!((w.at[2] - crate::walker::LAVA_FT).abs() < 0.5, "{:?}", w.at);
    assert_eq!(w.at[1], -33.0);
    run(&mut w, 1.0, held(|c| c.down = true), &lava);
    assert_eq!(w.at[1], -33.0, "there's no diving in it");
}

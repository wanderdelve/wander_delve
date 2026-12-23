//! pathing_test.go's tests of mobs walking and chasing (cm.walk) and of a mind giving up on a
//! detour, and water_test.go's of mobs swimming, on wanderdelve-nav's test grounds.

use std::sync::Arc;

use wanderdelve_ground::{Result, Sample};
use wanderdelve_nav::testing::{Docked, Storied, decks_world, gapped, ground_at, ramped};
use wanderdelve_nav::{NavGround, PATH_FAR_FT, RUN_FT, SWIM_FT, find_path, horizontal, stopping_at};

use crate::combat::distance;
use crate::harness::Fight;
use crate::patrol::WALK_FT;
use crate::time::{MILLISECOND, Time};
use crate::{Creature, Unit};

const M: i64 = -1;

/// A walker of no creature at `at`, on this ground (the Go tests' fakeCombat with its ground set).
fn walking_on(g: Arc<dyn NavGround>, at: [f64; 3]) -> Fight {
    let mut f = Fight::new();
    f.cm.state.grounds.insert("main".into(), g);
    f.walker(M, at);
    f
}

fn set_water(f: &mut Fight, water: &str) {
    f.cm.get_mut(M).unwrap().mob.as_mut().unwrap().creature = Some(Arc::new(Creature {
        water: water.into(),
        ..Creature::default()
    }));
}

#[test]
fn a_mob_walks_round_a_wall() {
    let mut f = walking_on(Arc::new(gapped()), [80.0, 50.0, 0.0]);
    let goal = [130.0, 50.0, 0.0];
    f.walk_for(M, goal, WALK_FT, 0.0, "walk", 600);
    assert!(horizontal(f.at(M), goal) <= 0.1, "it got to {:?}", f.at(M));
}

/// Strolls a walker toward `to` as a wanderer does, for at most `ticks` ticks, and says whether it
/// was done in them: there, or stopped.
fn stroll_for(f: &mut Fight, to: [f64; 3], ticks: usize) -> bool {
    let dt = crate::time::secs(crate::COMBAT_TICK);
    for _ in 0..ticks {
        let now = f.now();
        if f.cm.stroll(M, to, dt, now) {
            return true;
        }
        f.wait(dt);
    }
    false
}

#[test]
fn a_wanderer_walks_straight_to_its_spot_without_finding_a_way() {
    let mut f = walking_on(Arc::new(gapped()), [80.0, 50.0, 0.0]);
    let goal = [60.0, 50.0, 20.0];
    assert!(stroll_for(&mut f, goal, 600), "it got there");
    assert!(horizontal(f.at(M), goal) <= 0.01, "it's at {:?}", f.at(M));
    assert!(f.mind(M).path.is_none(), "it found no way");
    assert_eq!(f.cm.searches, 0);
}

#[test]
fn a_wanderer_stops_at_a_wall_rather_than_go_round() {
    let mut f = walking_on(Arc::new(gapped()), [80.0, 50.0, 0.0]);
    assert!(stroll_for(&mut f, [130.0, 50.0, 0.0], 600), "it stopped");
    let at = f.at(M);
    assert!(
        (95.0..100.0).contains(&at[0]) && at[2] == 0.0,
        "it stopped at {at:?}"
    );
}

#[test]
fn a_wanderer_stops_at_the_top_of_a_drop() {
    let mut f = walking_on(Arc::new(ramped()), [110.0, 80.0, 50.0]);
    assert!(stroll_for(&mut f, [70.0, 50.0, 50.0], 600), "it stopped");
    let at = f.at(M);
    assert!(at[0] >= 99.0 && at[1] == 80.0, "it stayed up top, at {at:?}");
}

#[test]
fn a_mob_chases_up_the_stairs() {
    let mut f = walking_on(Arc::new(Storied), [150.0, 50.0, -10.0]);
    let goal = [120.0, 66.0, -10.0];
    f.walk_for(M, goal, WALK_FT, 0.0, "walk", 2000);
    let at = f.at(M);
    assert!(horizontal(at, goal) <= 0.1 && at[1] == 66.0, "it got to {at:?}");
}

#[test]
fn a_mob_chases_onto_a_dock() {
    let mut f = walking_on(Arc::new(Docked), [250.0, 50.0, 60.0]);
    let goal = [370.0, 51.0, 5.0];
    for _ in 0..2000 {
        if f.walk_for(M, goal, WALK_FT, 0.0, "walk", 1) {
            break;
        }
        assert!(f.at(M)[1] >= 50.0, "it went into the water, at {:?}", f.at(M));
    }
    let at = f.at(M);
    assert!(horizontal(at, goal) <= 0.1 && at[1] == 51.0, "it got to {at:?}");
}

#[test]
fn a_mob_gives_up_when_a_jump_puts_its_target_behind_a_detour() {
    let mut f = Fight::new();
    f.walker(M, [0.0; 3]);
    f.cm.insert(Unit::new(7, wanderdelve_rules::combat::plain(100.0), 100.0));
    f.mind_mut(M).mode = "fight".into();
    let mut now = Time::unix(1000, 0);
    let from = [0.0; 3];
    let plan = |f: &mut Fight, now: Time, to: [f64; 3], path: &[[f64; 3]]| {
        let mut way = path.to_vec();
        way.push(to);
        (f.mind_mut(M).path, f.mind_mut(M).path_at) = (Some(way), now);
        f.cm.get_mut(7).unwrap().body.at = to;
        f.cm.detoured(M, 7, from, now)
    };
    assert!(
        !plan(&mut f, now, [20.0, 0.0, 0.0], &[]),
        "the first way counts as a detour"
    );
    // It blinks 60 ft away: a longer way, but no detour.
    now = now.add(500 * MILLISECOND);
    assert!(
        !plan(&mut f, now, [80.0, 0.0, 0.0], &[]),
        "running or blinking away counts as a detour"
    );
    // It jumps the creek back: the way there goes 60 ft round.
    now = now.add(500 * MILLISECOND);
    let round = [[0.0, 0.0, 30.0], [20.0, 0.0, 30.0]];
    assert!(
        plan(&mut f, now, [20.0, 0.0, 0.0], &round),
        "a 60 ft detour in half a second isn't one"
    );
    // Blinked across the creek, it's a detour the mob takes on.
    (f.mind_mut(M).chase_of, f.mind_mut(M).chase_ft) = (7, 0.0);
    now = now.add(500 * MILLISECOND);
    f.cm.get_mut(7).unwrap().relocations += 1;
    assert!(
        !plan(&mut f, now, [20.0, 0.0, 0.0], &round),
        "a blink across a gap counts as a detour"
    );
}

/// A mob chasing across a gap between decks, a short move each tick, strides it as a search does,
/// rather than dropping in a tick at a time.
#[test]
fn a_mob_chases_across_a_gap() {
    let (g, top) = decks_world(3.0);
    let mut f = walking_on(Arc::new(g), [345.0, top, 472.0]);
    let goal = [360.0, top, 472.0];
    for _ in 0..2000 {
        if f.walk_for(M, goal, WALK_FT, 0.0, "walk", 1) {
            break;
        }
        assert!(
            f.at(M)[1] >= top - 1.0,
            "it dropped into the gap, to {:?}",
            f.at(M)
        );
    }
    assert!(horizontal(f.at(M), goal) <= 0.1, "it got to {:?}", f.at(M));
}

/// A mob chasing something down in the gap between decks goes down into it, rather than striding
/// over it.
#[test]
fn a_mob_chases_down_into_a_gap() {
    let (g, top) = decks_world(3.0);
    let goal = ground_at(&g, 351.5, 472.0);
    let mut f = walking_on(Arc::new(g), [345.0, top, 472.0]);
    f.walk_for(M, goal, WALK_FT, 0.0, "walk", 2000);
    assert!(
        distance(f.at(M), goal) <= 0.1,
        "it got to {:?}, not {goal:?}",
        f.at(M)
    );
}

/// Ground made of a floor and a water surface at each place, as the Go tests' groundOf.
struct Flat(fn(f64, f64) -> (f64, f64));

impl NavGround for Flat {
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>> {
        let (ground, water) = (self.0)(x, z);
        Ok(Some(Sample {
            ground,
            water,
            water_type: if water.is_nan() { "" } else { "lake" },
            ..Sample::default()
        }))
    }
    fn enters(&self, _: [f64; 3], _: [f64; 3]) -> Result<Option<String>> {
        Ok(None)
    }
    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> Result<bool> {
        Ok(true)
    }
}

/// A lake 55 ft deep everywhere (movement_test.go's deepLake).
fn deep_lake() -> Arc<dyn NavGround> {
    Arc::new(Flat(|_, _| (0.0, 55.0)))
}

/// A lake 15 ft deep east of x = 300, with dry ground at 50 west of it (movement_test.go's lake).
fn lake() -> Arc<dyn NavGround> {
    Arc::new(Flat(
        |x, _| if x < 300.0 { (50.0, f64::NAN) } else { (40.0, 55.0) },
    ))
}

/// Walks the mob toward a place for up to `seconds`, and says whether it got there (water_test.go's
/// swimTo).
fn swim_to(f: &mut Fight, to: [f64; 3], short: f64, seconds: f64) -> bool {
    let ticks = (seconds / crate::time::secs(crate::COMBAT_TICK)) as usize;
    f.walk_for(M, to, RUN_FT, short, "run", ticks)
}

#[test]
fn a_mob_swims_down_to_you() {
    let mut f = walking_on(deep_lake(), [100.0, 50.5, 100.0]);
    assert!(
        swim_to(&mut f, [100.0, 10.0, 105.0], 4.0, 10.0),
        "it got to {:?}",
        f.at(M)
    );
    assert!(f.cm.get(M).unwrap().body.mv.swim, "it isn't swimming");
}

#[test]
fn aquatic_and_hydrophobic() {
    // One that goes in and out follows you in.
    let mut f = walking_on(lake(), [280.0, 50.0, 0.0]);
    assert!(
        swim_to(&mut f, [330.0, 50.5, 0.0], 4.0, 10.0),
        "it didn't swim out: {:?}",
        f.at(M)
    );

    // An aquatic one finds no way out after you, and stops at the water's edge.
    set_water(&mut f, "aquatic");
    let g = f.cm.ground_for(M).unwrap();
    let at = f.at(M);
    let path = find_path(g.as_ref(), at, [280.0, 50.0, 0.0], 4.0, PATH_FAR_FT);
    assert!(path.is_none(), "an aquatic mob went {path:?}");
    let end = stopping_at(g.as_ref(), at, [280.0, 50.0, 0.0], false);
    assert!(end[0] >= 300.0, "it came out to {end:?}");

    // A hydrophobic one doesn't go in.
    set_water(&mut f, "hydrophobic");
    let g = f.cm.ground_for(M).unwrap();
    let from = [280.0, 50.0, 0.0];
    let path = find_path(g.as_ref(), from, [330.0, 50.5, 0.0], 4.0, PATH_FAR_FT);
    assert!(path.is_none(), "a hydrophobic mob went {path:?}");
    let end = stopping_at(g.as_ref(), from, [330.0, 50.5, 0.0], false);
    assert!(end[0] < 300.0, "it went in to {end:?}");
}

/// An amphibious or aquatic mob swims as fast as it runs, and others slower.
#[test]
fn amphibious_swims_at_full_speed() {
    for (water, ft) in [("", SWIM_FT), ("amphibious", RUN_FT), ("aquatic", RUN_FT)] {
        let mut f = walking_on(deep_lake(), [100.0, 50.5, 100.0]);
        set_water(&mut f, water);
        let now = f.now();
        f.cm.walk(M, [300.0, 50.5, 100.0], RUN_FT, 0.0, "run", 1.0, now);
        let got = f.at(M)[0] - 100.0;
        assert!(
            (got - ft).abs() <= 0.01,
            "{water:?} swam {got} ft in a second, want {ft}"
        );
    }
}

/// Ground that says it isn't ready to find ways on till it's told it is, as ground still being made.
struct Unready {
    ground: wanderdelve_nav::testing::GroundOf,
    ready: std::sync::atomic::AtomicBool,
}

impl NavGround for Unready {
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>> {
        self.ground.at(x, z)
    }
    fn enters(&self, a: [f64; 3], b: [f64; 3]) -> Result<Option<String>> {
        self.ground.enters(a, b)
    }
    fn sees(&self, from: [f64; 3], to: [f64; 3]) -> Result<bool> {
        self.ground.sees(from, to)
    }
    fn ready(&self, _: [f64; 3], _: [f64; 3]) -> bool {
        self.ready.load(std::sync::atomic::Ordering::Relaxed)
    }
}

#[test]
fn a_mob_waits_for_ground_still_being_made_and_then_goes() {
    let g = Arc::new(Unready {
        ground: gapped(),
        ready: false.into(),
    });
    let mut f = walking_on(g.clone(), [80.0, 50.0, 0.0]);
    let goal = [130.0, 50.0, 0.0];
    f.walk_for(M, goal, WALK_FT, 0.0, "walk", 50);
    assert_eq!(f.at(M), [80.0, 50.0, 0.0], "it stood");
    g.ready.store(true, std::sync::atomic::Ordering::Relaxed);
    f.walk_for(M, goal, WALK_FT, 0.0, "walk", 600);
    assert!(horizontal(f.at(M), goal) <= 0.1, "it got to {:?}", f.at(M));
}

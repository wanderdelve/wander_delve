//! patrol_test.go's tests: a mob walking its patrol by the clock, pausing, going on unseen and
//! after a fight from where it was led away, and forgetting its offset.

use std::sync::Arc;

use wanderdelve_nav::horizontal;
use wanderdelve_world::{Patrol, Span};

use crate::harness::{Fight, class_of, frost, goblin, placing};
use crate::patrol::{Patrolling, seed_of};
use crate::time::{SECOND, Time, seconds};

const WALKER: i64 = -2;

/// A neutral goblin patrolling a triangle north of the spawn point, and a player with Frost
/// (patrol_test.go's patrolWorld and patroller).
fn patroller(r#loop: bool) -> (Fight, i64) {
    let mut f = Fight::new();
    let mut at = placing("walk", "gobl0001", [100.0, 0.0, 200.0], 1);
    at.wander = None;
    at.patrol = Some(Patrol {
        points: vec![[100.0, 200.0], [140.0, 200.0], [140.0, 240.0]],
        r#loop,
        pause: Span::default(),
    });
    f.cm.add_placed(
        WALKER,
        &at,
        Arc::new(goblin("gobl0001", "Goblin", "neutral")),
        None,
    );
    let p = f.enter(1, Some(class_of(frost())), 1);
    (f, p)
}

/// Passes time until the mob is near a point, and fails if it takes more than `most` seconds.
fn walk_to(f: &mut Fight, m: i64, x: f64, z: f64, most: f64) {
    let mut s = 0.0;
    while s < most {
        if horizontal(f.at(m), [x, 0.0, z]) < 1.0 {
            return;
        }
        f.pass(0.1);
        s += 0.1;
    }
    panic!("it didn't reach ({x}, {z}) in {most} s: it's at {:?}", f.at(m));
}

fn patrol(f: &mut Fight, m: i64) -> &mut Patrolling {
    &mut f.cm.get_mut(m).unwrap().mob.as_mut().unwrap().patrol
}

#[test]
fn a_mob_walks_its_patrol_round() {
    let (mut f, _) = patroller(true);
    walk_to(&mut f, WALKER, 140.0, 200.0, 20.0);
    walk_to(&mut f, WALKER, 140.0, 240.0, 20.0);
    walk_to(&mut f, WALKER, 100.0, 200.0, 30.0);
    walk_to(&mut f, WALKER, 140.0, 200.0, 20.0);
}

#[test]
fn a_patrol_without_loop_turns_back() {
    let mut p = Patrolling {
        points: vec![[0.0; 3]; 4],
        ..Patrolling::default()
    };
    assert_eq!(p.order(), [0, 1, 2, 3, 2, 1]);
    p.r#loop = true;
    assert_eq!(p.order(), [0, 1, 2, 3], "with loop");
}

#[test]
fn a_patrol_is_where_the_clock_says() {
    let start = Time::unix(1000, 0);
    let line = || Patrolling {
        points: vec![[0.0, 0.0, 0.0], [75.0, 0.0, 0.0]],
        pause: [4.0, 4.0],
        ..Patrolling::default()
    };
    let (mut ticked, mut jumped) = (line(), line());
    ticked.at(start);
    jumped.at(start);
    let mut s = 0.0;
    while s < 37.0 {
        ticked.at(start.add(seconds(s)));
        s += 0.25;
    }
    // 10 s out, 4 s there, 10 s back, 4 s there, and 9 s out again
    let (a, _, _) = ticked.at(start.add(seconds(37.0)));
    let (b, _, walking) = jumped.at(start.add(seconds(37.0)));
    assert!(
        a == b && (b[0] - 67.5).abs() <= 0.01 && walking,
        "ticked along it's at {a:?}, jumped to it's at {b:?} walking {walking}; want both at x 67.5, walking"
    );
    let (at, _, walking) = jumped.at(start.add(seconds(40.0)));
    assert!(
        at[0] == 75.0 && !walking,
        "at 40 s it's at {at:?} walking {walking}; want standing at the far end"
    );
}

#[test]
fn a_patrol_pauses_for_some_of_its_range() {
    let p = Patrolling {
        points: vec![[0.0; 3]; 3],
        pause: [2.0, 6.0],
        seed: seed_of("mob1"),
        ..Patrolling::default()
    };
    let mut seen = std::collections::BTreeSet::new();
    for lap in 0..20 {
        for leg in 0..4 {
            let d = p.pause_for(lap, leg);
            assert!(
                (2.0..=6.0).contains(&d) && d == p.pause_for(lap, leg),
                "lap {lap} leg {leg} pauses {d}, want the same each time, from 2 to 6"
            );
            seen.insert(d.to_bits());
        }
    }
    assert!(seen.len() >= 10, "only {} different pauses", seen.len());
}

#[test]
fn a_patrol_goes_on_with_no_one_near() {
    let (mut f, p) = patroller(true);
    f.cm.get_mut(p).unwrap().body.at = [5000.0, 0.0, 5000.0];
    let was = f.at(WALKER);
    f.pass(3.0);
    let gap = horizontal(was, f.at(WALKER));
    assert!(
        gap >= 10.0,
        "with no one near it stayed at {:?}, from {was:?}",
        f.at(WALKER)
    );
}

#[test]
fn a_patroller_goes_on_from_where_it_was_led_away() {
    let (mut f, p) = patroller(true);
    walk_to(&mut f, WALKER, 140.0, 200.0, 20.0);
    let led = f.at(WALKER);
    let now = f.now();
    f.cm.engage(WALKER, p, now);
    f.cm.get_mut(WALKER).unwrap().body.at = [120.0, 0.0, 180.0]; // pulled off its patrol
    f.pass(20.0);
    let now = f.now();
    f.cm.give_up(WALKER, now);
    let mut s = 0.0;
    while !f.mind(WALKER).mode.is_empty() && s < 30.0 {
        f.pass(0.1);
        s += 0.1;
    }
    assert!(
        f.mind(WALKER).mode.is_empty() && horizontal(f.at(WALKER), led) <= 1.0,
        "after the fight it's {:?} at {:?}, not back where it was led from, {led:?}",
        f.mind(WALKER).mode,
        f.at(WALKER)
    );
    let offset = patrol(&mut f, WALKER).offset;
    assert!(
        offset >= 20 * SECOND,
        "its patrol is only {offset} ns behind after a 20 s fight"
    );
    let now = f.now();
    let (want, _, _) = f.cm.patrol_spot(WALKER, now);
    assert!(
        horizontal(want, led) <= 1.0,
        "its patrol would have it at {want:?}, not where it is, {led:?}: it would run to catch up"
    );
}

#[test]
fn a_patrol_forgets_its_offset_once_no_one_sees_it() {
    let (mut f, p) = patroller(true);
    patrol(&mut f, WALKER).offset = 7 * SECOND;
    f.cm.get_mut(p).unwrap().body.at = [5000.0, 0.0, 5000.0];
    f.pass(20.0);
    assert_ne!(
        patrol(&mut f, WALKER).offset,
        0,
        "it forgot its offset before 30 s unseen"
    );
    f.pass(12.0);
    let offset = patrol(&mut f, WALKER).offset;
    assert_eq!(offset, 0, "after 32 s unseen, its offset is still {offset}");
}

/// Land at 50 with two caves under it, one over the other, and a deck over it. From x 100 to 300
/// the upper cave's floor climbs east from 0 to 50, and the lower's keeps 20 ft under it. From x 190 to 196 a wall of rock juts across both. At x 300 the upper comes out on the
/// land. North of z 300 a gap 20 ft deep crosses the land from x 120 to 160, bridged by a deck.
struct Caves;

fn upper(x: f64) -> f64 {
    50.0 * (x - 100.0) / 200.0
}

impl wanderdelve_nav::NavGround for Caves {
    fn at(&self, x: f64, z: f64) -> wanderdelve_ground::Result<Option<wanderdelve_ground::Sample>> {
        let mut s = wanderdelve_nav::testing::sample(50.0, f64::NAN);
        if z < 300.0 && (90.0..300.0).contains(&x) && !(190.0..196.0).contains(&x) {
            s.floors = vec![upper(x) - 20.0, upper(x)];
            s.open = x > 282.0; // the upper cave's mouth
        }
        if z >= 300.0 && (120.0..160.0).contains(&x) {
            s.ground = 30.0;
            s.footholds = vec![50.5];
        }
        Ok(Some(s))
    }
    fn enters(&self, _: [f64; 3], _: [f64; 3]) -> wanderdelve_ground::Result<Option<String>> {
        Ok(None)
    }
    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> wanderdelve_ground::Result<bool> {
        Ok(true)
    }
}

/// A goblin placed at `at` in Caves, going between `points`.
fn cave_patroller(at: [f64; 3], points: &[[f64; 2]]) -> Fight {
    let mut f = Fight::new();
    f.cm.state.grounds.insert("main".to_string(), Arc::new(Caves));
    let mut p = placing("walk", "gobl0001", at, 1);
    p.wander = None;
    p.patrol = Some(Patrol {
        points: points.to_vec(),
        r#loop: false,
        pause: Span::default(),
    });
    f.cm.add_placed(
        WALKER,
        &p,
        Arc::new(goblin("gobl0001", "Goblin", "neutral")),
        None,
    );
    f
}

/// Follows a patroller for `seconds`, checking it's always at the height `floor` gives for its x.
fn keeps_to(f: &mut Fight, seconds: f64, floor: impl Fn(f64) -> f64) {
    let (mut s, mut least, mut most) = (0.0, f64::INFINITY, f64::NEG_INFINITY);
    while s < seconds {
        f.pass(0.1);
        s += 0.1;
        let at = f.at(WALKER);
        assert!(
            (at[1] - floor(at[0])).abs() < 2.0, // it goes level through the jutting wall
            "after {s:.1} s it's at {at:?}, not on its floor at {}",
            floor(at[0])
        );
        (least, most) = (least.min(at[0]), most.max(at[0]));
    }
    assert!(most - least > 30.0, "it only went from x {least} to {most}");
}

#[test]
fn a_patrol_in_a_cave_keeps_to_its_floor_up_a_slope_and_through_a_jutting_wall() {
    for (under, floor) in [("upper", 0.0), ("lower", -20.0)] {
        let mut f = cave_patroller(
            [110.0, upper(110.0) + floor, 200.0],
            &[[110.0, 200.0], [280.0, 200.0]],
        );
        println!("the {under} cave");
        keeps_to(&mut f, 60.0, |x| upper(x) + floor);
    }
}

#[test]
fn a_patrol_seen_after_a_while_is_still_on_its_floor() {
    let mut f = cave_patroller(
        [110.0, upper(110.0) - 20.0, 200.0],
        &[[110.0, 200.0], [280.0, 200.0]],
    );
    for wait in [1.0, 37.0, 400.0] {
        let now = f.now().add(seconds(wait));
        let (at, _, _) = f.cm.patrol_spot(WALKER, now);
        assert!(
            (at[1] - upper(at[0]) + 20.0).abs() < 1.0,
            "{wait} s on it's at {at:?}"
        );
    }
}

#[test]
fn a_patrol_comes_out_of_its_cave_onto_the_land_and_goes_back_in() {
    let mut f = cave_patroller([260.0, upper(260.0), 200.0], &[[260.0, 200.0], [340.0, 200.0]]);
    keeps_to(&mut f, 40.0, |x| upper(x).min(50.0));
}

#[test]
fn a_patrol_crosses_a_bridge_on_its_deck_and_stays_on_the_land_over_a_cave() {
    let mut f = cave_patroller([100.0, 50.0, 310.0], &[[100.0, 310.0], [180.0, 310.0]]);
    keeps_to(&mut f, 25.0, |x| {
        if (120.0..160.0).contains(&x) { 50.5 } else { 50.0 }
    });
    let mut f = cave_patroller([110.0, 50.0, 200.0], &[[110.0, 200.0], [280.0, 200.0]]);
    keeps_to(&mut f, 60.0, |_| 50.0);
}

#[test]
fn a_patroller_that_died_comes_back_on_its_own_floor() {
    let mut f = cave_patroller(
        [110.0, upper(110.0) - 20.0, 200.0],
        &[[110.0, 200.0], [280.0, 200.0]],
    );
    f.pass(10.0);
    f.cm.come_back(WALKER);
    let at = f.at(WALKER);
    assert!(
        at[0] > 150.0 && (at[1] - upper(at[0]) + 20.0).abs() < 1.0,
        "it came back at {at:?}"
    );
}

#[test]
fn a_looping_patrol_keeps_to_its_floor_round_to_its_start() {
    let mut p = Patrolling {
        points: vec![[110.0, 0.0, 200.0], [180.0, 0.0, 200.0], [180.0, 0.0, 240.0]],
        r#loop: true,
        ..Patrolling::default()
    };
    p.find_floors(&Caves, [110.0, upper(110.0), 200.0]);
    assert_eq!(p.routes.len(), 3);
    for t in 0..80 {
        let (at, _, _) = p.at(Time::unix(1_700_000_000 + t, 0));
        assert!((at[1] - upper(at[0])).abs() < 0.5, "{t} s in it's at {at:?}");
    }
}

#[test]
fn a_patrol_climbs_a_steep_bank_over_a_cave_and_stays_on_the_land() {
    let bank = wanderdelve_ground::Sample {
        ground: 55.0,
        floors: vec![42.0],
        ..Default::default()
    };
    assert_eq!(crate::patrol::floor_by(&bank, 50.0, false), Some((55.0, false)));
    assert_eq!(crate::patrol::floor_by(&bank, 41.0, true), Some((42.0, true)));
}

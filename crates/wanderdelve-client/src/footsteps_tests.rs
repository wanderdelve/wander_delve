//! Footsteps: when feet come down, and how they sound.

use crate::footsteps::{Body, Footsteps, LANDED_AFTER_S, THEIRS, VOLUME, cadence};

/// Someone at (x, 0, 0).
fn body(id: i64, x: f64, grounded: bool) -> Body {
    Body {
        id,
        at: [x, 0.0, 0.0],
        grounded,
        mine: id == 1,
        water: f64::NAN,
    }
}

/// The steps someone walking at `speed` takes in `seconds`, in frames of 60 a second.
fn walk(speed: f64, seconds: f64) -> usize {
    let mut feet = Footsteps::default();
    let dt = 1.0 / 60.0;
    let mut steps = 0;
    for k in 0..=(seconds / dt).round() as usize {
        steps += feet.frame(dt, &[body(1, speed * dt * k as f64, true)]).len();
    }
    steps
}

#[test]
fn walkers_step_about_twice_a_second_and_runners_faster() {
    assert!((2.0..2.5).contains(&cadence(7.5)), "{}", cadence(7.5));
    assert!((3.0..3.5).contains(&cadence(21.0)), "{}", cadence(21.0));
    let walking = walk(7.5, 3.0);
    let running = walk(21.0, 3.0);
    assert!((6..=8).contains(&walking), "{walking}");
    assert!((9..=11).contains(&running), "{running}");
}

#[test]
fn the_first_step_comes_soon_after_setting_off() {
    let mut feet = Footsteps::default();
    let dt = 1.0 / 60.0;
    let first = (0..60).find(|k| !feet.frame(dt, &[body(1, 7.5 * dt * *k as f64, true)]).is_empty());
    assert!(first.is_some_and(|k| k < 20), "{first:?}");
}

#[test]
fn standing_shuffling_and_being_carried_off_make_no_steps() {
    assert_eq!(walk(0.0, 2.0), 0);
    assert_eq!(walk(2.0, 2.0), 0);
    let mut feet = Footsteps::default();
    feet.frame(0.1, &[body(1, 0.0, true)]);
    assert!(feet.frame(0.1, &[body(1, 50.0, true)]).is_empty());
    assert!(feet.frame(0.0, &[body(1, 50.0, true)]).is_empty());
}

#[test]
fn coming_down_from_the_air_lands_louder_and_lower() {
    let mut feet = Footsteps::default();
    feet.frame(0.1, &[body(2, 0.0, true)]);
    feet.frame(LANDED_AFTER_S, &[body(2, 0.0, false)]);
    assert!(feet.frame(0.1, &[body(2, 0.0, false)]).is_empty());
    let landed = feet.frame(0.1, &[body(2, 0.0, true)]);
    assert_eq!(landed.len(), 1);
    assert!(landed[0].landing && !landed[0].mine);
    let sound = landed[0].sound("footstep");
    assert_eq!(sound.sound, "footstep");
    assert!(sound.volume > VOLUME * THEIRS && sound.pitch < 1.0);
    // A hop too short to show isn't a landing.
    feet.frame(0.1, &[body(2, 0.0, false)]);
    assert!(feet.frame(0.1, &[body(2, 0.0, true)]).is_empty());
}

#[test]
fn yours_are_louder_than_others_and_the_gone_are_forgotten() {
    let mut feet = Footsteps::default();
    let dt = 1.0 / 60.0;
    let mut steps = Vec::new();
    for k in 0..120 {
        let x = 7.5 * dt * k as f64;
        steps.extend(feet.frame(dt, &[body(1, x, true), body(2, x, true)]));
    }
    let mine = steps.iter().find(|s| s.mine).unwrap().sound("footstep");
    let theirs = steps.iter().find(|s| !s.mine).unwrap().sound("footstep");
    assert_eq!(mine.volume, VOLUME);
    assert!(theirs.volume < mine.volume);
    // Gone and back, they start afresh rather than stepping from where they were.
    feet.frame(dt, &[body(1, 0.0, true)]);
    assert!(
        feet.frame(dt, &[body(1, 0.0, true), body(2, 500.0, true)])
            .is_empty()
    );
}

/// A foot come down in water knows how deep, and where the surface is for its splash; a damp one
/// doesn't splash, and a runner's is a runner's.
#[test]
fn a_step_in_water_knows_how_deep_it_is() {
    let steps = |water: f64, speed: f64| {
        let mut feet = Footsteps::default();
        let dt = 1.0 / 60.0;
        let mut all = Vec::new();
        for k in 0..=120 {
            let b = Body {
                water,
                ..body(1, speed * dt * k as f64, true)
            };
            all.extend(feet.frame(dt, &[b]));
        }
        all
    };
    let wading = steps(0.8, 7.5);
    assert!(!wading.is_empty());
    for s in &wading {
        assert!((s.wet - 0.8).abs() < 1e-9 && !s.running(), "{s:?}");
        assert_eq!(s.surface().map(|at| at[1]), Some(0.8));
    }
    assert!(
        steps(0.1, 7.5)
            .iter()
            .all(|s| s.wet == 0.0 && s.surface().is_none()),
        "damp feet splashed"
    );
    assert!(
        steps(f64::NAN, 7.5).iter().all(|s| s.wet == 0.0),
        "dry feet splashed"
    );
    assert!(
        steps(0.8, 21.0).iter().all(|s| s.running()),
        "running through water isn't running"
    );
}

/// A runner's splash is louder than a walker's, and a step on dry ground the same either way.
#[test]
fn running_splashes_harder_than_walking() {
    let step = |wet: f64, speed: f64| crate::footsteps::Step {
        at: [0.0; 3],
        mine: true,
        landing: false,
        wet,
        speed,
    };
    let walk = step(0.5, 7.5).sound("splash").volume;
    let run = step(0.5, 21.0).sound("splash").volume;
    assert!(run > walk * 1.2, "a run's splash {run} against a walk's {walk}");
    assert_eq!(
        step(0.0, 21.0).sound("footstep").volume,
        step(0.0, 7.5).sound("footstep").volume
    );
}

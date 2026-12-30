//! Dead mobs come back after their respawn, give or take a little, and a refilling spawn area's
//! sooner the fewer of them are alive.

use std::sync::Arc;

use crate::harness::{Fight, goblin, placing};
use crate::respawn::{JITTER, jitter, refill_pace};
use crate::time::{Time, secs};

/// A fight with goblins -10, -11, -12 and -13, coming back after 100 s, in spawn area "den",
/// which refills with `refill`.
fn den(refill: bool) -> Fight {
    let mut f = Fight::new();
    for (k, id) in [-10, -11, -12, -13].into_iter().enumerate() {
        let mut p = placing(
            &format!("gob{k}"),
            "gobl0001",
            [100.0 + 20.0 * k as f64, 0.0, 100.0],
            1,
        );
        p.respawn = 100.0;
        p.spawn_area = "den".into();
        p.refill = refill;
        f.cm.add_placed(id, &p, Arc::new(goblin("gobl0001", "Goblin", "hostile")), None);
    }
    f
}

/// Seconds till mob `m` comes back.
fn left(f: &Fight, m: i64) -> f64 {
    let back = f.cm.get(m).unwrap().mob.as_ref().unwrap().back_at;
    secs(back.sub(f.now()))
}

fn kill(f: &mut Fight, m: i64) {
    let now = f.now();
    f.cm.dies(m, now);
}

#[test]
fn jitter_strays_a_little_either_way_and_differs_by_mob() {
    let now = Time::unix(1_700_000_000, 0);
    let shares: Vec<f64> = (0..200).map(|id| jitter(id, now)).collect();
    assert!(shares.iter().all(|s| (1.0 - JITTER..=1.0 + JITTER).contains(s)));
    assert!(shares.iter().any(|s| *s < 0.97) && shares.iter().any(|s| *s > 1.03));
    assert_eq!(jitter(5, now), jitter(5, now));
    assert_eq!(refill_pace(4, 4), 1.0);
    assert!((refill_pace(0, 4) - 10.0).abs() < 1e-9);
}

#[test]
fn a_mob_comes_back_after_its_respawn_give_or_take() {
    let mut f = den(false);
    kill(&mut f, -10);
    kill(&mut f, -11);
    for m in [-10, -11] {
        let t = left(&f, m);
        assert!((90.0..=110.0).contains(&t), "{m} back in {t}");
    }
    assert_ne!(left(&f, -10), left(&f, -11), "killed together, back apart");
}

#[test]
fn a_refilling_area_brings_its_dead_back_faster_the_fewer_are_alive() {
    let mut f = den(true);
    kill(&mut f, -10);
    let first = left(&f, -10);
    let pace = refill_pace(3, 4);
    assert!((90.0 / pace..=110.0 / pace).contains(&first), "back in {first}");
    for m in [-11, -12, -13] {
        kill(&mut f, m);
    }
    for m in [-10, -11, -12, -13] {
        let t = left(&f, m);
        assert!(t <= 11.0, "{m} back in {t}, with none alive");
    }
    let before = left(&f, -11);
    f.cm.come_back(-10);
    let after = left(&f, -11);
    let stretch = refill_pace(0, 4) / refill_pace(1, 4);
    assert!((after / before - stretch).abs() < 1e-6, "{before} became {after}");
}

#[test]
fn one_that_stays_dead_never_comes_back_and_leaves_its_areas_pace_alone() {
    let mut f = den(true);
    f.cm.get_mut(-10)
        .unwrap()
        .mob
        .as_mut()
        .unwrap()
        .placing
        .stays_dead = true;
    kill(&mut f, -11);
    let before = left(&f, -11);
    kill(&mut f, -10);
    assert_eq!(f.cm.get(-10).unwrap().mob.as_ref().unwrap().back_at, Time::NEVER);
    assert!(left(&f, -11) < before, "the area's others still come back sooner");
    f.wait(1000.0);
    f.tick();
    assert!(f.cm.get(-10).unwrap().body.dead, "still dead");
    assert!(!f.cm.get(-11).unwrap().body.dead, "the other's back");
}

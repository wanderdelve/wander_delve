use wanderdelve_source::caves::{Span, Voxels};

use super::*;

/// A cave 64 ft square from (0, 0) whose floor is 8 ft up but for a hollow 16 ft square at its
/// middle, floored at 0; its air reaches 24 ft. Column (0, 0) is open to the sky.
fn hollow() -> Network {
    let mut v = Voxels::empty([0, 0, 0], [0, 0, 0], [64, 32, 64]);
    let (w, _) = v.size();
    for k in 0..16 {
        for i in 0..16 {
            let low = (6..10).contains(&i) && (6..10).contains(&k);
            let floor = if low { 0 } else { 2 };
            v.columns[k * w + i] = vec![Span {
                floor,
                height: 6 - floor,
                open: i == 0 && k == 0,
            }];
        }
    }
    Network::of(&v)
}

fn pool(level: f64) -> Pool {
    Pool {
        id: "p".into(),
        net: "den".into(),
        at: [32.0, 2.0, 32.0],
        level,
        liquid: Liquid::Water,
        flow: None,
        light: Default::default(),
    }
}

#[test]
fn a_low_pool_fills_only_its_hollow_and_a_high_one_the_whole_cave_but_its_mouth() {
    let net = hollow();
    let low = flood(&net, &[pool(6.0)]);
    assert_eq!(low.columns().count(), 16, "the hollow's 16 columns");
    let w = low.at(30.0, 30.0)[0];
    assert_eq!((w.bottom, w.level, w.top()), (0.0, 6.0, 6.0));
    assert!(w.holds(3.0) && !w.holds(7.0) && !w.sump());
    assert!(low.at(10.0, 10.0).is_empty(), "the raised floor is dry");

    let high = flood(&net, &[pool(12.0)]);
    assert_eq!(high.columns().count(), 16 * 16 - 1, "all but the open column");
    assert!(high.at(1.0, 1.0).is_empty(), "the mouth stays dry");
    assert_eq!(high.at(10.0, 10.0)[0].bottom, 8.0);
}

#[test]
fn a_level_over_the_ceiling_fills_it_to_make_a_sump() {
    let sump = flood(&hollow(), &[pool(40.0)]);
    let w = sump.at(10.0, 10.0)[0];
    assert!(w.sump());
    assert_eq!((w.top(), w.ceiling), (24.0, 24.0));
}

#[test]
fn a_pool_says_why_it_floods_nothing() {
    let net = hollow();
    let under = Pool {
        level: -2.0,
        ..pool(0.0)
    };
    assert!(refusal(&net, &under).unwrap().contains("under the floor"));
    let outside = Pool {
        at: [200.0, 2.0, 200.0],
        ..pool(6.0)
    };
    assert!(refusal(&net, &outside).unwrap().contains("isn't over"));
    let mouth = Pool {
        at: [1.0, 10.0, 1.0],
        ..pool(12.0)
    };
    assert!(refusal(&net, &mouth).unwrap().contains("mouth"));
    assert!(flood(&net, &[under, outside, mouth]).is_empty());
    assert_eq!(refusal(&net, &pool(6.0)), None);
}

#[test]
fn where_two_pools_reach_the_same_air_the_higher_holds_it() {
    let net = hollow();
    let lava = Pool {
        liquid: Liquid::Lava,
        flow: Some(Flow {
            way: 90.0,
            speed: 2.0,
        }),
        ..pool(10.0)
    };
    let both = flood(&net, &[pool(6.0), lava]);
    let w = both.at(30.0, 30.0)[0];
    assert_eq!((w.level, w.liquid, w.pool), (10.0, Liquid::Lava, 1));
    let v = w.flow.unwrap().velocity();
    assert!((v[0] - 2.0).abs() < 1e-9 && v[1].abs() < 1e-9, "east: {v:?}");
}

/// Two basins 16 ft across along x, floored at 0 and at -8, a lip at 8 between, air to 24.
fn steps() -> Network {
    let mut v = Voxels::empty([0, 0, 0], [0, -8, 0], [40, 24, 8]);
    let (w, _) = v.size();
    for k in 0..2 {
        for i in 0..10 {
            // Columns 0-3 floored at 0, 4 the lip at 8, 5-9 floored at -8; in voxels from -8 up.
            let floor = match i {
                0..=3 => 2,
                4 => 4,
                _ => 0,
            };
            v.columns[k * w + i] = vec![Span {
                floor,
                height: 8 - floor,
                open: false,
            }];
        }
    }
    Network::of(&v)
}

#[test]
fn a_moving_pool_falls_into_a_lower_one_over_the_lip_between() {
    let upper = Pool {
        at: [6.0, 2.0, 4.0],
        level: 6.0,
        flow: Some(Flow {
            way: 90.0,
            speed: 3.0,
        }),
        ..pool(0.0)
    };
    let lower = Pool {
        id: "q".into(),
        at: [30.0, -6.0, 4.0],
        level: -2.0,
        ..pool(0.0)
    };
    let both = flood(&steps(), &[upper.clone(), lower.clone()]);
    assert_eq!(
        both.falls.len(),
        2,
        "one for each column across: {:?}",
        both.falls
    );
    let f = both.falls[0];
    assert_eq!((f.top, f.bottom), (6.0, -2.0));
    assert_eq!(f.at[0], 20.0, "on the lip's far side");
    assert_eq!(f.across, [0.0, 1.0]);
    let still = Pool { flow: None, ..upper };
    assert!(
        flood(&steps(), &[still, lower]).falls.is_empty(),
        "a still pool doesn't spill"
    );
}

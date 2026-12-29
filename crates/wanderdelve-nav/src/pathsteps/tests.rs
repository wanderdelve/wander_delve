//! Ported from the Go server's pathsteps_test.go.

use std::sync::Arc;

use super::*;
use crate::ground::{KeptGround, StrideGround};
use crate::pathing::{PATH_FAR_FT, find_path};
use crate::testing::*;

#[test]
fn a_search_finds_the_same_way_with_its_steps_kept() {
    let g = StrideGround {
        ground: hall_world(),
        stride: 3.0,
        radius: 1.5,
        mob: false,
    };
    let (from, to) = (ground_at(&g, 430.0, 450.0), ground_at(&g, 492.0, 452.0));
    let first = find_path(&g, from, to, 0.0, PATH_FAR_FT);
    let (steps, _) = steps_of(&g);
    let kept = steps.as_ref().map_or(0, |s| s.kept.lock().unwrap().len());
    assert!(
        first.is_some() && kept > 0,
        "path {first:?}, kept {kept}: want a way, and its steps kept"
    );
    assert_eq!(find_path(&g, from, to, 0.0, PATH_FAR_FT), first);
}

#[test]
fn steps_are_kept_by_how_the_walker_walks() {
    let ground = hall_world();
    let aquatic = StrideGround {
        ground: KeptGround {
            ground: &ground,
            aquatic: true,
        },
        stride: 3.0,
        radius: 1.5,
        mob: false,
    };
    let (steps, step) = steps_of(&aquatic);
    assert!(step.stride == 3.0 && step.water == 2, "aquatic step = {step:?}");
    let dry = KeptGround {
        ground: &ground,
        aquatic: false,
    };
    let (kept, step) = steps_of(&dry);
    assert!(
        step.stride == 0.0 && step.water == 1,
        "hydrophobic step = {step:?}"
    );
    assert!(
        Arc::ptr_eq(kept.as_ref().unwrap(), steps.as_ref().unwrap()),
        "kept with the same ground's"
    );
    assert!(
        steps_of(&gapped()).0.is_none(),
        "ground that isn't a world's keeps steps"
    );
}

#[test]
fn steps_are_forgotten_when_too_many() {
    let g = StrideGround {
        ground: hall_world(),
        stride: 3.0,
        radius: 1.5,
        mob: false,
    };
    let s = PathSteps::new(2);
    let a = ground_at(&g, 430.0, 450.0);
    for i in 0..3 {
        let b = [a[0] + (i + 1) as f64, a[1], a[2]];
        let k = PathStep {
            from: a,
            to_x: b[0],
            to_z: b[2],
            ..Default::default()
        };
        s.walk(&g, k, a, b);
    }
    assert_eq!(s.kept.lock().unwrap().len(), 1, "kept, after forgetting two");
}

/// A cave under ground at 50 ft: its floor at -39, and over it a pool to `level`.
struct CavePool(f64);

impl NavGround for CavePool {
    fn at(&self, _x: f64, _z: f64) -> wanderdelve_ground::Result<Option<wanderdelve_ground::Sample>> {
        Ok(Some(wanderdelve_ground::Sample {
            floors: vec![-39.0],
            floor_slopes: vec![0.0],
            pools: vec![wanderdelve_ground::cave_pools::Wet {
                bottom: -40.0,
                ceiling: -16.0,
                level: self.0,
                liquid: wanderdelve_ground::cave_pools::Liquid::Water,
                flow: None,
                pool: 0,
                light: Default::default(),
            }],
            ..sample(50.0, f64::NAN)
        }))
    }
    fn enters(&self, _: [f64; 3], _: [f64; 3]) -> wanderdelve_ground::Result<Option<String>> {
        Ok(None)
    }
    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> wanderdelve_ground::Result<bool> {
        Ok(true)
    }
}

#[test]
fn a_caves_deep_pool_keeps_out_mobs_of_the_land_and_keeps_in_those_of_the_water() {
    let kept = |level: f64, aquatic: bool| {
        KeptGround {
            ground: CavePool(level),
            aquatic,
        }
        .at(0.0, 0.0)
        .unwrap()
    };
    let dry = kept(-30.0, false).expect("the ground over it is the land's");
    assert!(
        dry.floors.is_empty() && dry.pools.is_empty(),
        "its floor is under deep water: {dry:?}"
    );
    assert!(kept(-30.0, true).is_some(), "a swimmer has it");
    let wading = kept(-37.0, false).expect("shallow");
    assert_eq!(wading.floors, [-39.0]);
    assert!(kept(-37.0, true).is_none(), "too shallow to swim in");
    assert_eq!(
        crate::moves::swim_at(&kept(-30.0, true).unwrap(), -36.0, -50.0),
        Some(-39.0),
        "down to its bed"
    );
}

#[test]
fn no_mob_wades_into_a_caves_lava() {
    struct Lava;
    impl NavGround for Lava {
        fn at(&self, x: f64, z: f64) -> wanderdelve_ground::Result<Option<wanderdelve_ground::Sample>> {
            let mut s = CavePool(-30.0).at(x, z)?.unwrap();
            s.pools[0].liquid = wanderdelve_ground::cave_pools::Liquid::Lava;
            s.footholds = wanderdelve_ground::lava_holds(&s);
            Ok(Some(s))
        }
        fn enters(&self, _: [f64; 3], _: [f64; 3]) -> wanderdelve_ground::Result<Option<String>> {
            Ok(None)
        }
        fn sees(&self, _: [f64; 3], _: [f64; 3]) -> wanderdelve_ground::Result<bool> {
            Ok(true)
        }
    }
    assert_eq!(Lava.at(0.0, 0.0).unwrap().unwrap().footholds, [-33.0]);
    for aquatic in [false, true] {
        let kept = KeptGround {
            ground: Lava,
            aquatic,
        }
        .at(0.0, 0.0)
        .unwrap();
        if let Some(s) = kept {
            assert!(s.footholds.is_empty() && s.floors.is_empty(), "{s:?}");
        }
    }
}

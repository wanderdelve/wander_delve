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

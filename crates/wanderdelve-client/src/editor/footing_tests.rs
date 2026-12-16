use std::sync::Arc;

use wanderdelve_edit::terrain::Terrain;
use wanderdelve_source::land::{Chunk, Ground};

use super::footing::Footing;
use crate::walker::{Controls, WalkGround, Walker};

/// Level at 10 ft west of x 800, rising over a cell too steep to walk to 110 ft.
fn cliff() -> Arc<Terrain> {
    let mut ground = Ground::default();
    ground.insert(0, 0, Chunk::flat(40));
    for gz in 0..=512 {
        for gx in 101..=512 {
            ground.set_height(gx, gz, 440);
        }
    }
    Arc::new(Terrain::new(ground))
}

#[test]
fn you_walk_on_the_ground_and_not_up_whats_too_steep_or_off_its_edge() {
    let mut footing = Footing::new(cliff(), None, "hills");
    footing.look_round(700.0, 800.0);
    assert_eq!(footing.sample(700.0, 800.0).unwrap().ground, 10.0);
    assert!(footing.sample(-10.0, 800.0).is_none());
    let ahead = Controls {
        forward: true,
        ..Controls::default()
    };
    let east = std::f64::consts::FRAC_PI_2;
    let mut walker = Walker::new([700.0, 800.0, 800.0], east, &footing);
    assert_eq!(walker.at[1], 10.0, "it comes down to the ground");
    for _ in 0..60 {
        walker.step(1.0 / 60.0, &ahead, &footing);
    }
    assert!((720.0..722.0).contains(&walker.at[0]), "{:?}", walker.at);
    for _ in 0..600 {
        walker.step(1.0 / 60.0, &ahead, &footing);
    }
    assert!(walker.at[0] < 803.0 && walker.at[1] < 30.0, "{:?}", walker.at);
}

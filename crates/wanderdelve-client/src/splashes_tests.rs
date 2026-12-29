//! Splashes: what a step in water lets go.

use wanderdelve_render::particles::Particles;

use crate::footsteps::Step;
use crate::splashes::{SEEN_FT, drops, ring, splash};

fn step(wet: f64, speed: f64, x: f64) -> Step {
    Step {
        at: [x, 0.0, 0.0],
        mine: true,
        landing: false,
        wet,
        speed,
    }
}

/// A runner throws more drops, higher, and rings wider; deeper water rings wider still and throws
/// fewer.
#[test]
fn running_splashes_more_and_deeper_water_rings_wider() {
    let (walk, walked) = drops(&step(0.4, 7.5, 0.0));
    let (run, ran) = drops(&step(0.4, 21.0, 0.0));
    assert!(
        ran > walked && run.speed > walk.speed,
        "{walked} at {} against {ran} at {}",
        walk.speed,
        run.speed
    );
    assert!(ring(&step(0.4, 21.0, 0.0)).size_end > ring(&step(0.4, 7.5, 0.0)).size_end);
    let (_, deep) = drops(&step(1.5, 7.5, 0.0));
    assert!(
        deep < walked,
        "{deep} drops knee-deep against {walked} ankle-deep"
    );
    assert!(ring(&step(1.5, 7.5, 0.0)).size_end > ring(&step(0.4, 7.5, 0.0)).size_end);
}

/// A step in water lets its ring go flat on the surface and its drops from there, none falling
/// under it; a dry step, or one too far off, lets none go.
#[test]
fn a_splash_rings_on_the_waters_surface() {
    let mut particles = Particles::new(100);
    splash(&mut particles, &step(0.0, 7.5, 0.0), [0.0; 3]);
    splash(&mut particles, &step(0.5, 7.5, SEEN_FT + 1.0), [0.0; 3]);
    assert!(!particles.any(), "a dry step or one far off splashed");
    splash(&mut particles, &step(0.5, 7.5, 0.0), [0.0; 3]);
    let (_, drops) = drops(&step(0.5, 7.5, 0.0));
    let let_go = &particles.ring()[..1 + drops];
    assert_eq!(let_go[0].flat, 1.0, "the ring isn't flat on the water");
    assert!(
        (let_go[0].origin[1] - 0.55).abs() < 1e-4,
        "the ring's at {}",
        let_go[0].origin[1]
    );
    for p in let_go {
        assert!(
            (0.55..0.7).contains(&p.origin[1]),
            "let go at {}, not on the surface",
            p.origin[1]
        );
    }
    assert!(
        let_go[1..].iter().all(|p| (p.floor - 0.5).abs() < 1e-4),
        "drops fall under the water"
    );
}

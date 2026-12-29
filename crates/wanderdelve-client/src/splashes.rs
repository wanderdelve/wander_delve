//! Splashes: a foot come down in water throws up a few drops and sends a ring out over the
//! water's surface. A runner's throws more, higher; deeper water rings wider and throws fewer.

use glam::Vec3;
use wanderdelve_render::particles::{ParticleSpec, Particles};

use crate::footsteps::Step;

/// Splashes further than this from you aren't let go.
pub const SEEN_FT: f64 = 200.0;
/// Water's colours, the drops' going from the first to the second.
const WATER: [[f32; 3]; 2] = [[0.62, 0.74, 0.78], [0.86, 0.93, 0.95]];
/// Deeper than this, a foot rings as wide as it will.
const DEEP_FT: f64 = 1.5;

/// The ring a step sends out over the water.
pub fn ring(step: &Step) -> ParticleSpec {
    let deep = (step.wet / DEEP_FT).min(1.0);
    ParticleSpec {
        count: 1.0,
        lifetime: 0.8,
        size: 0.6,
        size_end: 2.2 + 1.2 * deep + if step.running() { 0.6 } else { 0.0 },
        texture: "ring".into(),
        blend: "solid".into(),
        opacity: 0.45,
        facing: "ground".into(),
        ..ParticleSpec::default()
    }
}

/// The drops a step throws up, and how many.
pub fn drops(step: &Step) -> (ParticleSpec, usize) {
    let deep = (step.wet / DEEP_FT).min(1.0);
    let running = step.running();
    let n = if running { 12.0 } else { 6.0 } * (1.0 - 0.5 * deep);
    let spec = ParticleSpec {
        count: n,
        lifetime: 0.45,
        speed: if running { 10.0 } else { 6.0 },
        direction: "up".into(),
        spread: 70.0,
        gravity: 32.0,
        size: 0.16,
        size_end: 0.08,
        radius: 0.3,
        texture: "dot".into(),
        blend: "solid".into(),
        opacity: 0.8,
        ..ParticleSpec::default()
    };
    (spec, n.round() as usize)
}

/// Lets go `step`'s splash, if it's in water and no further than SEEN_FT from `you`.
pub fn splash(particles: &mut Particles, step: &Step, you: [f64; 3]) {
    let Some([x, y, z]) = step.surface() else {
        return;
    };
    if (x - you[0]).hypot(z - you[2]) > SEEN_FT {
        return;
    }
    let at = Vec3::new(x as f32, y as f32 + 0.05, z as f32);
    particles.emit(&ring(step), 1, at, WATER, Vec3::Y, None);
    let (spec, n) = drops(step);
    particles.emit(&spec, n, at, WATER, Vec3::Y, Some(y as f32));
}

//! Gold motes rising off what holds something for you, as the old client's `play/lootSparkles.js`
//! has them: bodies you can loot, and gathering nodes near you (`node_lights.rs`).

use std::collections::{BTreeSet, HashMap};

use glam::Vec3;
use wanderdelve_render::Camera;
use wanderdelve_render::shapes::Shape;

use crate::glows::facing_disc;

/// How many motes rise off a thing, how high, in how many seconds, how far round it they turn and
/// how far across each is, in feet.
const MOTES: usize = 16;
const RISE_FT: f32 = 4.5;
const RISE_S: f64 = 1.8;
const TURN_FT: f32 = 0.7;
const MOTE_FT: f32 = 0.45;
const GOLD: [f32; 3] = [1.0, 0.84, 0.38];

/// The motes rising off something whose foot is at `foot`, seen from `camera` at `now` seconds.
pub fn rising(foot: [f64; 3], camera: &Camera, now: f64) -> impl Iterator<Item = Shape> {
    rising_in(foot, GOLD, 1.0, camera, now)
}

/// The motes rising off something whose foot is at `foot`, in `color` and `strength` bright, 0 to
/// 1, seen from `camera` at `now` seconds.
pub fn rising_in(
    foot: [f64; 3],
    color: [f32; 3],
    strength: f32,
    camera: &Camera,
    now: f64,
) -> impl Iterator<Item = Shape> {
    let foot = glam::DVec3::from(foot).as_vec3();
    (0..MOTES).map(move |i| mote(foot, i, color, strength, camera, now))
}

/// The motes rising off each of `bodies` that's drawn, where `shown` has it.
pub fn off_bodies(
    bodies: &BTreeSet<i64>,
    shown: &HashMap<i64, [f64; 3]>,
    camera: &Camera,
    now: f64,
) -> Vec<Shape> {
    let drawn = bodies.iter().filter_map(|id| shown.get(id));
    drawn.flat_map(|at| rising(*at, camera, now)).collect()
}

/// Mote `i` of something at `foot`: it climbs in a slow spiral, drawing in, brightens and fades out
/// at the top, then starts again.
fn mote(foot: Vec3, i: usize, color: [f32; 3], strength: f32, camera: &Camera, now: f64) -> Shape {
    // Each starts round the circle, turns and stands off by its own, the same every time.
    let own = |salt: f64| ((i as f64 + 1.0) * salt).fract();
    let up = (now / RISE_S + i as f64 / MOTES as f64).fract();
    let angle = own(0.618) * std::f64::consts::TAU + now * (0.6 + 0.8 * own(0.755));
    let out = TURN_FT * (0.4 + 0.6 * own(0.57) as f32) * (1.0 - 0.5 * up as f32);
    let at = foot
        + Vec3::new(
            angle.cos() as f32 * out,
            up as f32 * RISE_FT,
            angle.sin() as f32 * out,
        );
    let opacity = (std::f64::consts::PI * up).sin() as f32 * strength;
    facing_disc(at, MOTE_FT, color, opacity, camera)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motes_rise_off_each_body_holding_something_thats_drawn() {
        let camera = Camera {
            at: Vec3::new(0.0, 5.0, 0.0),
            heading: 0.0,
            tilt: 0.0,
            fov: 60.0,
            aspect: 1.0,
        };
        let shown = HashMap::from([(1, [10.0, 3.0, 20.0]), (2, [50.0, 3.0, 20.0])]);
        let off = |bodies: &[i64]| off_bodies(&bodies.iter().copied().collect(), &shown, &camera, 0.4);
        assert!(off(&[]).is_empty(), "the second holds nothing");
        assert!(off(&[7]).is_empty(), "it's out of sight");
        let shapes = off(&[1, 7]);
        assert_eq!(shapes.len(), MOTES);
        for s in shapes {
            let [x, y, z, _] = s.look.model[3];
            assert!((x - 10.0).hypot(z - 20.0) <= TURN_FT + 0.01, "{x} {z}");
            assert!((3.0..=3.0 + RISE_FT).contains(&y), "{y}");
        }
    }
}

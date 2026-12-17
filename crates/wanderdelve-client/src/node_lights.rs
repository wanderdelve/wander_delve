//! What points out gathering nodes near you, as the old client's `play/gatherNodes.js` has it:
//! gold motes rising off those you can gather, so a small herb shows in the grass.

use glam::Vec3;
use wanderdelve_render::Camera;
use wanderdelve_render::shapes::Shape;

use crate::clickables::Standing;
use crate::cursors::Kind;
use crate::glows::facing_disc;

/// How many motes rise off a node, how high, in how many seconds, how far round it they turn and
/// how far across each is, in feet.
const MOTES: usize = 16;
const RISE_FT: f32 = 4.5;
const RISE_S: f64 = 1.8;
const TURN_FT: f32 = 0.7;
const MOTE_FT: f32 = 0.45;
const GOLD: [f32; 3] = [1.0, 0.84, 0.38];

/// The motes rising off those of `standing` that are nodes you can gather, seen from `camera` at
/// `now` seconds.
pub fn motes(standing: &[Standing], camera: &Camera, now: f64) -> Vec<Shape> {
    standing
        .iter()
        .filter(|s| s.clickable.pointer == Some(Kind::Gather))
        .flat_map(|s| {
            let [x, middle, z] = s.middle;
            let foot = glam::DVec3::new(x, middle - s.height / 2.0, z).as_vec3();
            (0..MOTES).map(move |i| mote(foot, i, camera, now))
        })
        .collect()
}

/// Mote `i` of a node at `foot`: it climbs in a slow spiral, drawing in, brightens and fades out
/// at the top, then starts again.
fn mote(foot: Vec3, i: usize, camera: &Camera, now: f64) -> Shape {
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
    let opacity = (std::f64::consts::PI * up).sin() as f32;
    facing_disc(at, MOTE_FT, GOLD, opacity, camera)
}

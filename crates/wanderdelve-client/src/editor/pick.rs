//! Finding the ground under the cursor: a ray from the camera, marched over the ground's heights
//! in steps that grow with distance, then narrowed down by halves where it first goes under.

use glam::Vec3;

/// How far a ray looks for the ground, feet.
pub const FARTHEST_FT: f32 = 30000.0;

/// Where the ray from `from` going `way` (a unit vector) first meets the ground, whose height at
/// (x, z) `height` gives, or None where there's none, within `FARTHEST_FT`.
pub fn ground_hit(from: Vec3, way: Vec3, height: impl Fn(f32, f32) -> Option<f32>) -> Option<Vec3> {
    let under = |t: f32| {
        let p = from + way * t;
        height(p.x, p.z).map(|h| p.y <= h)
    };
    let mut before = 0.0;
    let mut t = 1.0;
    while t < FARTHEST_FT {
        if under(t) == Some(true) {
            let (mut over, mut below) = (before, t);
            for _ in 0..24 {
                let middle = (over + below) / 2.0;
                if under(middle) == Some(true) {
                    below = middle;
                } else {
                    over = middle;
                }
            }
            let p = from + way * below;
            return Some(Vec3::new(p.x, height(p.x, p.z).unwrap_or(p.y), p.z));
        }
        before = t;
        t += 1.0 + t * 0.01;
    }
    None
}

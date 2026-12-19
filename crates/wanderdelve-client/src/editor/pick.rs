//! Finding the ground under the cursor: a ray from the camera, marched over the ground's heights
//! in steps that grow with distance, then narrowed down by halves where it first goes under. And
//! finding a structure under it, by looking for something solid along the ray.

use glam::Vec3;
use wanderdelve_ground::{PlacedStructure, Through};

/// How far a ray looks for the ground, feet.
pub const FARTHEST_FT: f32 = 30000.0;
/// How far apart the points looked at along a ray for a structure are, feet: less than its thinnest
/// walls.
const STRUCTURE_STEP_FT: f64 = 0.2;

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

/// How far along the ray from `from` going `way` (a unit vector) it first meets structure `placed`,
/// within `within` ft.
pub fn placed_hit(placed: &PlacedStructure, from: [f64; 3], way: [f64; 3], within: f64) -> Option<f64> {
    let point = |t: f64| [0, 1, 2].map(|k| from[k] + way[k] * t);
    let (middle, radius) = placed.sphere()?;
    // Where the ray comes nearest the middle of the sphere round it, and how near.
    let t: f64 = (0..3).map(|k| (middle[k] - from[k]) * way[k]).sum();
    let near = point(t);
    let off = (near[0] - middle[0])
        .hypot(near[1] - middle[1])
        .hypot(near[2] - middle[2]);
    if off > radius {
        return None;
    }
    let half = (radius * radius - off * off).sqrt();
    let end = (t + half).min(within);
    let mut d = (t - half).max(0.0);
    while d <= end {
        if placed.solid_at(point(d), Through::Walking) {
            return Some(d);
        }
        d += STRUCTURE_STEP_FT;
    }
    None
}

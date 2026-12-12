//! The rock under the ground: how hard it is at any spot, from a fixed seed and the spot alone,
//! with nothing stored, so every erosion run sees the same rock (the old editor's `v2/rock.js`).
//!
//! Rock comes in bodies: the cells of points scattered about `BODY_FT` apart, each spot in the body
//! of the point nearest it, the spot first pushed about by noise so bodies' edges wander. Each body
//! has its own hardness, and layers 20 to 80 ft thick that alternate harder and softer with
//! height, tilted a little its own way, so cutting down through it leaves benches and ledges.

use super::noise::{fbm, hash2};

const SEED: i32 = 0x7c0c_4b1d;
/// About how far apart bodies' middles are, feet.
pub const BODY_FT: f64 = 4500.0;
const WARP_FT: f64 = 1400.0;
const WARP_WAVE_FT: f64 = 3000.0;
/// A body's hardness, as a multiple of average rock, from the first to the second, evenly by ratio.
pub const BODY_HARDNESS: [f64; 2] = [0.3, 3.0];
/// How thick a body's layers are, feet.
pub const BODY_LAYERS_FT: [f64; 2] = [20.0, 80.0];
const MOST_DIP_DEG: f64 = 10.0;
/// How much harder a body's hard layers are than its soft ones.
pub const LAYER_CONTRAST: f64 = 2.5;

fn hashed(ix: i32, iz: i32, n: i32) -> f64 {
    hash2(ix, iz, SEED.wrapping_add(n.wrapping_mul(0x9e37_79b9_u32 as i32)))
}

/// A body of rock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub hardness: f64,
    pub layer_ft: f64,
    /// How many feet its layers rise for each foot along x and along z.
    pub dip: [f64; 2],
    pub phase: f64,
}

/// The body (x, z) is in.
pub fn body_at(x: f64, z: f64) -> Body {
    let wx = x + WARP_FT * fbm(x, z, SEED + 11, WARP_WAVE_FT, 3);
    let wz = z + WARP_FT * fbm(x, z, SEED + 13, WARP_WAVE_FT, 3);
    let (gx, gz) = (wx / BODY_FT, wz / BODY_FT);
    let (ci, cj) = (gx.floor() as i32, gz.floor() as i32);
    let (mut best, mut bi, mut bj) = (f64::INFINITY, 0, 0);
    for j in cj - 1..=cj + 1 {
        for i in ci - 1..=ci + 1 {
            let d =
                (f64::from(i) + hashed(i, j, 0) - gx).powi(2) + (f64::from(j) + hashed(i, j, 1) - gz).powi(2);
            if d < best {
                (best, bi, bj) = (d, i, j);
            }
        }
    }
    let [lo, hi] = BODY_HARDNESS;
    let slope = (MOST_DIP_DEG * hashed(bi, bj, 4)).to_radians().tan();
    let toward = std::f64::consts::TAU * hashed(bi, bj, 5);
    Body {
        hardness: lo * (hi / lo).powf(hashed(bi, bj, 2)),
        layer_ft: BODY_LAYERS_FT[0] + (BODY_LAYERS_FT[1] - BODY_LAYERS_FT[0]) * hashed(bi, bj, 3),
        dip: [slope * toward.cos(), slope * toward.sin()],
        phase: hashed(bi, bj, 6),
    }
}

/// How hard the rock is at (x, y, z) in `body`, as a multiple of average rock: the body's
/// hardness, times `LAYER_CONTRAST`'s square root in its hard layers and over it in its soft ones.
pub fn hardness(x: f64, y: f64, z: f64, body: &Body) -> f64 {
    let along = y - body.dip[0] * x - body.dip[1] * z;
    let layer = (along / body.layer_ft + body.phase).floor() as i64;
    let contrast = LAYER_CONTRAST.sqrt();
    body.hardness
        * if layer.rem_euclid(2) == 0 {
            contrast
        } else {
            1.0 / contrast
        }
}

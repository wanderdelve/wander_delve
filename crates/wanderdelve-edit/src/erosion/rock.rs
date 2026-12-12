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
    /// From 0 to 1, how steeply `wavy_hardness` tilts its layers.
    pub tilt: f64,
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
        tilt: hashed(bi, bj, 7),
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

/// How far a layer's top wanders up and down, as a share of its thickness, and over how far.
const LAYER_WANDER: f64 = 0.8;
const LAYER_WANDER_FT: f64 = 300.0;
/// How thick layers are for `wavy_hardness`, feet, the thinnest of `BODY_LAYERS_FT` to the first
/// and the thickest to the second.
const THICK_LAYERS_FT: [f64; 2] = [60.0, 200.0];
/// The steepest `wavy_hardness` tilts a body's layers, degrees; most tilt gently.
const MOST_TILT_DEG: f64 = 45.0;
/// How far its layers bend up and down as they fold, feet, and over how far.
const FOLD_FT: f64 = 400.0;
const FOLD_WAVE_FT: f64 = 5000.0;

/// As `hardness`, but as rock in folded country: each body's layers thicker, tilted from flat to
/// `MOST_TILT_DEG`, the way its own, and bent as they fold, so their tilt drifts across it, and
/// each layer's top wandering up and down rather than lying in a plane. The ledges they leave are
/// bold and wind across a slope, and steep hard layers wear into ridges.
pub fn wavy_hardness(x: f64, y: f64, z: f64, body: &Body) -> f64 {
    let [thin, thick] = BODY_LAYERS_FT;
    let share = (body.layer_ft - thin) / (thick - thin);
    let layer_ft = THICK_LAYERS_FT[0] + (THICK_LAYERS_FT[1] - THICK_LAYERS_FT[0]) * share;
    let slope = (MOST_TILT_DEG * body.tilt * body.tilt).to_radians().tan();
    let toward = body.dip[1].atan2(body.dip[0]);
    let fold = FOLD_FT * fbm(x, z, SEED + 19, FOLD_WAVE_FT, 2);
    let wander = LAYER_WANDER * layer_ft * fbm(x, z, SEED + 17, LAYER_WANDER_FT, 3);
    let along = y + wander - fold - slope * (toward.cos() * x + toward.sin() * z);
    let layer = (along / layer_ft + body.phase).floor() as i64;
    let contrast = LAYER_CONTRAST.sqrt();
    body.hardness
        * if layer.rem_euclid(2) == 0 {
            contrast
        } else {
            1.0 / contrast
        }
}

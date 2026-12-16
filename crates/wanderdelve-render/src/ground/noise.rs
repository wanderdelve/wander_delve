//! The ground's noise, made as the old client makes it (`render/groundMaterial.js`): a tiling
//! 256 px square, speckle in red, soft blotches in green, and patches in blue for paint's patchy
//! looks, with the cuts that leave each share of the patches showing.

use std::sync::LazyLock;

use wanderdelve_ground::paint::PATCH_STEPS;

/// The noise's side, in pixels.
pub const SIZE: usize = 256;

/// A number from 0 to 1 for `n`, by `seed`.
pub fn hash(n: u32, seed: u32) -> f64 {
    let mut h = (n ^ seed).wrapping_mul(0x27d4_eb2d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x1656_67b1);
    h ^= h >> 13;
    f64::from(h) / 4_294_967_296.0
}

fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

/// Smooth value noise that wraps at the edges, summed over grid sizes `periods`, 0 to 1.
pub fn value_noise(size: usize, periods: &[u32], seed: u32) -> Vec<f32> {
    let mut out = vec![0f32; size * size];
    let (mut weight, mut total) = (1.0f64, 0.0f64);
    for &period in periods {
        let lattice: Vec<f64> = (0..period * period).map(|n| hash(n, seed + period)).collect();
        let at = |a: u32, b: u32| lattice[((b % period) * period + a % period) as usize];
        for y in 0..size {
            for x in 0..size {
                let u = x as f64 / size as f64 * f64::from(period);
                let v = y as f64 / size as f64 * f64::from(period);
                let (a, b) = (u.floor(), v.floor());
                let (fu, fv) = (smooth(u - a), smooth(v - b));
                let (a, b) = (a as u32, b as u32);
                let top = at(a, b) + (at(a + 1, b) - at(a, b)) * fu;
                let bottom = at(a, b + 1) + (at(a + 1, b + 1) - at(a, b + 1)) * fu;
                let k = y * size + x;
                out[k] = (f64::from(out[k]) + (top + (bottom - top) * fv) * weight) as f32;
            }
        }
        total += weight;
        weight *= 0.6;
    }
    for v in &mut out {
        *v = (f64::from(*v) / total) as f32;
    }
    out
}

/// Gradient noise that wraps at the edges, summed over grid sizes `periods`, 0 to 1. Its shapes
/// don't lean along the grid, so the edges of patches cut from it wander every way.
pub fn gradient_noise(size: usize, periods: &[u32], seed: u32) -> Vec<f32> {
    let mut out = vec![0f32; size * size];
    let fade = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let mut weight = 1.0f64;
    for &period in periods {
        let angles: Vec<f64> = (0..period * period)
            .map(|n| hash(n, seed + period) * std::f64::consts::PI * 2.0)
            .collect();
        let dot = |a: u32, b: u32, dx: f64, dy: f64| {
            let angle = angles[((b % period) * period + a % period) as usize];
            angle.cos() * dx + angle.sin() * dy
        };
        for y in 0..size {
            for x in 0..size {
                let u = x as f64 / size as f64 * f64::from(period);
                let v = y as f64 / size as f64 * f64::from(period);
                let (a, b) = (u.floor(), v.floor());
                let (fx, fy) = (u - a, v - b);
                let (a, b) = (a as u32, b as u32);
                let top = dot(a, b, fx, fy) + (dot(a + 1, b, fx - 1.0, fy) - dot(a, b, fx, fy)) * fade(fx);
                let bottom = dot(a, b + 1, fx, fy - 1.0)
                    + (dot(a + 1, b + 1, fx - 1.0, fy - 1.0) - dot(a, b + 1, fx, fy - 1.0)) * fade(fx);
                let k = y * size + x;
                out[k] = (f64::from(out[k]) + (top + (bottom - top) * fade(fy)) * weight) as f32;
            }
        }
        weight *= 0.5;
    }
    let low = out.iter().copied().fold(f32::INFINITY, f32::min);
    let high = out.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    for v in &mut out {
        *v = ((f64::from(*v) - f64::from(low)) / (f64::from(high) - f64::from(low))) as f32;
    }
    out
}

/// The noise, RGBA bytes in row order.
pub static DETAIL: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let blotch = value_noise(SIZE, &[8, 16, 32], 0x9e37_79b9);
    let speck = value_noise(SIZE, &[32, 64, 128], 0x85eb_ca6b);
    let patches = gradient_noise(SIZE, &[8, 16, 32], 0x27d4_eb2f);
    let byte = |v: f32| (f64::from(v) * 255.0) as u8;
    (0..SIZE * SIZE)
        .flat_map(|k| [byte(speck[k]), byte(blotch[k]), byte(patches[k]), 255])
        .collect()
});

/// The stock noise's cuts.
pub static CUTS: LazyLock<[f32; PATCH_STEPS as usize + 1]> = LazyLock::new(|| patch_cuts(&DETAIL));

/// The patch noise's value that `share` of it is over, for each share in 63rds.
pub fn patch_cuts(detail: &[u8]) -> [f32; PATCH_STEPS as usize + 1] {
    let mut sorted: Vec<f32> = detail.chunks(4).map(|px| f32::from(px[2]) / 255.0).collect();
    sorted.sort_by(f32::total_cmp);
    std::array::from_fn(|s| {
        let at = ((1.0 - s as f64 / f64::from(PATCH_STEPS)) * sorted.len() as f64).floor() as usize;
        sorted[at.min(sorted.len() - 1)]
    })
}

/// Each level of `rgba`, `side` square, halved till it's a pixel, each pixel the mean of four.
pub fn mips(rgba: &[u8], side: usize) -> Vec<Vec<u8>> {
    let mut levels = vec![rgba.to_vec()];
    let mut side = side;
    while side > 1 {
        let above = levels.last().expect("one level at least");
        let half = side / 2;
        let mut level = vec![0u8; half * half * 4];
        for y in 0..half {
            for x in 0..half {
                for c in 0..4 {
                    let at =
                        |dx: usize, dy: usize| u32::from(above[((2 * y + dy) * side + 2 * x + dx) * 4 + c]);
                    let sum = at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1);
                    level[(y * half + x) * 4 + c] = ((sum + 2) / 4) as u8;
                }
            }
        }
        levels.push(level);
        side = half;
    }
    levels
}

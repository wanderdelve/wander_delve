//! Fine wear on a grid of ground heights (the old editor's `v2/droplets.js`): drops of rain run
//! down the ground one at a time, each picking up ground where it's moving fast and carrying less
//! than it can, and setting it down where it slows or climbs, so shallow rills cut down the slopes,
//! join and fan out at their feet (Beyer 2015). It's a finish a few feet deep, not a valley cutter.
//!
//! A drop starts on a random cell, the same each time for a grid's place. Each step it moves a
//! cell's length downhill, keeping some of the way it was going, wearing ground from the cells
//! within `RADIUS` while it carries less than it can, and setting it down when it carries more or
//! climbs. Then gully walls left steeper than they hold slide back, eased in by `weight`.

use super::eroder::{Grid, settle};
use super::noise::Mulberry;

const DROPS_PER_CELL: f64 = 0.5;
const SCALE_FT: f64 = 500.0;
const INERTIA: f64 = 0.05;
const CAPACITY: f64 = 4.0;
const MIN_CAPACITY: f64 = 0.01;
const ERODE: f64 = 0.3;
const DEPOSIT: f64 = 0.3;
const EVAPORATE: f64 = 0.01;
const GRAVITY: f64 = 4.0;
const LIFE: usize = 30;
const RADIUS: i64 = 3;
const EDGE_CELLS: f64 = 12.0;
const SEED: u32 = 0x7a3d_91e5;

/// `grid` worn, each cell as much as `weight` lets it, gullies sliding back to `hold` (rise over
/// run, each cell's).
pub fn wear(grid: &Grid, weight: &[f64], hold: &[f64]) -> Vec<f64> {
    let (nx, nz) = (grid.nx, grid.nz);
    let n = nx * nz;
    if nx < 2 || nz < 2 {
        return grid.heights.clone();
    }
    let mut h: Vec<f64> = grid.heights.iter().map(|v| v / SCALE_FT).collect();
    // Drops leave at the edge carrying what they wore, so nothing within reach of it changes, and
    // the wear eases in over EDGE_CELLS past that.
    let mut w = weight.to_vec();
    for j in 0..nz {
        for i in 0..nx {
            let out = i.min(j).min(nx - 1 - i).min(nz - 1 - j) as f64 - RADIUS as f64 - 1.0;
            w[j * nx + i] *= (out / EDGE_CELLS).clamp(0.0, 1.0);
        }
    }
    let brush = brush_of(RADIUS);
    let seed = SEED
        ^ ((grid.x0 as i32).wrapping_mul(0x27d4_eb2d) ^ (grid.z0 as i32).wrapping_mul(0x1656_67b1)) as u32;
    let mut random = Mulberry::new(seed);
    let total = (n as f64 * DROPS_PER_CELL).round() as usize;
    for _ in 0..total {
        let x = random.draw() * (nx - 1) as f64;
        let z = random.draw() * (nz - 1) as f64;
        run(&mut h, &w, nx, nz, &brush, x, z);
    }
    for k in 0..n {
        h[k] = if w[k] == 0.0 {
            grid.heights[k]
        } else {
            h[k] * SCALE_FT
        };
    }
    settle(&mut h, weight, nx, nz, grid.cell, hold);
    h
}

/// The height and its slope at (i + u, j + v), from the four cells round it.
fn sample(h: &[f64], nx: usize, i: usize, j: usize, u: f64, v: f64) -> (f64, f64, f64) {
    let k = j * nx + i;
    let (a, b, c, d) = (h[k], h[k + 1], h[k + nx], h[k + nx + 1]);
    (
        a * (1.0 - u) * (1.0 - v) + b * u * (1.0 - v) + c * (1.0 - u) * v + d * u * v,
        (b - a) * (1.0 - v) + (d - c) * v,
        (c - a) * (1.0 - u) + (d - b) * u,
    )
}

/// One drop's run from (x, z), in cells.
fn run(h: &mut [f64], w: &[f64], nx: usize, nz: usize, brush: &[(i64, i64, f64)], mut x: f64, mut z: f64) {
    let (mut dx, mut dz, mut speed, mut water, mut sediment) = (0.0, 0.0, 1.0, 1.0, 0.0);
    for _ in 0..LIFE {
        let (i, j) = (x.floor() as usize, z.floor() as usize);
        let (u, v) = (x - i as f64, z - j as f64);
        let (height, gx, gz) = sample(h, nx, i, j, u, v);
        dx = dx * INERTIA - gx * (1.0 - INERTIA);
        dz = dz * INERTIA - gz * (1.0 - INERTIA);
        let length = dx.hypot(dz);
        if length == 0.0 {
            return;
        }
        (dx, dz) = (dx / length, dz / length);
        let (x1, z1) = (x + dx, z + dz);
        if x1 < 0.0 || z1 < 0.0 || x1 >= (nx - 1) as f64 || z1 >= (nz - 1) as f64 {
            return;
        }
        let (fi, fj) = (x1.floor() as usize, z1.floor() as usize);
        let fall = sample(h, nx, fi, fj, x1 - fi as f64, z1 - fj as f64).0 - height;
        let capacity = (-fall * speed * water * CAPACITY).max(MIN_CAPACITY);
        if sediment > capacity || fall > 0.0 {
            let amount = if fall > 0.0 {
                fall.min(sediment)
            } else {
                (sediment - capacity) * DEPOSIT
            };
            sediment -= amount;
            let k = j * nx + i;
            h[k] += amount * (1.0 - u) * (1.0 - v) * w[k];
            h[k + 1] += amount * u * (1.0 - v) * w[k + 1];
            h[k + nx] += amount * (1.0 - u) * v * w[k + nx];
            h[k + nx + 1] += amount * u * v * w[k + nx + 1];
        } else {
            let amount = ((capacity - sediment) * ERODE).min(-fall);
            for &(bi, bj, share) in brush {
                let (a, b) = (i as i64 + bi, j as i64 + bj);
                if a < 0 || b < 0 || a >= nx as i64 || b >= nz as i64 {
                    continue;
                }
                let k = b as usize * nx + a as usize;
                let taken = amount * share * w[k];
                h[k] -= taken;
                sediment += taken;
            }
        }
        speed = (speed * speed - fall * GRAVITY).max(0.0).sqrt();
        water *= 1.0 - EVAPORATE;
        (x, z) = (x1, z1);
    }
}

/// The cells within `radius` of a drop's cell, with their shares, more the nearer, adding to 1.
fn brush_of(radius: i64) -> Vec<(i64, i64, f64)> {
    let mut cells = Vec::new();
    for dj in -radius..=radius {
        for di in -radius..=radius {
            let d = (di as f64).hypot(dj as f64);
            if d < radius as f64 {
                cells.push((di, dj, radius as f64 - d));
            }
        }
    }
    let sum: f64 = cells.iter().map(|c| c.2).sum();
    cells.into_iter().map(|(a, b, s)| (a, b, s / sum)).collect()
}

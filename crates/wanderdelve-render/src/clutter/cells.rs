//! A drawn tile's cells as the clutter rules read them (`place.rs`): each one's mean height, slope,
//! terrain and water, or the water near it, as the old client's `create/clutter.js` reads them from
//! its renditions (`nearWater`).

use wanderdelve_ground::{CELL_CORNERS, CELL_FT, DrawnTile, TILE_CELLS, WATER_TYPES};

use super::place::{Cell, Water};

/// The sea's water type.
const SEA_TYPE: u8 = 0;

/// How far from water, in cells, ground can be shore.
pub const SHORE_CELLS: usize = 2;

/// Water type `kind` runs.
fn running(kind: u8) -> bool {
    WATER_TYPES.get(kind as usize) == Some(&"river")
}

/// A cell's slope in degrees, from its corners' heights, as the old client's `slopeOf`.
pub fn slope_of(nw: f64, ne: f64, sw: f64, se: f64, width: f64) -> f64 {
    let dx = (ne - nw + se - sw) / 2.0;
    let dz = (sw - nw + se - ne) / 2.0;
    (dx.hypot(dz) / width).atan().to_degrees()
}

/// The highest water within SHORE_CELLS of each of the tile's cells, along rows then columns:
/// of all water, of running water, and of water not the sea, or all water where there's no sea
/// near. NaN where there's none. `water_at(i, j)` gives the level and type of the water in cell
/// (i, j) counted from the tile's, which may be off it, or None where it's dry.
pub fn near_water(own: &DrawnTile, mut water_at: impl FnMut(i64, i64) -> Option<(f32, u8)>) -> [Vec<f32>; 3] {
    let n = TILE_CELLS;
    let r = SHORE_CELLS;
    let side = n + 2 * r;
    let nan = || vec![f32::NAN; side * side];
    let (mut grid, mut runs, mut inland) = (nan(), nan(), nan());
    let has_own = own.level.as_ref().is_some_and(|l| l.iter().any(|v| !v.is_nan()));
    let (mut any, mut sea_near) = (has_own, false);
    for j in 0..side {
        for i in 0..side {
            let (ci, cj) = (i as i64 - r as i64, j as i64 - r as i64);
            let inside = ci >= 0 && cj >= 0 && ci < n as i64 && cj < n as i64;
            if inside && !has_own {
                continue;
            }
            let Some((level, kind)) = water_at(ci, cj) else {
                continue;
            };
            let k = j * side + i;
            grid[k] = level;
            if running(kind) {
                runs[k] = level;
            }
            if kind == SEA_TYPE {
                sea_near = true;
            } else {
                inland[k] = level;
            }
            any = true;
        }
    }
    if !any {
        return [
            vec![f32::NAN; n * n],
            vec![f32::NAN; n * n],
            vec![f32::NAN; n * n],
        ];
    }
    let most = |from: &[f32], at: usize, step: usize| {
        let mut best = f32::NAN;
        for d in 0..=2 * r {
            let v = from[at + d * step - r * step];
            if !v.is_nan() && (best.is_nan() || v > best) {
                best = v;
            }
        }
        best
    };
    let spread = |from: &[f32]| {
        let mut rows = vec![f32::NAN; side * side];
        for j in 0..side {
            for i in r..side - r {
                rows[j * side + i] = most(from, j * side + i, 1);
            }
        }
        let mut out = vec![f32::NAN; n * n];
        for j in 0..n {
            for i in 0..n {
                out[j * n + i] = most(&rows, (j + r) * side + i + r, side);
            }
        }
        out
    };
    let near = spread(&grid);
    let inland = if sea_near { spread(&inland) } else { near.clone() };
    [near, spread(&runs), inland]
}

/// Cell (i, j) of `tile`, with `near` as near_water gives it.
pub fn cell(tile: &DrawnTile, near: &[Vec<f32>; 3], i: usize, j: usize) -> Cell {
    let c = CELL_CORNERS;
    let h = |i: usize, j: usize| f64::from(tile.heights[j * c + i]);
    let (nw, ne, sw, se) = (h(i, j), h(i + 1, j), h(i, j + 1), h(i + 1, j + 1));
    let k = j * TILE_CELLS + i;
    let level = tile.level.as_ref().map_or(f32::NAN, |l| l[k]);
    let water = if !level.is_nan() {
        let kind = tile.kind.get(k).copied().unwrap_or(0);
        Some(Water {
            wet: true,
            level: f64::from(level),
            kind: Some(kind),
            running: running(kind),
            sea: false,
        })
    } else if near[0][k].is_nan() {
        None
    } else {
        Some(Water {
            wet: false,
            level: f64::from(near[0][k]),
            kind: None,
            running: !near[1][k].is_nan(),
            sea: near[2][k].is_nan(),
        })
    };
    Cell {
        height: (nw + ne + sw + se) / 4.0,
        slope: slope_of(nw, ne, sw, se, CELL_FT),
        biome: tile.terrain.get(k).copied().unwrap_or(0) as usize,
        water,
    }
}

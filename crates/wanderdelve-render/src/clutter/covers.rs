//! What keeps clutter off the ground: level slabs cover the cells they lie over any of, and
//! nothing grows in those cells, as the old client has it (`create/covers.js`). The ground itself
//! is drawn and walked on under slabs too.

use std::collections::HashSet;

use wanderdelve_ground::{CELL_FT, Slab, TILE_CELLS, TILE_FT};

/// How far, in feet, a slab's top may rise across it and still be level.
const LEVEL: f64 = 0.01;

/// A level slab's outline from above, [x, z] each, or None for one that isn't level.
pub fn covering(slab: &Slab) -> Option<Vec<[f64; 2]>> {
    let top = slab.face(&slab.outline);
    let ys = top.iter().map(|p| p[1]);
    let (lo, hi) = ys.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), y| {
        (lo.min(y), hi.max(y))
    });
    (hi - lo <= LEVEL).then(|| top.iter().map(|p| [p[0], p[2]]).collect())
}

/// An outline's bounds, [x0, z0, x1, z1].
fn bounds(outline: &[[f64; 2]]) -> [f64; 4] {
    outline.iter().fold(
        [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY],
        |[x0, z0, x1, z1], p| [x0.min(p[0]), z0.min(p[1]), x1.max(p[0]), z1.max(p[1])],
    )
}

/// The outlines `slabs` cover tile (tx, tz) with, as `covering` has them.
pub fn covers_over(slabs: &[Slab], tx: i64, tz: i64) -> Vec<Vec<[f64; 2]>> {
    let (x0, z0) = (tx as f64 * TILE_FT, tz as f64 * TILE_FT);
    let (x1, z1) = (x0 + TILE_FT, z0 + TILE_FT);
    slabs
        .iter()
        .filter_map(covering)
        .filter(|outline| {
            let [ox0, oz0, ox1, oz1] = bounds(outline);
            ox0 < x1 && ox1 > x0 && oz0 < z1 && oz1 > z0
        })
        .collect()
}

/// The indexes of tile (tx, tz)'s cells, j * TILE_CELLS + i, that the outlines `covers` cover any
/// of.
pub fn covered_cells(covers: &[Vec<[f64; 2]>], tx: i64, tz: i64) -> HashSet<usize> {
    let mut cells = HashSet::new();
    let (x0, z0) = (tx as f64 * TILE_FT, tz as f64 * TILE_FT);
    let last = TILE_CELLS as i64 - 1;
    let cell = |v: f64| (v / CELL_FT).floor() as i64;
    for outline in covers {
        let [ox0, oz0, ox1, oz1] = bounds(outline);
        let (i0, i1) = (cell(ox0 - x0).max(0), cell(ox1 - x0).min(last));
        let (j0, j1) = (cell(oz0 - z0).max(0), cell(oz1 - z0).min(last));
        for j in j0..=j1 {
            for i in i0..=i1 {
                if overlaps(outline, x0 + i as f64 * CELL_FT, z0 + j as f64 * CELL_FT) {
                    cells.insert(j as usize * TILE_CELLS + i as usize);
                }
            }
        }
    }
    cells
}

/// Whether the polygon covers any of the cell with its northwest corner at (x, z), beyond touching
/// its edge.
fn overlaps(polygon: &[[f64; 2]], x: f64, z: f64) -> bool {
    let square = [
        [x, z],
        [x + CELL_FT, z],
        [x + CELL_FT, z + CELL_FT],
        [x, z + CELL_FT],
    ];
    if inside(polygon, [x + CELL_FT / 2.0, z + CELL_FT / 2.0]) {
        return true;
    }
    if polygon
        .iter()
        .any(|&[px, pz]| px > x && px < x + CELL_FT && pz > z && pz < z + CELL_FT)
    {
        return true;
    }
    let n = polygon.len();
    (0..n).any(|k| (0..4).any(|m| crosses(polygon[k], polygon[(k + 1) % n], square[m], square[(m + 1) % 4])))
}

/// Whether the polygon holds the point.
pub fn inside(polygon: &[[f64; 2]], [x, z]: [f64; 2]) -> bool {
    let mut into = false;
    let mut m = polygon.len().wrapping_sub(1);
    for n in 0..polygon.len() {
        let ([ax, az], [bx, bz]) = (polygon[n], polygon[m]);
        if (az > z) != (bz > z) && x < (bx - ax) * (z - az) / (bz - az) + ax {
            into = !into;
        }
        m = n;
    }
    into
}

/// Whether segments pq and rs cross, not counting where they only touch.
fn crosses(p: [f64; 2], q: [f64; 2], r: [f64; 2], s: [f64; 2]) -> bool {
    let side = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
        let v = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if v > 0.0 {
            1
        } else if v < 0.0 {
            -1
        } else {
            0
        }
    };
    side(p, q, r) * side(p, q, s) < 0 && side(r, s, p) * side(r, s, q) < 0
}

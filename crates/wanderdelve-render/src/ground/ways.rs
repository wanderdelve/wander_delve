//! A tile's roads and worn ground, made ready to draw. Near, the ground's shader draws each along
//! its line (`passes/ground.wgsl`), as the old client does (`render/groundMaterial.js`), but with
//! its lines binned by the 32 ft square they come near, so a pixel looks at only a few. Afar, they
//! colour the tile's cells by how much of each they cover.

use wanderdelve_ground::road_cells::{RoadLine, WAY_EDGE_FT, Ways, WornShape};
use wanderdelve_ground::{CELL_FT, TILE_CELLS, TILE_FT};

use crate::ground::colors::{linear, to_byte};

/// How many bins a tile has a side.
pub const BINS: usize = 16;
const BIN_FT: f32 = TILE_FT as f32 / BINS as f32;

/// How much of a footpath, trail and road shows, on average, and its colour, linear, from afar.
const ROAD_FAR: [(f32, [f32; 3]); 3] = [
    (0.2, [0.28, 0.186, 0.102]),
    (0.5, [0.28, 0.186, 0.102]),
    (1.0, [0.35, 0.245, 0.149]),
];
/// And packed earth, trodden grass and cobbles.
const WORN_FAR: [(f32, [f32; 3]); 3] = [
    (1.0, [0.30, 0.20, 0.114]),
    (0.5, [0.30, 0.20, 0.114]),
    (1.0, [0.40, 0.36, 0.31]),
];
/// How many spots a side a cell's looked at to see how much of it's covered.
const SPOTS: usize = 4;

/// One line as the shader reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Line {
    /// Where it runs from and to, in feet from the tile's corner.
    pub ends: [f32; 4],
    /// A road's: 0, half its width at each end, and its kind: 0 a footpath, 1 a trail, 2 a road. A
    /// worn area's edge's: 1 and its surface's place, its fray, and which area it's of, from 0.
    pub about: [f32; 4],
}

/// A tile's lines: each bin's first and how many, row by row, then the lines, a bin's roads
/// first and then each worn area's edges together.
#[derive(Clone, Debug, PartialEq)]
pub struct Binned {
    pub bins: Vec<[u32; 2]>,
    pub lines: Vec<Line>,
}

/// Whether the line from a to b, `reach` wide either side, comes into the box of bin (i, j).
fn near(a: [f32; 2], b: [f32; 2], reach: f32, i: usize, j: usize) -> bool {
    let (x, z) = (i as f32 * BIN_FT, j as f32 * BIN_FT);
    a[0].min(b[0]) - reach <= x + BIN_FT
        && a[0].max(b[0]) + reach >= x
        && a[1].min(b[1]) - reach <= z + BIN_FT
        && a[1].max(b[1]) + reach >= z
}

/// A worn area's edges that matter to bin (i, j): those near it, and those east of it in its rows,
/// which tell whether a spot in it is inside.
fn edges(w: &WornShape, i: usize, j: usize) -> impl Iterator<Item = [[f32; 2]; 2]> + '_ {
    // The edge wanders its fray either way, and stones thin out over as far again.
    let reach = 2.0 * w.fray + WAY_EDGE_FT as f32;
    let (x, z) = (i as f32 * BIN_FT, j as f32 * BIN_FT);
    (0..w.outline.len())
        .map(|k| [w.outline[k], w.outline[(k + 1) % w.outline.len()]])
        .filter(move |[a, b]| {
            let east = a[0].max(b[0]) >= x && a[1].min(b[1]) <= z + BIN_FT && a[1].max(b[1]) >= z;
            east || near(*a, *b, reach, i, j)
        })
}

/// A tile's roads and worn areas in bins.
pub fn binned(ways: &Ways) -> Binned {
    let mut out = Binned {
        bins: Vec::with_capacity(BINS * BINS),
        lines: Vec::new(),
    };
    for j in 0..BINS {
        for i in 0..BINS {
            let first = out.lines.len();
            for r in &ways.roads {
                let [a, b] = r.ends;
                if near(a, b, r.half[0].max(r.half[1]) + WAY_EDGE_FT as f32, i, j) {
                    out.lines.push(Line {
                        ends: [a[0], a[1], b[0], b[1]],
                        about: [0.0, r.half[0], r.half[1], f32::from(r.kind)],
                    });
                }
            }
            for (n, w) in ways.worn.iter().enumerate() {
                out.lines.extend(edges(w, i, j).map(|[a, b]| Line {
                    ends: [a[0], a[1], b[0], b[1]],
                    about: [1.0 + f32::from(w.surface), w.fray, n as f32, 0.0],
                }));
            }
            out.bins.push([first as u32, (out.lines.len() - first) as u32]);
        }
    }
    out
}

/// How far (x, z) is from the line from a to b, and how far along it its nearest point is, 0 to 1.
fn from_line([a, b]: [[f32; 2]; 2], x: f32, z: f32) -> (f32, f32) {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let along = ((x - a[0]) * dx + (z - a[1]) * dz) / (dx * dx + dz * dz).max(1e-4);
    let t = along.clamp(0.0, 1.0);
    ((a[0] + dx * t - x).hypot(a[1] + dz * t - z), t)
}

/// The kind of the road (x, z) is furthest inside, or None off them all.
fn road_at(roads: &[RoadLine], x: f32, z: f32) -> Option<u8> {
    roads
        .iter()
        .map(|r| {
            let (d, t) = from_line(r.ends, x, z);
            (r.half[0] + (r.half[1] - r.half[0]) * t - d, r.kind)
        })
        .filter(|(inward, _)| *inward >= 0.0)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, kind)| kind)
}

fn inside(outline: &[[f32; 2]], x: f32, z: f32) -> bool {
    let mut odd = false;
    for k in 0..outline.len() {
        let ([ax, az], [bx, bz]) = (outline[k], outline[(k + 1) % outline.len()]);
        if (az > z) != (bz > z) && x < ax + (z - az) * (bx - ax) / (bz - az) {
            odd = !odd;
        }
    }
    odd
}

/// Colours a tile's cells, sRGB bytes row by row, by how much of each its roads and worn areas
/// cover.
pub fn colour(ways: &Ways, cells: &mut [[u8; 3]]) {
    let cell = CELL_FT as f32;
    for j in 0..TILE_CELLS {
        for i in 0..TILE_CELLS {
            let (x0, z0) = (i as f32 * cell, j as f32 * cell);
            let over = |points: &[[f32; 2]], reach: f32| {
                let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
                for p in points {
                    (lo[0], lo[1]) = (lo[0].min(p[0]), lo[1].min(p[1]));
                    (hi[0], hi[1]) = (hi[0].max(p[0]), hi[1].max(p[1]));
                }
                lo[0] - reach <= x0 + cell
                    && hi[0] + reach >= x0
                    && lo[1] - reach <= z0 + cell
                    && hi[1] + reach >= z0
            };
            let roads: Vec<RoadLine> = ways
                .roads
                .iter()
                .filter(|r| over(&r.ends, r.half[0].max(r.half[1])))
                .copied()
                .collect();
            let worn: Vec<&WornShape> = ways.worn.iter().filter(|w| over(&w.outline, 0.0)).collect();
            if roads.is_empty() && worn.is_empty() {
                continue;
            }
            let own = cells[j * TILE_CELLS + i].map(linear);
            let mut sum = [0f32; 3];
            for n in 0..SPOTS * SPOTS {
                let at = |k: usize| (k as f32 + 0.5) * cell / SPOTS as f32;
                let (x, z) = (x0 + at(n % SPOTS), z0 + at(n / SPOTS));
                let mut color = own;
                let mut lay = |(share, over): (f32, [f32; 3])| {
                    color = std::array::from_fn(|c| color[c] + (over[c] - color[c]) * share);
                };
                if let Some(kind) = road_at(&roads, x, z) {
                    lay(ROAD_FAR[usize::from(kind)]);
                }
                for w in worn.iter().filter(|w| inside(&w.outline, x, z)) {
                    lay(WORN_FAR[usize::from(w.surface)]);
                }
                sum = std::array::from_fn(|c| sum[c] + color[c]);
            }
            cells[j * TILE_CELLS + i] = sum.map(|v| to_byte(v / (SPOTS * SPOTS) as f32));
        }
    }
}

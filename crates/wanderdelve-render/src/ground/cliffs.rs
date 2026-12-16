//! Cliff faces drawn broken, as the old client draws them (`render/cliffFaces.js`): a tile's cells
//! steeper than `RESHAPE_DEG` are split finer and pushed in and out across the face, so a wall
//! shows ledges, fissures and broken facets where its heights alone give it a plane. Every corner
//! of a steep cell is pushed, and the cells round them are drawn split too, to bend to meet them;
//! corners touching no steep cell, the tile's edges, and the edges of the cells cave mouths reach
//! stay where the ground has them, so nothing cracks. Drawing only: walking keeps the real heights.
//!
//! - Ledges: bands 1 to 2 ft out, 20 to 60 ft long and 4 to 8 ft tall, at random heights, each
//!   sloping back into the face at its top so it doesn't read as somewhere to stand.
//! - Fissures: grooves 2 to 5 ft in and wide, each running only part of the face's height.
//! - Breaks: broad angular facets a few feet in and out.

use std::collections::HashMap;

use wanderdelve_ground::{CELL_CORNERS, CELL_FT, MouthPieces, TILE_CELLS};

use crate::ground::loader::BORDERED;

/// Pushed from the first, fully from the second, in degrees.
pub const RESHAPE_DEG: [f64; 2] = [55.0, 65.0];
/// The least and most slices a cell's column or row is split into, enough that none rises more
/// than `STEP_FT` across.
pub const SPLIT: usize = 2;
pub const MOST_SPLIT: usize = 12;
const STEP_FT: f64 = 6.0;
const SEED: i32 = 0x5c1ff;
const LEDGE_SQUARE_FT: f64 = 40.0;
const LEDGE_BAND_FT: f64 = 18.0;
const LEDGE_CHANCE: f64 = 0.55;
const LEDGE_LONG_FT: [f64; 2] = [20.0, 60.0];
const LEDGE_TALL_FT: [f64; 2] = [4.0, 8.0];
const LEDGE_DEPTH_FT: [f64; 2] = [1.0, 2.0];
const LEDGE_SLOPE: f64 = 0.5;
const FISSURE_SQUARE_FT: f64 = 28.0;
const FISSURE_CHANCE: f64 = 0.5;
const FISSURE_WIDE_FT: [f64; 2] = [2.0, 5.0];
const FISSURE_DEPTH_FT: [f64; 2] = [2.0, 5.0];
const BREAK_FT: f64 = 3.0;
const BREAK_WAVE_FT: f64 = 22.0;

/// A steady number in [0, 1) for a lattice point, as the old client's `hash2`.
pub fn hash2(ix: i32, iz: i32, seed: i32) -> f64 {
    let mut h = (ix as u32).wrapping_mul(0x27d4_eb2d) ^ (iz as u32).wrapping_mul(0x1656_67b1) ^ seed as u32;
    h = (h ^ (h >> 15)).wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 13)).wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    f64::from(h) / 4_294_967_296.0
}

/// A float as the old client's `| 0` makes it an integer.
fn int(v: f64) -> i32 {
    v as i64 as i32
}

/// Smooth noise in [-1, 1] with features about one unit apart.
pub fn value_noise(x: f64, z: f64, seed: i32) -> f64 {
    let fade = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (ix, iz) = (x.floor(), z.floor());
    let (u, v) = (fade(x - ix), fade(z - iz));
    let (ix, iz) = (int(ix), int(iz));
    let a = hash2(ix, iz, seed);
    let b = hash2(ix.wrapping_add(1), iz, seed);
    let c = hash2(ix, iz.wrapping_add(1), seed);
    let d = hash2(ix.wrapping_add(1), iz.wrapping_add(1), seed);
    (a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v) * 2.0 - 1.0
}

/// Angular noise in [-0.5, 0.5]: random heights on a triangle grid about `wavelength` apart,
/// joined by flat planes, so a surface breaks into facets.
pub fn facets(x: f64, z: f64, seed: i32, wavelength: f64) -> f64 {
    let skew = (3f64.sqrt() - 1.0) / 2.0;
    let s = (x + z) / wavelength * skew;
    let (u, v) = (x / wavelength + s, z / wavelength + s);
    let (i, j) = (u.floor(), v.floor());
    let (fu, fv) = (u - i, v - j);
    let (i, j) = (int(i), int(j));
    let corner = |di: i32, dj: i32| hash2(i.wrapping_add(di), j.wrapping_add(dj), seed) - 0.5;
    if fu > fv {
        corner(0, 0) * (1.0 - fu) + corner(1, 0) * (fu - fv) + corner(1, 1) * fv
    } else {
        corner(0, 0) * (1.0 - fv) + corner(0, 1) * (fv - fu) + corner(1, 1) * fu
    }
}

fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn between([low, high]: [f64; 2], t: f64) -> f64 {
    low + (high - low) * t
}

/// A steady number, 0 to 1, for lattice point (i, j, k) and `salt`.
fn pick(i: i32, j: i32, k: i32, salt: i32) -> f64 {
    hash2(
        i.wrapping_mul(73_856_093) ^ k.wrapping_mul(19_349_663),
        j,
        SEED.wrapping_add(salt.wrapping_mul(977)),
    )
}

/// How far out a ledge pushes the face at world (x, y, z), the most of those round it.
fn ledge_at(x: f64, y: f64, z: f64) -> f64 {
    let (i0, j0, k0) = (
        int((x / LEDGE_SQUARE_FT).floor()),
        int((z / LEDGE_SQUARE_FT).floor()),
        int((y / LEDGE_BAND_FT).floor()),
    );
    let mut out: f64 = 0.0;
    for k in k0 - 1..=k0 + 1 {
        for j in j0 - 1..=j0 + 1 {
            for i in i0 - 1..=i0 + 1 {
                if pick(i, j, k, 1) > LEDGE_CHANCE {
                    continue;
                }
                let top = (f64::from(k) + pick(i, j, k, 2)) * LEDGE_BAND_FT;
                let tall = between(LEDGE_TALL_FT, pick(i, j, k, 3));
                if y > top || y < top - tall {
                    continue;
                }
                let half = between(LEDGE_LONG_FT, pick(i, j, k, 4)) / 2.0;
                let cx = (f64::from(i) + pick(i, j, k, 5)) * LEDGE_SQUARE_FT;
                let cz = (f64::from(j) + pick(i, j, k, 6)) * LEDGE_SQUARE_FT;
                if (x - cx).abs() > half || (z - cz).abs() > half {
                    continue;
                }
                let depth = between(LEDGE_DEPTH_FT, pick(i, j, k, 7));
                out = out.max(depth * ((top - y) / (tall * LEDGE_SLOPE)).min(1.0));
            }
        }
    }
    out
}

/// How far in a fissure pushes the face at world (x, y, z), the most of those round it.
fn fissure_at(x: f64, y: f64, z: f64) -> f64 {
    let (i0, j0) = (
        int((x / FISSURE_SQUARE_FT).floor()),
        int((z / FISSURE_SQUARE_FT).floor()),
    );
    let mut deep: f64 = 0.0;
    for j in j0 - 1..=j0 + 1 {
        for i in i0 - 1..=i0 + 1 {
            if pick(i, j, 0, 11) > FISSURE_CHANCE {
                continue;
            }
            let half = between(FISSURE_WIDE_FT, pick(i, j, 0, 12)) / 2.0;
            let cx = (f64::from(i) + pick(i, j, 0, 13)) * FISSURE_SQUARE_FT;
            let cz = (f64::from(j) + pick(i, j, 0, 14)) * FISSURE_SQUARE_FT;
            // A cross, so a wall either way crosses it.
            if (x - cx).abs() > half && (z - cz).abs() > half {
                continue;
            }
            if (x - cx).abs() > FISSURE_SQUARE_FT / 2.0 || (z - cz).abs() > FISSURE_SQUARE_FT / 2.0 {
                continue;
            }
            // Only part of the height.
            let along = f64::from(i) * 7.3 + f64::from(j) * 3.1;
            if value_noise(y / 30.0, along, SEED + 15) < -0.1 {
                continue;
            }
            deep = deep.max(between(FISSURE_DEPTH_FT, pick(i, j, 0, 16)));
        }
    }
    deep
}

/// How far the face is pushed out at world (x, y, z), in feet, less for in.
pub fn cliff_push(x: f64, y: f64, z: f64) -> f64 {
    let breaks = BREAK_FT * (facets(x, y, SEED + 8, BREAK_WAVE_FT) + facets(z, y, SEED + 9, BREAK_WAVE_FT));
    let ledge = ledge_at(x, y, z);
    (if ledge > 0.0 { ledge } else { -fissure_at(x, y, z) }) + breaks
}

/// A corner of a broken face's triangle, as the shader reads it. The shader eases its push and
/// face's slope away with distance, to nothing before any cell it's a corner of stops being drawn
/// broken, so it meets the ground there exactly.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct CliffVertex {
    /// Its tile's northwest corner in the world, and its height on the ground: the shader adds
    /// `local` to the one as the ground does, so the corners they share are the same to the bit.
    pub origin: [f32; 2],
    pub height: f32,
    /// How far it's pushed, in the world.
    pub push: [f32; 3],
    /// Its normal pushed, broken into its face's, and the ground's own there.
    pub normal: [f32; 3],
    pub smooth: [f32; 3],
    /// Where it is across its tile, in feet, before it's pushed.
    pub local: [f32; 2],
    /// Whether it's on its triangle's cell's west, east, north and south edges, a bit each, for
    /// the cells it's shared with; then the cell's column and row, 6 bits each.
    pub cell: u32,
    /// Its tile's layer in the ground's arrays, set as it's put on the GPU.
    pub layer: u32,
}

impl CliffVertex {
    /// Where it's drawn, pushed all the way.
    pub fn at(&self) -> [f32; 3] {
        [
            self.origin[0] + self.local[0] + self.push[0],
            self.height + self.push[1],
            self.origin[1] + self.local[1] + self.push[2],
        ]
    }
}

/// A cell's middle's height and how far its corners are from its middle, for the cells broken
/// faces draw, and `NOT_BROKEN` for the rest.
pub type CellReach = [f32; 2];
pub const NOT_BROKEN: CellReach = [0.0, -1.0];

/// A tile's broken faces: the cells they draw, which the ground leaves out, each cell's reach in
/// row order, and their triangles' corners, three a triangle.
pub struct CliffFaces {
    pub cells: Vec<usize>,
    pub reach: Vec<CellReach>,
    pub corners: Vec<CliffVertex>,
}

/// The broken faces of a tile whose northwest corner is at world (x0, z0), from its corner heights
/// with their border (`BORDERED` square), or None where it has no steep cells. The cells in `mouths`,
/// which cave mouths reach, are left to their own pieces, and the faces beside them meet those.
pub fn cliff_faces(heights: &[f32], mouths: &[usize], x0: f64, z0: f64) -> Option<CliffFaces> {
    let cells = TILE_CELLS;
    let side = CELL_CORNERS;
    let cell_ft = CELL_FT;
    let y = |i: i64, j: i64| f64::from(heights[((j + 1) * BORDERED as i64 + i + 1) as usize]);
    let normal_at = |i: usize, j: usize| -> [f64; 3] {
        let (i, j) = (i as i64, j as i64);
        let nx = (y(i - 1, j) - y(i + 1, j)) / (2.0 * cell_ft);
        let nz = (y(i, j - 1) - y(i, j + 1)) / (2.0 * cell_ft);
        let length = (nx * nx + 1.0 + nz * nz).sqrt();
        // Kept as the old client keeps them, in 32 bits.
        [nx / length, 1.0 / length, nz / length].map(|v| f64::from(v as f32))
    };
    let yu = |i: usize, j: usize| y(i as i64, j as i64);
    let [from, to] = RESHAPE_DEG.map(|deg| deg.to_radians().tan() * cell_ft);
    let mut steep = vec![0f64; cells * cells];
    let mut any = false;
    let mut mouth = vec![false; cells * cells];
    for &c in mouths {
        mouth[c] = true;
    }
    for b in 0..cells {
        for a in 0..cells {
            if mouth[b * cells + a] {
                continue;
            }
            let (nw, ne, sw, se) = (yu(a, b), yu(a + 1, b), yu(a, b + 1), yu(a + 1, b + 1));
            let dx = (ne - nw + se - sw) / 2.0;
            let dz = (sw - nw + se - ne) / 2.0;
            steep[b * cells + a] = smoothstep(from, to, dx.hypot(dz));
            any |= steep[b * cells + a] > 0.0;
        }
    }
    if !any {
        return None;
    }
    // A corner's pushed as far as the steepest cell it's a corner of, but not on the tile's edge or
    // a mouth's cell's.
    let mut reach = vec![0f64; side * side];
    for j in 1..cells {
        for i in 1..cells {
            let round = [(i - 1, j - 1), (i, j - 1), (i - 1, j), (i, j)].map(|(a, b)| b * cells + a);
            if !round.iter().any(|&c| mouth[c]) {
                reach[j * side + i] = round.iter().map(|&c| steep[c]).fold(0.0, f64::max);
            }
        }
    }
    let drawn: Vec<usize> = (0..cells * cells)
        .filter(|&n| {
            let (a, b) = (n % cells, n / cells);
            let pushed = |i: usize, j: usize| reach[j * side + i] > 0.0;
            !mouth[n] && (pushed(a, b) || pushed(a + 1, b) || pushed(a, b + 1) || pushed(a + 1, b + 1))
        })
        .collect();
    if drawn.is_empty() {
        return None;
    }
    let mut across = vec![SPLIT; cells];
    let mut down = vec![SPLIT; cells];
    let rise = |h: f64| ((h / STEP_FT).ceil() as usize).clamp(SPLIT, MOST_SPLIT);
    for &n in &drawn {
        let (a, b) = (n % cells, n / cells);
        let ew = (yu(a + 1, b) - yu(a, b))
            .abs()
            .max((yu(a + 1, b + 1) - yu(a, b + 1)).abs());
        let ns = (yu(a, b + 1) - yu(a, b))
            .abs()
            .max((yu(a + 1, b + 1) - yu(a + 1, b)).abs());
        across[a] = across[a].max(rise(ew));
        down[b] = down[b].max(rise(ns));
    }
    let starts = |counts: &[usize]| -> Vec<usize> {
        let mut out = vec![0];
        for c in counts {
            out.push(out.last().expect("one at least") + c);
        }
        out
    };
    let (across_at, down_at) = (starts(&across), starts(&down));
    let fine = across_at[cells] + 1;
    // Each fine point's place, its normal, how far it's pushed (as a share), its cell's middle.
    struct Point {
        at: [f64; 3],
        push: [f64; 3],
        normal: [f64; 3],
        amount: f64,
        local: [f64; 2],
    }
    let mut points: Vec<Point> = Vec::new();
    let mut by_key: HashMap<usize, usize> = HashMap::new();
    let mut vertex = |a: usize, b: usize, p: usize, q: usize| -> usize {
        let key = (down_at[b] + q) * fine + across_at[a] + p;
        if let Some(&v) = by_key.get(&key) {
            return v;
        }
        let (mut s, mut t) = (p as f64 / across[a] as f64, q as f64 / down[b] as f64);
        // Along a mouth's cell's edge, at the nearest of the points its pieces have there: its ends
        // and its middle.
        let is_mouth = |a: Option<usize>, b: Option<usize>| match (a, b) {
            (Some(a), Some(b)) => a < cells && b < cells && mouth[b * cells + a],
            _ => false,
        };
        let halves = |v: f64| (v * 2.0).round() / 2.0;
        let (row, column) = (b + usize::from(q == down[b]), a + usize::from(p == across[a]));
        if (q == 0 || q == down[b]) && (is_mouth(Some(a), row.checked_sub(1)) || is_mouth(Some(a), Some(row)))
        {
            s = halves(s);
        }
        if (p == 0 || p == across[a])
            && (is_mouth(column.checked_sub(1), Some(b)) || is_mouth(Some(column), Some(b)))
        {
            t = halves(t);
        }
        let w = [(1.0 - s) * (1.0 - t), s * (1.0 - t), (1.0 - s) * t, s * t];
        let k = [(a, b), (a + 1, b), (a, b + 1), (a + 1, b + 1)];
        let mix = |f: &dyn Fn(usize, usize) -> f64| -> f64 { (0..4).map(|n| w[n] * f(k[n].0, k[n].1)).sum() };
        let amount = mix(&|i, j| reach[j * side + i]);
        let px = mix(&|i, _| f64::from((x0 + i as f64 * cell_ft) as f32));
        let py = mix(&|i, j| yu(i, j));
        let pz = mix(&|_, j| f64::from((z0 + j as f64 * cell_ft) as f32));
        let n = [0, 1, 2].map(|m| mix(&|i, j| normal_at(i, j)[m]));
        let flat = match n[0].hypot(n[2]) {
            0.0 => 1.0,
            v => v,
        };
        let push = if amount > 0.0 {
            amount * cliff_push(x0 + (a as f64 + s) * cell_ft, py, z0 + (b as f64 + t) * cell_ft)
        } else {
            0.0
        };
        let length = match (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() {
            0.0 => 1.0,
            v => v,
        };
        points.push(Point {
            at: [px, py, pz],
            push: [n[0] / flat * push, 0.0, n[2] / flat * push],
            normal: n.map(|v| v / length),
            amount,
            local: [px - x0, pz - z0],
        });
        by_key.insert(key, points.len() - 1);
        points.len() - 1
    };
    let mut triangles: Vec<(usize, [usize; 3])> = Vec::new();
    for &n in &drawn {
        let (a, b) = (n % cells, n / cells);
        for q in 0..down[b] {
            for p in 0..across[a] {
                let nw = vertex(a, b, p, q);
                let ne = vertex(a, b, p + 1, q);
                let sw = vertex(a, b, p, q + 1);
                let se = vertex(a, b, p + 1, q + 1);
                triangles.push((n, [nw, sw, ne]));
                triangles.push((n, [ne, sw, se]));
            }
        }
    }
    // Each triangle flat, its normal easing into the ground's own where it meets the rest of it.
    let mut corners = Vec::with_capacity(triangles.len() * 3);
    for (n, [a, b, c]) in triangles {
        let (pa, pb, pc) = (&points[a], &points[b], &points[c]);
        let pushed = |p: &Point| -> [f64; 3] { std::array::from_fn(|m| p.at[m] + p.push[m]) };
        let u = [0, 1, 2].map(|m| pushed(pb)[m] - pushed(pa)[m]);
        let v = [0, 1, 2].map(|m| pushed(pc)[m] - pushed(pa)[m]);
        let face = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let length = match (face[0] * face[0] + face[1] * face[1] + face[2] * face[2]).sqrt() {
            0.0 => 1.0,
            v => v,
        };
        let (ca, cb) = (n % cells, n / cells);
        for point in [pa, pb, pc] {
            let share = smoothstep(0.0, 0.35, point.amount);
            let mixed = [0, 1, 2].map(|m| point.normal[m] * (1.0 - share) + face[m] / length * share);
            let total = match (mixed[0] * mixed[0] + mixed[1] * mixed[1] + mixed[2] * mixed[2]).sqrt() {
                0.0 => 1.0,
                v => v,
            };
            // Which of the triangle's cell's edges it's on, by where it is across the tile.
            let (x, z) = (point.local[0] / cell_ft, point.local[1] / cell_ft);
            let on = |v: f64, at: usize| u32::from((v - at as f64).abs() < 1e-6);
            let edges = on(x, ca) | on(x, ca + 1) << 1 | on(z, cb) << 2 | on(z, cb + 1) << 3;
            corners.push(CliffVertex {
                origin: [x0 as f32, z0 as f32],
                height: point.at[1] as f32,
                push: point.push.map(|v| v as f32),
                normal: mixed.map(|v| (v / total) as f32),
                smooth: point.normal.map(|v| v as f32),
                local: point.local.map(|v| v as f32),
                cell: edges | (ca as u32) << 4 | (cb as u32) << 10,
                layer: 0,
            });
        }
    }
    let mut reach_of = vec![NOT_BROKEN; cells * cells];
    for &n in &drawn {
        let (a, b) = (n % cells, n / cells);
        let corners = [yu(a, b), yu(a + 1, b), yu(a, b + 1), yu(a + 1, b + 1)];
        let mean = corners.iter().sum::<f64>() / 4.0;
        let half = cell_ft / 2.0;
        let far = corners
            .iter()
            .map(|h| (2.0 * half * half + (h - mean).powi(2)).sqrt())
            .fold(0.0, f64::max);
        reach_of[n] = [mean as f32, far as f32];
    }
    Some(CliffFaces {
        cells: drawn,
        reach: reach_of,
        corners,
    })
}

/// How the cells cave mouths reach are marked: always left out of the ground, and drawn by their
/// pieces among the broken faces.
pub const MOUTH_CELL: CellReach = [0.0, -2.0];

/// How those are marked where a mouth opens across their tile's edge, so no ground's kept along it.
pub const OPEN_EDGE_CELL: CellReach = [0.0, -3.0];

/// The cells on their tile's edges that a mouth's open along there: the pieces `mouth` has in them
/// don't reach all the way along the edge.
fn open_edges(mouth: &MouthPieces) -> std::collections::HashSet<usize> {
    let last = TILE_CELLS - 1;
    let side = CELL_FT as f32;
    let far = TILE_CELLS as f32 * side;
    // How much of each cell's edge pieces cover, by the cell and which side it's on.
    let mut covered: std::collections::HashMap<(usize, usize), f32> = std::collections::HashMap::new();
    for t in mouth.corners.as_chunks::<3>().0 {
        let middle = |m: usize| ((t[0][m] + t[1][m] + t[2][m]) / 3.0 / side) as usize;
        let cell = middle(2) * TILE_CELLS + middle(0);
        for (n, (across, along, edge)) in [(0, 2, 0.0), (0, 2, far), (2, 0, 0.0), (2, 0, far)]
            .into_iter()
            .enumerate()
        {
            let on: Vec<f32> = t.iter().filter(|c| c[across] == edge).map(|c| c[along]).collect();
            if let [a, b] = on[..] {
                *covered.entry((cell, n)).or_default() += (a - b).abs();
            }
        }
    }
    mouth
        .cells
        .iter()
        .copied()
        .filter(|&c| {
            let (i, j) = (c % TILE_CELLS, c / TILE_CELLS);
            [i == 0, i == last, j == 0, j == last]
                .into_iter()
                .enumerate()
                .any(|(n, on)| on && covered.get(&(c, n)).is_none_or(|ft| *ft < side))
        })
        .collect()
}

/// A tile's broken faces, `faces` (`cliff_faces`, told of `mouth`'s cells), and the pieces of the
/// cells cave mouths reach, for a tile whose northwest corner is at world (x0, z0).
pub fn with_mouth(
    faces: Option<CliffFaces>,
    mouth: Option<&MouthPieces>,
    x0: f64,
    z0: f64,
) -> Option<CliffFaces> {
    let Some(mouth) = mouth else { return faces };
    let cells = TILE_CELLS;
    let mut faces = faces.unwrap_or_else(|| CliffFaces {
        cells: Vec::new(),
        reach: vec![NOT_BROKEN; cells * cells],
        corners: Vec::new(),
    });
    let open = open_edges(mouth);
    for &c in &mouth.cells {
        faces.reach[c] = if open.contains(&c) {
            OPEN_EDGE_CELL
        } else {
            MOUTH_CELL
        };
        faces.cells.push(c);
    }
    faces.cells.sort_unstable();
    for t in mouth.corners.as_chunks::<3>().0 {
        let u = [0, 1, 2].map(|m| t[1][m] - t[0][m]);
        let v = [0, 1, 2].map(|m| t[2][m] - t[0][m]);
        let mut n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        if n[1] < 0.0 {
            n = n.map(|v| -v);
        }
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
        let normal = n.map(|v| v / length);
        let middle = [0, 2].map(|m| (t[0][m] + t[1][m] + t[2][m]) / 3.0 / CELL_FT as f32);
        let (ca, cb) = (middle[0] as u32, middle[1] as u32);
        for corner in t {
            corners_push(&mut faces.corners, x0, z0, corner, normal, ca | cb << 6);
        }
    }
    Some(faces)
}

/// Adds a piece's corner, `corner` [x, height, z] from its tile's corner, unpushed, on none of its
/// cell's edges, so the shader never slides it.
fn corners_push(
    out: &mut Vec<CliffVertex>,
    x0: f64,
    z0: f64,
    corner: &[f32; 3],
    normal: [f32; 3],
    cell: u32,
) {
    out.push(CliffVertex {
        origin: [x0 as f32, z0 as f32],
        height: corner[1],
        push: [0.0; 3],
        normal,
        smooth: normal,
        local: [corner[0], corner[2]],
        cell: cell << 4,
        layer: 0,
    });
}

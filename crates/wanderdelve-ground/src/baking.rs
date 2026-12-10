//! Bakes a cave network's voxels into the mesh that's drawn and walked, a section at a time, as the
//! old builder did (client/src/v2/caveBake.js and v2/mouthRim.js): a package keeps only the voxels,
//! and the bake is worked out from them as the ground loads.
//!
//! Sections are the 256 ft squares from the network's origin. Each bakes with MARGIN voxels of its
//! neighbours round it and keeps only its own faces; its seam corners take those of neighbours
//! already baked, so the two meet without a crack.
//!
//!   1. The voxels' own faces, a vertex at each voxel corner.
//!   2. Floors eased (ease_floors): steps of a voxel between flats become ramps RAMP_FT long. Then
//!      the rims round open spans go where the ground's mouth meets them (hold_rim).
//!   3. Taubin smoothing, each corner kept within CLAMP_FT of where it began.
//!   4. Bilateral normal filtering, then corners fitted to the filtered normals.
//!   5. Seams and floors' rims simplified as lines, the same from either side.
//!   6. Quadric simplification to ERROR_FT, floors held to FLOOR_ERROR_FT.
//!
//! Each step follows the old builder's order of work, and rounds as it rounded, so the same voxels
//! bake to the same mesh. It rounds the same on every machine, so the server walks the mesh the
//! client draws: exp is libm's, and the simplifier is built without fused multiply-adds
//! (.cargo/config.toml).

use std::collections::{HashMap, HashSet};

use indexmap::IndexMap;
use meshopt::{SimplifyOptions, SimplifyVertex, VertexDataAdapter};
use wanderdelve_source::caves::Voxels;

use crate::mouths::piece_splits_down;

const MARGIN: i64 = 8;
const PASSES: usize = 16;
const CLAMP_FT: f64 = 2.0;
const THIN_CLAMP_FT: f64 = 0.75;
const NORMAL_ROUNDS: usize = 30;
const VERTEX_ROUNDS: usize = 10;
const RANGE: f64 = 0.15;
/// How near a neighbour's seam corner must be to be taken as the same.
const SEAM_FT: f64 = 1.0;
/// How far a seam's corners may begin from the line its kept ones make.
const SEAM_LINE_FT: f64 = 2.5;
const ERROR_FT: f64 = 5.0;
/// How long a ramp a one-voxel step in a floor eases into, where there's room.
const RAMP_FT: i64 = 16;
/// How far simplifying may take a floor off where easing put it.
const FLOOR_ERROR_FT: f64 = 2.0;
/// How far a floor's rim's corners may be from the line its kept ones make.
const RIM_LINE_FT: f64 = 3.0;

const VOXEL: i64 = 4;
const VOXEL_FT: f64 = 4.0;
pub const SECTION_FT: i64 = 256;

const ROCK: u8 = 0;
const CAVE: u8 = 1;
const SKY: u8 = 2;

/// Air in a 4 ft column, from a floor to a ceiling in continent feet; open to the sky where an
/// entrance was carved up through the ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AirSpan {
    pub floor: i64,
    pub ceiling: i64,
    pub open: bool,
}

/// A cave network's air, in continent feet.
#[derive(Debug, Clone)]
pub struct Network {
    pub origin: [i64; 3],
    /// Its box, x0, y0, z0, x1, y1, z1.
    pub bounds: [i64; 6],
    /// Each 4 ft column's spans, lowest first, row by row from the north.
    pub columns: Vec<Vec<AirSpan>>,
}

impl Network {
    /// A package's network.
    pub fn of(v: &Voxels) -> Network {
        let o = v.origin.map(i64::from);
        let low = v.low.map(i64::from);
        let base = o[1] + low[1];
        Network {
            origin: o,
            bounds: [
                o[0] + low[0],
                base,
                o[2] + low[2],
                o[0] + i64::from(v.high[0]),
                o[1] + i64::from(v.high[1]),
                o[2] + i64::from(v.high[2]),
            ],
            columns: v
                .columns
                .iter()
                .map(|spans| {
                    spans
                        .iter()
                        .map(|s| {
                            let floor = base + i64::from(s.floor) * VOXEL;
                            AirSpan {
                                floor,
                                ceiling: floor + i64::from(s.height) * VOXEL,
                                open: s.open,
                            }
                        })
                        .collect()
                })
                .collect(),
        }
    }

    /// Its columns across and down.
    fn size(&self) -> (i64, i64) {
        let b = self.bounds;
        ((b[3] - b[0]) / VOXEL, (b[5] - b[2]) / VOXEL)
    }

    /// The spans of column (ci, ck), counted from its box's northwest corner; none outside it.
    fn column(&self, ci: i64, ck: i64) -> &[AirSpan] {
        let (nx, nz) = self.size();
        if ci < 0 || ck < 0 || ci >= nx || ck >= nz {
            return &[];
        }
        &self.columns[(ck * nx + ci) as usize]
    }

    /// The spans at continent feet (x, z).
    pub fn spans_at(&self, x: f64, z: f64) -> &[AirSpan] {
        let ci = ((x - self.bounds[0] as f64) / VOXEL_FT).floor() as i64;
        let ck = ((z - self.bounds[2] as f64) / VOXEL_FT).floor() as i64;
        self.column(ci, ck)
    }

    /// The sections it has air in, [sx, sz] from its origin, row by row from the north.
    fn sections(&self) -> Vec<(i64, i64)> {
        let (nx, _) = self.size();
        let mut out: Vec<(i64, i64)> = Vec::new();
        let mut seen = HashSet::new();
        for (n, spans) in self.columns.iter().enumerate() {
            if spans.is_empty() {
                continue;
            }
            let (ci, ck) = (n as i64 % nx, n as i64 / nx);
            let x = self.bounds[0] + ci * VOXEL - self.origin[0];
            let z = self.bounds[2] + ck * VOXEL - self.origin[2];
            let key = (x.div_euclid(SECTION_FT), z.div_euclid(SECTION_FT));
            if seen.insert(key) {
                out.push(key);
            }
        }
        out.sort_by_key(|&(sx, sz)| (sz, sx));
        out
    }
}

/// A baked section: its corners, three numbers each in continent feet to a sixteenth, and three
/// corners a triangle, wound to face the air.
pub struct Baked {
    pub positions: Vec<f32>,
    pub indices: Vec<u32>,
}

/// Bakes every section of `network`, row by row, each taking the seams of those baked before it.
pub fn bake(network: &Network) -> HashMap<(i64, i64), Baked> {
    let mut done: HashMap<(i64, i64), Baked> = HashMap::new();
    for (sx, sz) in network.sections() {
        let mut neighbours: Vec<&[f32]> = Vec::new();
        for dz in -1..=1 {
            for dx in -1..=1 {
                if (dx, dz) != (0, 0)
                    && let Some(b) = done.get(&(sx + dx, sz + dz))
                {
                    neighbours.push(&b.positions);
                }
            }
        }
        if let Some(mut b) = bake_section(network, sx, sz, &neighbours) {
            for v in &mut b.positions {
                *v = (js_round(f64::from(*v) * 16.0) / 16.0) as f32;
            }
            done.insert((sx, sz), b);
        }
    }
    done
}

/// Math.round's rounding: halves up.
fn js_round(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// Math.hypot's length, summed as it sums.
fn hypot3(a: f64, b: f64, c: f64) -> f64 {
    let abs = [a.abs(), b.abs(), c.abs()];
    if abs.iter().any(|v| v.is_infinite()) {
        return f64::INFINITY;
    }
    let max = abs.iter().copied().fold(0.0, f64::max);
    if max == 0.0 || max.is_nan() {
        return if abs.iter().any(|v| v.is_nan()) {
            f64::NAN
        } else {
            0.0
        };
    }
    let (mut sum, mut compensation) = (0.0, 0.0);
    for v in abs {
        let n = v / max;
        let summand = n * n - compensation;
        let preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * max
}

fn bake_section(network: &Network, sx: i64, sz: i64, neighbours: &[&[f32]]) -> Option<Baked> {
    let origin = network.origin;
    let mut grid = grid_of(network, sx, sz)?;
    grid.x0 -= origin[0];
    grid.y0 -= origin[1];
    grid.z0 -= origin[2];
    let mut mesh = faces_of(&grid);
    if mesh.faces() == 0 {
        return None;
    }
    ease_floors(&mut mesh, &grid);
    hold_rim(&mut mesh, &grid);
    smooth(&mut mesh);
    sharpen(&mut mesh);
    let moved = |p: &[f32], sign: f64| -> Vec<f32> {
        p.iter()
            .enumerate()
            .map(|(n, &v)| (f64::from(v) + sign * origin[n % 3] as f64) as f32)
            .collect()
    };
    let shifted = origin != [0; 3];
    let near: Vec<Vec<f32>> = if shifted {
        neighbours.iter().map(|p| moved(p, -1.0)).collect()
    } else {
        neighbours.iter().map(|p| p.to_vec()).collect()
    };
    let mut out = simplify(&mut mesh, &grid, ERROR_FT, &near)?;
    if shifted {
        out.positions = moved(&out.positions, 1.0);
    }
    Some(out)
}

/// The section's voxels and MARGIN round them, with a voxel of rock all round (caveBake.js gridOf).
struct Grid {
    kind: Vec<u8>,
    nx: i64,
    ny: i64,
    nz: i64,
    x0: i64,
    y0: i64,
    z0: i64,
    lo: i64,
    hi: i64,
    owned: Vec<u8>,
    level: Vec<i16>,
    side: i64,
}

impl Grid {
    fn at(&self, i: i64, j: i64, k: i64) -> i64 {
        i + self.nx * (j + self.ny * k)
    }

    fn kind_at(&self, v: i64) -> u8 {
        self.kind[v as usize]
    }
}

fn grid_of(network: &Network, sx: i64, sz: i64) -> Option<Grid> {
    let (origin, b) = (network.origin, network.bounds);
    let pad = MARGIN + 1;
    let x0 = origin[0] + sx * SECTION_FT - pad * VOXEL;
    let z0 = origin[2] + sz * SECTION_FT - pad * VOXEL;
    let side = SECTION_FT / VOXEL + 2 * pad;
    let spans_at = |i: i64, k: i64| network.column((x0 - b[0]) / VOXEL + i, (z0 - b[2]) / VOXEL + k);
    if !(0..side).any(|k| (0..side).any(|i| !spans_at(i, k).is_empty())) {
        return None;
    }
    let (low, high) = (b[1], b[4]);
    let y0 = low - VOXEL;
    let (nx, ny, nz) = (side, (high - low) / VOXEL + 2, side);
    let mut kind = vec![ROCK; (nx * ny * nz) as usize];
    let mut level = vec![-1i16; (side * side) as usize];
    for k in 1..nz - 1 {
        for i in 1..nx - 1 {
            for s in spans_at(i, k) {
                let mut y = s.floor;
                while y < s.ceiling {
                    kind[(i + nx * ((y - y0) / VOXEL + ny * k)) as usize] =
                        if s.open && y == s.ceiling - VOXEL {
                            SKY
                        } else {
                            CAVE
                        };
                    y += VOXEL;
                }
                if s.open {
                    level[(k * side + i) as usize] = ((s.ceiling - VOXEL - y0) / VOXEL) as i16;
                }
            }
        }
    }
    let mut owned = vec![0u8; (side * side) as usize];
    for k in pad..side - pad {
        for i in pad..side - pad {
            owned[(k * side + i) as usize] = 1;
        }
    }
    Some(Grid {
        kind,
        nx,
        ny,
        nz,
        x0,
        y0,
        z0,
        lo: pad,
        hi: side - pad,
        owned,
        level,
        side,
    })
}

/// A section's mesh as it's worked on, in feet from the grid's corner.
struct Mesh {
    verts: Vec<f64>,
    index: Vec<u32>,
    /// Each face's: whether it's the section's own, and the air voxel over it where it's a floor's.
    own: Vec<u8>,
    floor: Vec<i64>,
    count: usize,
    thin: Vec<u8>,
    lock: Vec<u8>,
    seam: Vec<u8>,
    fixed: Vec<u8>,
    /// Each corner's place on the grid, as it began.
    corners: Vec<i64>,
    /// Where smoothing began, which clamping keeps each corner near.
    origin: Vec<f64>,
}

impl Mesh {
    fn faces(&self) -> usize {
        self.index.len() / 3
    }

    fn corner(&self, v: usize) -> (i64, i64, i64) {
        (
            self.corners[v * 3],
            self.corners[v * 3 + 1],
            self.corners[v * 3 + 2],
        )
    }
}

/// The faces between a cave's air and rock, two triangles each, wound to face the air
/// (caveBake.js facesOf).
fn faces_of(g: &Grid) -> Mesh {
    let (nx, ny, nz) = (g.nx, g.ny, g.nz);
    let open = |v: i64| g.kind_at(v) != ROCK;
    let mut ids = vec![-1i32; ((nx + 1) * (ny + 1) * (nz + 1)) as usize];
    let mut corners: Vec<i64> = Vec::new();
    let mut corner = |i: i64, j: i64, k: i64, corners: &mut Vec<i64>| -> u32 {
        let key = (i + (nx + 1) * (j + (ny + 1) * k)) as usize;
        if ids[key] < 0 {
            ids[key] = (corners.len() / 3) as i32;
            corners.extend([i, j, k]);
        }
        ids[key] as u32
    };
    let thin_axes = |[i, j, k]: [i64; 3]| -> u8 {
        if open(g.at(i, j, k)) || i < 1 || j < 1 || k < 1 || i > nx - 2 || j > ny - 2 || k > nz - 2 {
            return 0;
        }
        let both = |a: i64, b: i64| u8::from(open(a) && open(b));
        both(g.at(i - 1, j, k), g.at(i + 1, j, k))
            + both(g.at(i, j - 1, k), g.at(i, j + 1, k))
            + both(g.at(i, j, k - 1), g.at(i, j, k + 1))
    };
    let (mut tris, mut own, mut floor) = (Vec::new(), Vec::new(), Vec::new());
    let (mut thin_corners, mut lock_corners) = (Vec::new(), Vec::new());
    #[allow(clippy::too_many_arguments)]
    let mut face = |rock: [i64; 3],
                    air: i64,
                    [a, b, c, d]: [u32; 4],
                    flip: bool,
                    ai: i64,
                    ak: i64,
                    up: bool,
                    tris: &mut Vec<u32>,
                    own: &mut Vec<u8>,
                    floor: &mut Vec<i64>| {
        let sky = g.kind_at(air) == SKY;
        if sky && !up {
            return;
        }
        let n = thin_axes(rock);
        let mine = g.owned[(ak * g.side + ai) as usize];
        let tri = |p: u32, q: u32, r: u32, tris: &mut Vec<u32>, own: &mut Vec<u8>, floor: &mut Vec<i64>| {
            tris.extend([p, q, r]);
            own.push(mine);
            floor.push(if up && !sky { air } else { -1 });
        };
        if flip {
            tri(a, b, c, tris, own, floor);
            tri(a, c, d, tris, own, floor);
        } else {
            tri(a, c, b, tris, own, floor);
            tri(a, d, c, tris, own, floor);
        }
        if n > 0 {
            thin_corners.extend([a, b, c, d]);
        }
        if n > 1 {
            lock_corners.extend([a, b, c, d]);
        }
    };
    for k in 0..nz - 1 {
        for j in 0..ny - 1 {
            for i in 0..nx - 1 {
                let v = g.at(i, j, k);
                let here = open(v);
                let w = g.at(i + 1, j, k);
                if here != open(w) {
                    let cs = [
                        corner(i + 1, j, k, &mut corners),
                        corner(i + 1, j + 1, k, &mut corners),
                        corner(i + 1, j + 1, k + 1, &mut corners),
                        corner(i + 1, j, k + 1, &mut corners),
                    ];
                    let (rock, air, ai) = if here {
                        ([i + 1, j, k], v, i)
                    } else {
                        ([i, j, k], w, i + 1)
                    };
                    face(
                        rock, air, cs, !here, ai, k, false, &mut tris, &mut own, &mut floor,
                    );
                }
                let w = g.at(i, j + 1, k);
                if here != open(w) {
                    let cs = [
                        corner(i, j + 1, k, &mut corners),
                        corner(i, j + 1, k + 1, &mut corners),
                        corner(i + 1, j + 1, k + 1, &mut corners),
                        corner(i + 1, j + 1, k, &mut corners),
                    ];
                    let (rock, air) = if here { ([i, j + 1, k], v) } else { ([i, j, k], w) };
                    face(rock, air, cs, !here, i, k, !here, &mut tris, &mut own, &mut floor);
                }
                let w = g.at(i, j, k + 1);
                if here != open(w) {
                    let cs = [
                        corner(i, j, k + 1, &mut corners),
                        corner(i + 1, j, k + 1, &mut corners),
                        corner(i + 1, j + 1, k + 1, &mut corners),
                        corner(i, j + 1, k + 1, &mut corners),
                    ];
                    let (rock, air, ak) = if here {
                        ([i, j, k + 1], v, k)
                    } else {
                        ([i, j, k], w, k + 1)
                    };
                    face(
                        rock, air, cs, !here, i, ak, false, &mut tris, &mut own, &mut floor,
                    );
                }
            }
        }
    }
    let count = corners.len() / 3;
    let verts: Vec<f64> = corners.iter().map(|&c| (c * VOXEL) as f64).collect();
    let (mut thin, mut lock, mut seam) = (vec![0u8; count], vec![0u8; count], vec![0u8; count]);
    for v in thin_corners {
        thin[v as usize] = 1;
    }
    for v in lock_corners {
        lock[v as usize] = 1;
    }
    for v in 0..count {
        let (i, k) = (corners[v * 3], corners[v * 3 + 2]);
        if i == g.lo || i == g.hi || k == g.lo || k == g.hi {
            seam[v] = 1;
        }
    }
    Mesh {
        verts,
        index: tris,
        own,
        floor,
        count,
        thin,
        lock,
        seam,
        fixed: vec![0; count],
        corners,
        origin: Vec::new(),
    }
}

/// Floors first (caveBake.js easeFloors): a one-voxel step between flats eases into a ramp, its top
/// and bottom corners made one, and floor corners are fixed where this puts them.
fn ease_floors(mesh: &mut Mesh, g: &Grid) {
    let (nx, ny, nz) = (g.nx, g.ny, g.nz);
    let count = mesh.count;
    let over_rock = |i: i64, j: i64, k: i64| {
        i >= 0
            && k >= 0
            && i < nx
            && k < nz
            && j >= 1
            && j < ny
            && g.kind_at(g.at(i, j, k)) == CAVE
            && g.kind_at(g.at(i, j - 1, k)) == ROCK
    };
    let joined = |i: i64, j: i64, k: i64, a: i64, b: i64, c: i64| {
        (j - b).abs() <= 1
            && over_rock(a, b, c)
            && g.kind_at(g.at(i, j.max(b), k)) != ROCK
            && g.kind_at(g.at(a, j.max(b), c)) != ROCK
    };
    // Floor is where a player stands: cells in a square of two by two of them, each joined to the
    // next.
    let mut standing = vec![0u8; g.kind.len()];
    for &cell in &mesh.floor {
        if cell < 0 || standing[cell as usize] == 1 {
            continue;
        }
        let (i, j, k) = (cell % nx, (cell / nx) % ny, cell / (nx * ny));
        for (di, dk) in [(-1, -1), (0, -1), (-1, 0), (0, 0)] {
            let mut square: Vec<[i64; 3]> = Vec::new();
            for (a, c) in [
                (i + di, k + dk),
                (i + di + 1, k + dk),
                (i + di + 1, k + dk + 1),
                (i + di, k + dk + 1),
            ] {
                let b = match square.last() {
                    Some(p) => [p[1] - 1, p[1], p[1] + 1]
                        .into_iter()
                        .find(|&b| joined(p[0], p[1], p[2], a, b, c)),
                    None => (a == i && c == k).then_some(j),
                };
                let Some(b) = b else { break };
                square.push([a, b, c]);
            }
            if square.len() == 4 {
                let (l, f0) = (square[3], square[0]);
                if joined(l[0], l[1], l[2], f0[0], f0[1], f0[2]) {
                    for [a, b, c] in square {
                        standing[g.at(a, b, c) as usize] = 1;
                    }
                }
            }
        }
    }
    let floor_cell = |i: i64, j: i64, k: i64| over_rock(i, j, k) && standing[g.at(i, j, k) as usize] == 1;
    let linked =
        |i: i64, j: i64, k: i64, a: i64, b: i64, c: i64| floor_cell(a, b, c) && joined(i, j, k, a, b, c);
    for f in 0..mesh.faces() {
        if mesh.floor[f] >= 0 && standing[mesh.floor[f] as usize] == 0 {
            mesh.floor[f] = -1;
        }
    }
    let reach = RAMP_FT / VOXEL / 2;
    let reached = |ci: i64, cj: i64, ck: i64| -> HashSet<i64> {
        let mut seen = HashSet::new();
        let mut todo = Vec::new();
        for (i, k) in [(ci - 1, ck - 1), (ci, ck - 1), (ci - 1, ck), (ci, ck)] {
            if floor_cell(i, cj, k) {
                seen.insert(g.at(i, cj, k));
                todo.push([i, cj, k]);
            }
        }
        while let Some([i, j, k]) = todo.pop() {
            for (a, c) in [(i - 1, k), (i + 1, k), (i, k - 1), (i, k + 1)] {
                if a < ci - reach || a >= ci + reach || c < ck - reach || c >= ck + reach {
                    continue;
                }
                for b in j - 1..=j + 1 {
                    if !seen.contains(&g.at(a, b, c)) && linked(i, j, k, a, b, c) {
                        seen.insert(g.at(a, b, c));
                        todo.push([a, b, c]);
                    }
                }
            }
        }
        seen
    };
    let mut is_floor = vec![false; count];
    for f in 0..mesh.faces() {
        if mesh.floor[f] >= 0 {
            for e in 0..3 {
                is_floor[mesh.index[f * 3 + e] as usize] = true;
            }
        }
    }
    let mut height = vec![0.0f64; count];
    let mut by_place: IndexMap<i64, Vec<usize>> = IndexMap::new();
    for v in 0..count {
        if !is_floor[v] {
            continue;
        }
        let (ci, cj, ck) = mesh.corner(v);
        let cells = reached(ci, cj, ck);
        let sum: i64 = cells.iter().map(|cell| (cell / nx) % ny).sum();
        height[v] = if cells.is_empty() {
            cj as f64
        } else {
            sum as f64 / cells.len() as f64
        };
        by_place.entry(ci + (nx + 1) * ck).or_default().push(v);
    }
    let mut into: Vec<usize> = (0..count).collect();
    fn root(into: &mut [usize], v: usize) -> usize {
        let mut r = v;
        while into[r] != r {
            r = into[r];
        }
        let mut v = v;
        while into[v] != r {
            let next = into[v];
            into[v] = r;
            v = next;
        }
        r
    }
    let stepped = |v: usize| {
        let (ci, cj, ck) = mesh.corner(v);
        let round = [(ci - 1, ck - 1), (ci, ck - 1), (ci - 1, ck), (ci, ck)];
        round.iter().any(|&(i, k)| {
            floor_cell(i, cj, k)
                && round.iter().any(|&(a, c)| {
                    (a - i).abs() + (c - k).abs() == 1
                        && floor_cell(a, cj + 1, c)
                        && linked(i, cj, k, a, cj + 1, c)
                })
        })
    };
    for vs in by_place.values() {
        for &v in vs {
            for &w in vs {
                if mesh.corners[w * 3 + 1] == mesh.corners[v * 3 + 1] + 1 && stepped(v) {
                    let (a, b) = (root(&mut into, v), root(&mut into, w));
                    if a != b {
                        into[a.max(b)] = a.min(b);
                    }
                }
            }
        }
    }
    let mut groups: IndexMap<usize, Vec<usize>> = IndexMap::new();
    for (v, &floor) in is_floor.iter().enumerate() {
        if floor {
            let r = root(&mut into, v);
            groups.entry(r).or_default().push(v);
        }
    }
    let mut fixed = vec![0u8; count];
    for vs in groups.values() {
        // the lowest corner stands for them all, so both sections keep the same one
        let low = vs
            .iter()
            .copied()
            .reduce(|a, b| {
                if mesh.corners[b * 3 + 1] < mesh.corners[a * 3 + 1] {
                    b
                } else {
                    a
                }
            })
            .expect("a group has corners");
        let js: Vec<i64> = vs.iter().map(|&v| mesh.corners[v * 3 + 1]).collect();
        let (lo, hi) = if vs.len() > 1 {
            (*js.iter().min().unwrap() as f64, *js.iter().max().unwrap() as f64)
        } else {
            (js[0] as f64 - 0.5, js[0] as f64 + 0.5)
        };
        let mean = vs.iter().fold(0.0, |t, &v| t + height[v]) / vs.len() as f64;
        let h = hi.min(lo.max(mean));
        for &v in vs {
            into[v] = low;
            mesh.thin[low] |= mesh.thin[v];
            mesh.lock[low] |= mesh.lock[v];
            mesh.seam[low] |= mesh.seam[v];
        }
        mesh.verts[low * 3 + 1] = h * VOXEL_FT;
        fixed[low] = 1;
    }
    mesh.fixed = fixed;
    merge_corners(mesh, &into);
}

/// `mesh` with each corner v made into[v], the faces that come to nothing dropped.
fn merge_corners(mesh: &mut Mesh, into: &[usize]) {
    let (mut index, mut own, mut floor) = (Vec::new(), Vec::new(), Vec::new());
    for f in 0..mesh.faces() {
        let [a, b, c] = [0, 1, 2].map(|e| into[mesh.index[f * 3 + e] as usize] as u32);
        if a == b || b == c || a == c {
            continue;
        }
        index.extend([a, b, c]);
        own.push(mesh.own[f]);
        floor.push(mesh.floor[f]);
    }
    (mesh.index, mesh.own, mesh.floor) = (index, own, floor);
}

/// Lists as offsets into one flat array.
fn packed(lists: &[Vec<u32>]) -> (Vec<usize>, Vec<u32>) {
    let mut start = vec![0usize; lists.len() + 1];
    for v in 0..lists.len() {
        start[v + 1] = start[v] + lists[v].len();
    }
    (start, lists.concat())
}

/// Keeps each corner within its clamp of where smoothing began, on every axis.
fn clamp(mesh: &mut Mesh) {
    for v in 0..mesh.count {
        let c = if mesh.thin[v] == 1 {
            THIN_CLAMP_FT
        } else {
            CLAMP_FT
        };
        for a in v * 3..v * 3 + 3 {
            mesh.verts[a] = (mesh.origin[a] + c).min((mesh.origin[a] - c).max(mesh.verts[a]));
        }
    }
}

/// Taubin passes (a shrinking step, then a growing one), rock thin along some axis left out.
fn smooth(mesh: &mut Mesh) {
    let count = mesh.count;
    mesh.origin = mesh.verts.clone();
    let mut near: Vec<Vec<u32>> = vec![Vec::new(); count];
    for f in 0..mesh.faces() {
        for e in 0..3 {
            let (a, b) = (mesh.index[f * 3 + e], mesh.index[f * 3 + (e + 1) % 3]);
            if !near[a as usize].contains(&b) {
                near[a as usize].push(b);
            }
            if !near[b as usize].contains(&a) {
                near[b as usize].push(a);
            }
        }
    }
    let (start, flat) = packed(&near);
    let mut out = vec![0.0f64; count * 3];
    let step = |mesh: &mut Mesh, out: &mut Vec<f64>, f: f64| {
        let verts = &mesh.verts;
        for v in 0..count {
            let (s, e) = (start[v], start[v + 1]);
            if mesh.thin[v] == 1 || mesh.fixed[v] == 1 || s == e {
                out[v * 3..v * 3 + 3].copy_from_slice(&verts[v * 3..v * 3 + 3]);
                continue;
            }
            let (mut x, mut y, mut z) = (0.0, 0.0, 0.0);
            for &q in &flat[s..e] {
                let n = q as usize * 3;
                x += verts[n];
                y += verts[n + 1];
                z += verts[n + 2];
            }
            let c = (e - s) as f64;
            out[v * 3] = verts[v * 3] + f * (x / c - verts[v * 3]);
            out[v * 3 + 1] = verts[v * 3 + 1] + f * (y / c - verts[v * 3 + 1]);
            out[v * 3 + 2] = verts[v * 3 + 2] + f * (z / c - verts[v * 3 + 2]);
        }
        mesh.verts.copy_from_slice(out);
    };
    for _ in 0..PASSES {
        step(mesh, &mut out, 0.5);
        step(mesh, &mut out, -0.53);
        clamp(mesh);
    }
}

/// Each face's unit normal, middle and area.
fn face_geometry(mesh: &Mesh, n: &mut [f64], c: &mut [f64], area: &mut [f64]) {
    let verts = &mesh.verts;
    for f in 0..mesh.faces() {
        let [a, b, d] = [0, 1, 2].map(|e| mesh.index[f * 3 + e] as usize * 3);
        let (ux, uy, uz) = (
            verts[b] - verts[a],
            verts[b + 1] - verts[a + 1],
            verts[b + 2] - verts[a + 2],
        );
        let (wx, wy, wz) = (
            verts[d] - verts[a],
            verts[d + 1] - verts[a + 1],
            verts[d + 2] - verts[a + 2],
        );
        let (x, y, z) = (uy * wz - uz * wy, uz * wx - ux * wz, ux * wy - uy * wx);
        let l = match hypot3(x, y, z) {
            0.0 => 1e-12,
            l if l.is_nan() => 1e-12,
            l => l,
        };
        area[f] = l / 2.0;
        n[f * 3] = x / l;
        n[f * 3 + 1] = y / l;
        n[f * 3 + 2] = z / l;
        for k in 0..3 {
            c[f * 3 + k] = (verts[a + k] + verts[b + k] + verts[d + k]) / 3.0;
        }
    }
}

const STEPS: usize = 4096;

/// Bilateral normal filtering, then corners fitted to the filtered normals.
fn sharpen(mesh: &mut Mesh) {
    let (count, faces) = (mesh.count, mesh.faces());
    let range_weight: Vec<f64> = (0..=STEPS)
        .map(|q| libm::exp(-((q * 4) as f64 / STEPS as f64) / (2.0 * RANGE * RANGE)))
        .collect();
    let (mut n, mut c, mut area) = (vec![0.0; faces * 3], vec![0.0; faces * 3], vec![0.0; faces]);
    face_geometry(mesh, &mut n, &mut c, &mut area);
    let mut across: Vec<Vec<u32>> = vec![Vec::new(); faces];
    let mut edges: HashMap<u64, usize> = HashMap::new();
    for f in 0..faces {
        for e in 0..3 {
            let (a, b) = (
                mesh.index[f * 3 + e] as u64,
                mesh.index[f * 3 + (e + 1) % 3] as u64,
            );
            let key = if a < b {
                a * count as u64 + b
            } else {
                b * count as u64 + a
            };
            match edges.get(&key) {
                None => {
                    edges.insert(key, f);
                }
                Some(&o) => {
                    across[f].push(o as u32);
                    across[o].push(f as u32);
                }
            }
        }
    }
    let (start, flat) = packed(&across);
    let gap = |c: &[f64], f: usize, g: usize| {
        hypot3(
            c[f * 3] - c[g * 3],
            c[f * 3 + 1] - c[g * 3 + 1],
            c[f * 3 + 2] - c[g * 3 + 2],
        )
    };
    let mut sum = 0.0;
    for f in 0..faces {
        for &g in &flat[start[f]..start[f + 1]] {
            sum += gap(&c, f, g as usize);
        }
    }
    let mean = sum / flat.len() as f64;
    let spread = 2.0 * (mean * mean);
    let mut weight = vec![0.0; flat.len()];
    for f in 0..faces {
        for q in start[f]..start[f + 1] {
            let g = flat[q] as usize;
            let d = gap(&c, f, g);
            weight[q] = area[g] * libm::exp(-(d * d) / spread);
        }
    }
    let (mut normals, mut next) = (n.clone(), vec![0.0; faces * 3]);
    for _ in 0..NORMAL_ROUNDS {
        for f in 0..faces {
            let (fx, fy, fz) = (normals[f * 3], normals[f * 3 + 1], normals[f * 3 + 2]);
            let (mut x, mut y, mut z) = (fx * area[f], fy * area[f], fz * area[f]);
            for q in start[f]..start[f + 1] {
                let g = flat[q] as usize * 3;
                let (gx, gy, gz) = (normals[g], normals[g + 1], normals[g + 2]);
                let d2 = (fx - gx) * (fx - gx) + (fy - gy) * (fy - gy) + (fz - gz) * (fz - gz);
                let slot = ((d2 * (STEPS / 4) as f64 + 0.5) as usize).min(STEPS);
                let w = weight[q] * range_weight[slot];
                x += gx * w;
                y += gy * w;
                z += gz * w;
            }
            let l = match hypot3(x, y, z) {
                0.0 => 1.0,
                l if l.is_nan() => 1.0,
                l => l,
            };
            next[f * 3] = x / l;
            next[f * 3 + 1] = y / l;
            next[f * 3 + 2] = z / l;
        }
        std::mem::swap(&mut normals, &mut next);
    }
    let mut around: Vec<Vec<u32>> = vec![Vec::new(); count];
    for f in 0..faces {
        for e in 0..3 {
            around[mesh.index[f * 3 + e] as usize].push(f as u32);
        }
    }
    let (v_start, v_flat) = packed(&around);
    let mut out = vec![0.0; count * 3];
    for _ in 0..VERTEX_ROUNDS {
        face_geometry(mesh, &mut n, &mut c, &mut area);
        let verts = &mesh.verts;
        for v in 0..count {
            let (s, e) = (v_start[v], v_start[v + 1]);
            let (mut dx, mut dy, mut dz) = (0.0, 0.0, 0.0);
            for &q in &v_flat[s..e] {
                let f = q as usize * 3;
                let along = normals[f] * (c[f] - verts[v * 3])
                    + normals[f + 1] * (c[f + 1] - verts[v * 3 + 1])
                    + normals[f + 2] * (c[f + 2] - verts[v * 3 + 2]);
                dx += normals[f] * along;
                dy += normals[f + 1] * along;
                dz += normals[f + 2] * along;
            }
            let k = if mesh.fixed[v] == 1 {
                f64::INFINITY
            } else {
                (e - s).max(1) as f64
            };
            out[v * 3] = verts[v * 3] + dx / k;
            out[v * 3 + 1] = verts[v * 3 + 1] + dy / k;
            out[v * 3 + 2] = verts[v * 3 + 2] + dz / k;
        }
        mesh.verts.copy_from_slice(&out);
        clamp(mesh);
    }
}

/// The section's own faces simplified, its edges and thin rock locked.
fn simplify(mesh: &mut Mesh, g: &Grid, error: f64, neighbours: &[Vec<f32>]) -> Option<Baked> {
    let count = mesh.count;
    let mut positions = vec![0.0f32; count * 3];
    for v in 0..count {
        positions[v * 3] = (mesh.verts[v * 3] + g.x0 as f64) as f32;
        positions[v * 3 + 1] = (mesh.verts[v * 3 + 1] + g.y0 as f64) as f32;
        positions[v * 3 + 2] = (mesh.verts[v * 3 + 2] + g.z0 as f64) as f32;
    }
    let index = &mesh.index;
    let mine: Vec<usize> = (0..mesh.faces())
        .filter(|&f| {
            let (a, b, c) = (index[f * 3], index[f * 3 + 1], index[f * 3 + 2]);
            mesh.own[f] == 1 && a != b && b != c && a != c
        })
        .collect();
    if mine.is_empty() {
        return None;
    }
    let (keep, runs) = seam_lines(mesh, g);
    take_seams(&mut positions, &keep, neighbours);
    straighten(&mut positions, &runs, &mesh.corners);
    for v in 0..count {
        if keep[v] == 1 {
            mesh.lock[v] = 1;
        }
    }
    let (rim_keep, rim_runs) = rim_lines(mesh, &positions, &keep);
    straighten(&mut positions, &rim_runs, &mesh.corners);
    for v in 0..count {
        if rim_keep[v] == 1 {
            mesh.lock[v] = 1;
        }
    }
    // Floors' corners are copies of their own, so where floor meets wall is a seam the simplifier
    // keeps whole from both sides; each carries its height.
    let (mut floor_side, mut wall_side) = (vec![false; count], vec![false; count]);
    for &f in &mine {
        for e in 0..3 {
            let v = index[f * 3 + e] as usize;
            if mesh.floor[f] >= 0 {
                floor_side[v] = true;
            } else {
                wall_side[v] = true;
            }
        }
    }
    let mut copy = vec![-1i64; count];
    let mut total = count;
    for v in 0..count {
        if floor_side[v] && wall_side[v] {
            copy[v] = total as i64;
            total += 1;
        }
    }
    let mut all = vec![0.0f32; total * 3];
    let mut heights = vec![0.0f32; total];
    let mut locks = vec![SimplifyVertex::None; total];
    let mut of = vec![0usize; total];
    all[..count * 3].copy_from_slice(&positions);
    for v in 0..count {
        locks[v] = lock_of(mesh.lock[v]);
        of[v] = v;
        if copy[v] < 0 {
            continue;
        }
        let w = copy[v] as usize;
        all.copy_within(v * 3..v * 3 + 3, w * 3);
        locks[w] = lock_of(mesh.lock[v]);
        of[w] = v;
    }
    let mut face_list = Vec::with_capacity(mine.len() * 3);
    for &f in &mine {
        for e in 0..3 {
            let v = index[f * 3 + e] as usize;
            let w = if mesh.floor[f] >= 0 && copy[v] >= 0 {
                copy[v] as usize
            } else {
                v
            };
            face_list.push(w as u32);
            if mesh.floor[f] >= 0 {
                heights[w] = positions[v * 3 + 1];
            }
        }
    }
    let weight = (error / error.min(FLOOR_ERROR_FT)) as f32;
    let bytes: Vec<u8> = all.iter().flat_map(|v| v.to_ne_bytes()).collect();
    let adapter = VertexDataAdapter::new(&bytes, 12, 0).expect("positions three floats a corner");
    let simplified = meshopt::simplify_with_attributes_and_locks(
        &face_list,
        &adapter,
        &heights,
        &[weight],
        4,
        &locks,
        0,
        error as f32,
        SimplifyOptions::Regularize | SimplifyOptions::Sparse | SimplifyOptions::ErrorAbsolute,
        None,
    );
    let mut remap = vec![-1i64; count];
    let mut out = Vec::new();
    let mut indices = Vec::with_capacity(simplified.len());
    for &w in &simplified {
        let v = of[w as usize];
        if remap[v] < 0 {
            remap[v] = (out.len() / 3) as i64;
            out.extend_from_slice(&positions[v * 3..v * 3 + 3]);
        }
        indices.push(remap[v] as u32);
    }
    Some(Baked {
        positions: out,
        indices,
    })
}

fn lock_of(lock: u8) -> SimplifyVertex {
    if lock == 1 {
        SimplifyVertex::Lock
    } else {
        SimplifyVertex::None
    }
}

/// Puts the rims round open spans where the ground's mouth meets them (caveBake.js holdRim).
fn hold_rim(mesh: &mut Mesh, g: &Grid) {
    let side = g.side;
    let level_at = |i: i64, k: i64| -> Option<f64> {
        if i < 0 || k < 0 || i >= side || k >= side {
            return None;
        }
        let l = g.level[(k * side + i) as usize];
        (l >= 0).then_some(f64::from(l))
    };
    let (pi, pk) = (g.x0 / VOXEL, g.z0 / VOXEL);
    let splits = |ci: i64, ck: i64| piece_splits_down(pi + ci, pk + ck);
    let mut into: Vec<usize> = (0..mesh.count).collect();
    let mut first: HashMap<i64, usize> = HashMap::new();
    let mut merged = false;
    for v in 0..mesh.count {
        let (i, j, k) = mesh.corner(v);
        let Some(rim) = rim_at(&level_at, i, k) else {
            continue;
        };
        if (j as f64) < rim.low || (j as f64) > rim.high {
            continue;
        }
        let key = k * (side + 1) + i;
        if let Some(&w) = first.get(&key) {
            into[v] = w;
            mesh.thin[w] |= mesh.thin[v];
            mesh.lock[w] |= mesh.lock[v];
            mesh.seam[w] |= mesh.seam[v];
            merged = true;
            continue;
        }
        first.insert(key, v);
        let cut = rim_cut(&level_at, i, k, &splits);
        mesh.verts[v * 3 + 1] = cut.map_or(rim.at, |c| c.at) * VOXEL_FT;
        if let Some(c) = cut {
            mesh.verts[v * 3] = (c.ci as f64 + 0.5) * VOXEL_FT;
            mesh.verts[v * 3 + 2] = (c.ck as f64 + 0.5) * VOXEL_FT;
        }
        mesh.fixed[v] = 1;
        mesh.lock[v] = 1;
    }
    if merged {
        merge_corners(mesh, &into);
    }
}

/// Where a network's open spans meet the ground (v2/mouthRim.js): a rim at a corner of the 4 ft
/// columns, the least and most of the open ones' levels round it and its height, their middle.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Rim {
    pub low: f64,
    pub high: f64,
    pub at: f64,
}

/// A column's rim level, the bottom of its highest open span's top voxel, in feet; or None.
pub fn rim_level(spans: &[AirSpan]) -> Option<f64> {
    spans
        .iter()
        .filter(|s| s.open)
        .map(|s| (s.ceiling - VOXEL) as f64)
        .reduce(f64::max)
}

/// The rim at the corner of columns (i, k), their northwest corner; None where none of the four
/// columns round it is open, or all are.
pub(crate) fn rim_at(level_at: &impl Fn(i64, i64) -> Option<f64>, i: i64, k: i64) -> Option<Rim> {
    let (mut low, mut high, mut shut) = (f64::INFINITY, f64::NEG_INFINITY, false);
    for (ci, ck) in [(i - 1, k - 1), (i, k - 1), (i - 1, k), (i, k)] {
        match level_at(ci, ck) {
            None => shut = true,
            Some(l) => (low, high) = (low.min(l), high.max(l)),
        }
    }
    (shut && low <= high).then(|| Rim {
        low,
        high,
        at: (low + high) / 2.0,
    })
}

/// Where a rim's corner is cut off across one column's diagonal: the column, whose middle the
/// corner goes to, and the rim's height there.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Cut {
    pub ci: i64,
    pub ck: i64,
    pub at: f64,
}

/// Whether the rim's corner of columns (i, k) is cut off, across one column's diagonal (mouthRim.js
/// rimCut).
pub(crate) fn rim_cut(
    level_at: &impl Fn(i64, i64) -> Option<f64>,
    i: i64,
    k: i64,
    splits_down: &impl Fn(i64, i64) -> bool,
) -> Option<Cut> {
    let (ci, ck, ends) = cut_across(level_at, i, k, splits_down)?;
    if ends
        .iter()
        .any(|&(a, b)| cut_across(level_at, a, b, splits_down).is_some())
    {
        return None;
    }
    let a = rim_at(level_at, ends[0].0, ends[0].1)?;
    let c = rim_at(level_at, ends[1].0, ends[1].1)?;
    Some(Cut {
        ci,
        ck,
        at: (a.at + c.at) / 2.0,
    })
}

type Across = (i64, i64, [(i64, i64); 2]);

fn cut_across(
    level_at: &impl Fn(i64, i64) -> Option<f64>,
    i: i64,
    k: i64,
    splits_down: &impl Fn(i64, i64) -> bool,
) -> Option<Across> {
    let round = [(i - 1, k - 1), (i, k - 1), (i - 1, k), (i, k)];
    let open = round.map(|(ci, ck)| level_at(ci, ck).is_some());
    let count = open.iter().filter(|&&o| o).count();
    if count != 1 && count != 3 {
        return None;
    }
    let is_open = count == 1;
    let (ci, ck) = round[open.iter().position(|&o| o == is_open)?];
    let (u, v) = (i - ci, k - ck);
    let far = [
        (if u != 0 { ci - 1 } else { ci + 1 }, ck),
        (ci, if v != 0 { ck - 1 } else { ck + 1 }),
    ];
    if far.iter().any(|&(a, b)| level_at(a, b).is_some() != is_open) {
        return None;
    }
    if splits_down(ci, ck) != (u != v) {
        return None;
    }
    Some((ci, ck, [(ci + 1 - u, ck + v), (ci + u, ck + 1 - v)]))
}

/// An edge's key, its corners in order.
fn edge_key(a: u32, b: u32, count: usize) -> u64 {
    let (a, b) = (a.min(b) as u64, a.max(b) as u64);
    a * count as u64 + b
}

/// Corners linked along lines, each to those it's joined to, in the order they're found.
type Links = IndexMap<u32, Vec<u32>>;

fn links_of(sides: &IndexMap<u64, u8>, count: usize) -> Links {
    let mut next: Links = IndexMap::new();
    for (&key, &both) in sides {
        if both != 3 {
            continue;
        }
        let (a, b) = ((key / count as u64) as u32, (key % count as u64) as u32);
        next.entry(a).or_default().push(b);
        next.entry(b).or_default().push(a);
    }
    next
}

/// The section's seams as lines (caveBake.js seamLines): which seam corners are kept, and the runs
/// of corners between two kept ones.
fn seam_lines(mesh: &Mesh, g: &Grid) -> (Vec<u8>, Vec<Vec<u32>>) {
    let (count, corners, index) = (mesh.count, &mesh.corners, &mesh.index);
    let (lo, hi) = (g.lo, g.hi);
    let edge_of = |c: i64| c == lo || c == hi;
    let on = |v: u32| {
        let v = v as usize;
        u8::from(edge_of(corners[v * 3])) + u8::from(edge_of(corners[v * 3 + 2]))
    };
    let along = |a: u32, b: u32| {
        let (a, b) = (a as usize, b as usize);
        (corners[a * 3] == corners[b * 3] && edge_of(corners[a * 3]))
            || (corners[a * 3 + 2] == corners[b * 3 + 2] && edge_of(corners[a * 3 + 2]))
    };
    let mut sides: IndexMap<u64, u8> = IndexMap::new();
    for f in 0..mesh.faces() {
        for e in 0..3 {
            let (a, b) = (index[f * 3 + e], index[f * 3 + (e + 1) % 3]);
            if on(a) == 0 || on(b) == 0 || !along(a, b) {
                continue;
            }
            *sides.entry(edge_key(a, b, count)).or_default() |= if mesh.own[f] == 1 { 1 } else { 2 };
        }
    }
    let next = links_of(&sides, count);
    let (gx, gz) = (g.x0 / VOXEL, g.z0 / VOXEL);
    let place = |v: u32| {
        let v = v as usize;
        [corners[v * 3] + gx, corners[v * 3 + 1], corners[v * 3 + 2] + gz]
    };
    let earlier = |a: &u32, b: &u32| place(*a).cmp(&place(*b));
    let mut keep = vec![0u8; count];
    for (&v, ns) in &next {
        if ns.len() != 2 || on(v) == 2 {
            keep[v as usize] = 1;
        }
    }
    let mut runs: Vec<Vec<u32>> = Vec::new();
    let mut walked: HashSet<u64> = HashSet::new();
    let walk = |from: u32, to: u32, keep: &[u8], walked: &mut HashSet<u64>| -> Vec<u32> {
        let mut run = vec![from];
        let (mut prev, mut at) = (from, to);
        walked.insert(edge_key(prev, at, count));
        while keep[at as usize] == 0 {
            run.push(at);
            let ns = &next[&at];
            let step = ns
                .iter()
                .copied()
                .find(|&n| n != prev && !walked.contains(&edge_key(at, n, count)))
                .or_else(|| ns.iter().copied().find(|&n| n != prev));
            let Some(step) = step else { break };
            (prev, at) = (at, step);
            walked.insert(edge_key(prev, at, count));
        }
        run.push(at);
        run
    };
    let mut starts: Vec<u32> = next.keys().copied().filter(|&v| keep[v as usize] == 1).collect();
    starts.sort_by(earlier);
    for v in starts {
        let mut ns = next[&v].clone();
        ns.sort_by(earlier);
        for n in ns {
            if !walked.contains(&edge_key(v, n, count)) {
                let run = walk(v, n, &keep, &mut walked);
                runs.push(run);
            }
        }
    }
    // loops with no kept corner keep their earliest
    let mut all: Vec<u32> = next.keys().copied().collect();
    all.sort_by(earlier);
    for v in all {
        if keep[v as usize] == 1 || next[&v].iter().all(|&n| walked.contains(&edge_key(v, n, count))) {
            continue;
        }
        keep[v as usize] = 1;
        let mut ns = next[&v].clone();
        ns.sort_by(earlier);
        for n in ns {
            if !walked.contains(&edge_key(v, n, count)) {
                let run = walk(v, n, &keep, &mut walked);
                runs.push(run);
            }
        }
    }
    // each run simplified as a line (Douglas-Peucker) on where its corners began
    let placef = |v: u32| place(v).map(|c| c as f64);
    let mut split = Vec::new();
    fn simplify_run(
        run: &[u32],
        keep: &mut [u8],
        split: &mut Vec<Vec<u32>>,
        placef: &impl Fn(u32) -> [f64; 3],
        earlier: &impl Fn(&u32, &u32) -> std::cmp::Ordering,
    ) {
        let (a, b) = (placef(run[0]), placef(run[run.len() - 1]));
        let (mut far, mut at) = (SEAM_LINE_FT / VOXEL_FT, None::<usize>);
        for q in 1..run.len().saturating_sub(1) {
            let d = line_distance(placef(run[q]), a, b);
            if d > far || (d == far && at.is_some_and(|at| earlier(&run[q], &run[at]).is_lt())) {
                (far, at) = (d, Some(q));
            }
        }
        let Some(at) = at else {
            split.push(run.to_vec());
            return;
        };
        keep[run[at] as usize] = 1;
        simplify_run(&run[..=at], keep, split, placef, earlier);
        simplify_run(&run[at..], keep, split, placef, earlier);
    }
    for run in &runs {
        simplify_run(run, &mut keep, &mut split, &placef, &earlier);
    }
    (keep, split)
}

/// The floors' rims as lines (caveBake.js rimLines): the edges between a floor face of the
/// section's own and another of its own.
fn rim_lines(mesh: &Mesh, positions: &[f32], seam: &[u8]) -> (Vec<u8>, Vec<Vec<u32>>) {
    let (count, index) = (mesh.count, &mesh.index);
    let mut sides: IndexMap<u64, u8> = IndexMap::new();
    for f in 0..mesh.faces() {
        if mesh.own[f] == 0 {
            continue;
        }
        for e in 0..3 {
            let (a, b) = (index[f * 3 + e], index[f * 3 + (e + 1) % 3]);
            if a == b {
                continue;
            }
            *sides.entry(edge_key(a, b, count)).or_default() |= if mesh.floor[f] >= 0 { 1 } else { 2 };
        }
    }
    let next = links_of(&sides, count);
    let mut keep = vec![0u8; count];
    for (&v, ns) in &next {
        if ns.len() != 2 || seam[v as usize] == 1 {
            keep[v as usize] = 1;
        }
    }
    let mut walked: HashSet<u64> = HashSet::new();
    let mut runs: Vec<Vec<u32>> = Vec::new();
    let walk = |from: u32, to: u32, keep: &[u8], walked: &mut HashSet<u64>| -> Vec<u32> {
        let mut run = vec![from];
        let (mut prev, mut at) = (from, to);
        walked.insert(edge_key(prev, at, count));
        while keep[at as usize] == 0 {
            run.push(at);
            let step = next[&at]
                .iter()
                .copied()
                .find(|&n| n != prev && !walked.contains(&edge_key(at, n, count)));
            let Some(step) = step else { break };
            (prev, at) = (at, step);
            walked.insert(edge_key(prev, at, count));
        }
        run.push(at);
        run
    };
    let keys: Vec<u32> = next.keys().copied().collect();
    for &v in &keys {
        if keep[v as usize] == 1 {
            for &n in &next[&v] {
                if !walked.contains(&edge_key(v, n, count)) {
                    let run = walk(v, n, &keep, &mut walked);
                    runs.push(run);
                }
            }
        }
    }
    // loops with no kept corner keep their lowest numbered
    let mut sorted = keys.clone();
    sorted.sort();
    for v in sorted {
        if keep[v as usize] == 1 || next[&v].iter().all(|&n| walked.contains(&edge_key(v, n, count))) {
            continue;
        }
        keep[v as usize] = 1;
        for &n in &next[&v] {
            if !walked.contains(&edge_key(v, n, count)) {
                let run = walk(v, n, &keep, &mut walked);
                runs.push(run);
            }
        }
    }
    let at = |v: u32| {
        let v = v as usize * 3;
        [
            f64::from(positions[v]),
            f64::from(positions[v + 1]),
            f64::from(positions[v + 2]),
        ]
    };
    let mut split = Vec::new();
    fn simplify_run(run: &[u32], keep: &mut [u8], split: &mut Vec<Vec<u32>>, at: &impl Fn(u32) -> [f64; 3]) {
        let (a, b) = (at(run[0]), at(run[run.len() - 1]));
        let (mut far, mut most) = (RIM_LINE_FT, None::<usize>);
        for (q, &v) in run.iter().enumerate().skip(1).take(run.len().saturating_sub(2)) {
            let d = line_distance(at(v), a, b);
            if d > far {
                (far, most) = (d, Some(q));
            }
        }
        // a closed run, its ends one corner, keeps its farthest corner from it too
        if most.is_none() && run[0] == run[run.len() - 1] && run.len() > 3 {
            most = Some(run.len() / 2);
        }
        let Some(most) = most else {
            split.push(run.to_vec());
            return;
        };
        keep[run[most] as usize] = 1;
        simplify_run(&run[..=most], keep, split, at);
        simplify_run(&run[most..], keep, split, at);
    }
    for run in &runs {
        simplify_run(run, &mut keep, &mut split, &at);
    }
    (keep, split)
}

/// Moves each seam corner onto the nearest corner of `neighbours` within SEAM_FT, exactly.
fn take_seams(positions: &mut [f32], seam: &[u8], neighbours: &[Vec<f32>]) {
    let cell = |x: f64| (x / SEAM_FT).floor() as i64;
    let mut theirs: HashMap<(i64, i64, i64), Vec<[f32; 3]>> = HashMap::new();
    for p in neighbours {
        for q in p.as_chunks::<3>().0 {
            let key = (
                cell(f64::from(q[0])),
                cell(f64::from(q[1])),
                cell(f64::from(q[2])),
            );
            theirs.entry(key).or_default().push(*q);
        }
    }
    if theirs.is_empty() {
        return;
    }
    for v in 0..seam.len() {
        if seam[v] == 0 {
            continue;
        }
        let [x, y, z] = [0, 1, 2].map(|k| f64::from(positions[v * 3 + k]));
        let (mut best, mut far) = (None, SEAM_FT);
        for dz in -1..=1 {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let Some(qs) = theirs.get(&(cell(x) + dx, cell(y) + dy, cell(z) + dz)) else {
                        continue;
                    };
                    for q in qs {
                        let d = hypot3(f64::from(q[0]) - x, f64::from(q[1]) - y, f64::from(q[2]) - z);
                        if d < far {
                            (best, far) = (Some(*q), d);
                        }
                    }
                }
            }
        }
        if let Some(q) = best {
            positions[v * 3..v * 3 + 3].copy_from_slice(&q);
        }
    }
}

/// How far p is from the segment a to b.
fn line_distance(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ap = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let l2 = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
    let t = if l2 != 0.0 {
        ((ap[0] * ab[0] + ap[1] * ab[1] + ap[2] * ab[2]) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    hypot3(ap[0] - t * ab[0], ap[1] - t * ab[1], ap[2] - t * ab[2])
}

/// Lays each run's inner corners on the straight line between its kept ends, as far along as they
/// began along the run.
fn straighten(positions: &mut [f32], runs: &[Vec<u32>], corners: &[i64]) {
    for run in runs {
        if run.len() < 3 {
            continue;
        }
        let mut steps = vec![0.0f64];
        for q in 1..run.len() {
            let (a, b) = (run[q - 1] as usize * 3, run[q] as usize * 3);
            let d = hypot3(
                (corners[b] - corners[a]) as f64,
                (corners[b + 1] - corners[a + 1]) as f64,
                (corners[b + 2] - corners[a + 2]) as f64,
            );
            steps.push(steps[q - 1] + d);
        }
        let (a, b) = (run[0] as usize * 3, run[run.len() - 1] as usize * 3);
        let last = steps[steps.len() - 1];
        for q in 1..run.len() - 1 {
            let t = steps[q] / last;
            for k in 0..3 {
                let (pa, pb) = (f64::from(positions[a + k]), f64::from(positions[b + k]));
                positions[run[q] as usize * 3 + k] = (pa + t * (pb - pa)) as f32;
            }
        }
    }
}

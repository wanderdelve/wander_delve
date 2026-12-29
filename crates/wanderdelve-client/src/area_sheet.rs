//! The sheet an effect area is drawn as: laid over every surface facing up inside it, a layer for
//! each run of surfaces near one another, its edges smoothed, and a low curtain standing round
//! them. It's sampled on the same surfaces the server hits those standing on
//! (`wanderdelve_nav::cover`).

use std::collections::{BTreeMap, VecDeque};

use wanderdelve_nav::cover::Cover;
use wanderdelve_render::shapes::{Mesh, ShapeVertex};

/// How far apart its points are, in feet.
pub const STEP_FT: f64 = 1.0;

/// How near in height neighbouring points' surfaces have to be to join one layer, in feet.
pub const JOIN_FT: f64 = 3.0;

/// The fewest points a layer, or a hole in one, keeps: fewer, and the layer's dropped or the hole
/// filled.
pub const LEAST_POINTS: usize = 7;

/// How tall its curtain stands, and how far over the surface the sheet lies, in feet.
pub const CURTAIN_FT: f32 = 1.0;
const LIFT_FT: f32 = 0.08;

/// The most points it's sampled at across, so a broad one's still quick to build.
const MOST_ACROSS: usize = 160;

/// How far its texture stretches before it repeats, in feet.
pub const REPEAT_FT: f32 = 8.0;

/// An effect area's sheet: the layers laid over its surfaces, and the curtain round their edges.
#[derive(Debug, Clone, Default)]
pub struct Sheet {
    pub floor: Mesh,
    pub curtain: Mesh,
}

/// One layer: the height at each point of the grid it's on.
type Layer = BTreeMap<(usize, usize), f64>;

/// The sheet over what `cover` covers, `surfaces` giving the heights of what faces up at (x, z).
pub fn build(cover: &Cover, surfaces: &dyn Fn(f64, f64) -> Vec<f64>) -> Sheet {
    let (low, high) = cover.bounds();
    let step = STEP_FT.max((high[0] - low[0]).max(high[1] - low[1]) / MOST_ACROSS as f64);
    let nx = ((high[0] - low[0]) / step).ceil() as usize + 1;
    let nz = ((high[1] - low[1]) / step).ceil() as usize + 1;
    let place = |i: usize, j: usize| [low[0] + i as f64 * step, low[1] + j as f64 * step];
    // Each point's covered surfaces.
    let mut found: Vec<Vec<f64>> = Vec::with_capacity(nx * nz);
    for j in 0..nz {
        for i in 0..nx {
            let [x, z] = place(i, j);
            found.push(
                surfaces(x, z)
                    .into_iter()
                    .filter(|&h| cover.holds([x, h, z], 0.0))
                    .collect(),
            );
        }
    }
    let mut sheet = Sheet::default();
    for layer in layers(&found, nx, nz) {
        lay(&mut sheet, &layer, nx, nz, &place, &|p| cover.holds(p, 0.0));
    }
    sheet
}

/// The surfaces joined into layers: those at neighbouring points within JOIN_FT of each other are
/// one layer. Small ones are dropped, and small holes in them filled.
fn layers(found: &[Vec<f64>], nx: usize, nz: usize) -> Vec<Layer> {
    let index = |i: usize, j: usize| j * nx + i;
    let mut seen: Vec<Vec<bool>> = found.iter().map(|f| vec![false; f.len()]).collect();
    let mut out = Vec::new();
    for start in 0..found.len() {
        for k in 0..found[start].len() {
            if seen[start][k] {
                continue;
            }
            let mut layer = Layer::new();
            let mut queue = VecDeque::from([(start, k)]);
            seen[start][k] = true;
            while let Some((p, k)) = queue.pop_front() {
                let (i, j) = (p % nx, p / nx);
                let h = found[p][k];
                layer.entry((i, j)).or_insert(h);
                for (di, dj) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)] {
                    let (ni, nj) = (i as i64 + di, j as i64 + dj);
                    if ni < 0 || nj < 0 || ni >= nx as i64 || nj >= nz as i64 {
                        continue;
                    }
                    let q = index(ni as usize, nj as usize);
                    // The nearest there, if it's near enough.
                    let near = found[q]
                        .iter()
                        .enumerate()
                        .filter(|(_, g)| (*g - h).abs() <= JOIN_FT)
                        .min_by(|a, b| (a.1 - h).abs().total_cmp(&(b.1 - h).abs()));
                    if let Some((m, _)) = near
                        && !seen[q][m]
                    {
                        seen[q][m] = true;
                        queue.push_back((q, m));
                    }
                }
            }
            if layer.len() >= LEAST_POINTS {
                fill_holes(&mut layer, nx, nz);
                out.push(layer);
            }
        }
    }
    out
}

/// Fills a layer's holes of fewer than LEAST_POINTS points, at the height of the layer round them.
fn fill_holes(layer: &mut Layer, nx: usize, nz: usize) {
    let mut outside = vec![false; nx * nz];
    let mut checked = vec![false; nx * nz];
    // What's reached from the grid's edge without crossing the layer is outside it, not a hole.
    let mut queue = VecDeque::new();
    for j in 0..nz {
        for i in 0..nx {
            if (i == 0 || j == 0 || i == nx - 1 || j == nz - 1) && !layer.contains_key(&(i, j)) {
                outside[j * nx + i] = true;
                queue.push_back((i, j));
            }
        }
    }
    spread(&mut queue, &mut outside, layer, nx, nz);
    for j in 0..nz {
        for i in 0..nx {
            let p = j * nx + i;
            if outside[p] || checked[p] || layer.contains_key(&(i, j)) {
                continue;
            }
            let mut hole = vec![false; nx * nz];
            hole[p] = true;
            let mut queue = VecDeque::from([(i, j)]);
            spread(&mut queue, &mut hole, layer, nx, nz);
            let points: Vec<(usize, usize)> = (0..nx * nz)
                .filter(|&q| hole[q])
                .map(|q| (q % nx, q / nx))
                .collect();
            for &(a, b) in &points {
                checked[b * nx + a] = true;
            }
            if points.len() >= LEAST_POINTS {
                continue;
            }
            let round: Vec<f64> = points
                .iter()
                .flat_map(|&(a, b)| neighbours(a, b, nx, nz))
                .filter_map(|n| layer.get(&n).copied())
                .collect();
            let h = round.iter().sum::<f64>() / round.len().max(1) as f64;
            for p in points {
                layer.insert(p, h);
            }
        }
    }
}

/// Marks in `mark` every point reached from those queued without crossing the layer.
fn spread(queue: &mut VecDeque<(usize, usize)>, mark: &mut [bool], layer: &Layer, nx: usize, nz: usize) {
    while let Some((i, j)) = queue.pop_front() {
        for (a, b) in neighbours(i, j, nx, nz) {
            let q = b * nx + a;
            if !mark[q] && !layer.contains_key(&(a, b)) {
                mark[q] = true;
                queue.push_back((a, b));
            }
        }
    }
}

fn neighbours(i: usize, j: usize, nx: usize, nz: usize) -> impl Iterator<Item = (usize, usize)> {
    [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)]
        .into_iter()
        .map(move |(di, dj)| (i as i64 + di, j as i64 + dj))
        .filter(move |&(a, b)| a >= 0 && b >= 0 && a < nx as i64 && b < nz as i64)
        .map(|(a, b)| (a as usize, b as usize))
}

/// Lays a layer into the sheet by marching squares: each square of four points is covered as far
/// as its points in the layer, cut half way to those out of it, and the cut gets a curtain.
fn lay(
    sheet: &mut Sheet,
    layer: &Layer,
    nx: usize,
    nz: usize,
    place: &dyn Fn(usize, usize) -> [f64; 2],
    holds: &dyn Fn([f64; 3]) -> bool,
) {
    let up = [0.0, 1.0, 0.0];
    for j in 0..nz.saturating_sub(1) {
        for i in 0..nx.saturating_sub(1) {
            // Round the square: its corners, and the middles of its sides after each.
            let corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            let heights: Vec<Option<f64>> = corners.iter().map(|c| layer.get(c).copied()).collect();
            if heights.iter().all(Option::is_none) {
                continue;
            }
            let mut ring: Vec<([f64; 3], bool)> = Vec::new();
            for k in 0..4 {
                let (a, b) = (k, (k + 1) % 4);
                let pa = place(corners[a].0, corners[a].1);
                if let Some(h) = heights[a] {
                    ring.push(([pa[0], h, pa[1]], true));
                }
                if heights[a].is_some() != heights[b].is_some() {
                    let pb = place(corners[b].0, corners[b].1);
                    let h = heights[a].or(heights[b]).expect("one's in the layer");
                    let (inner, outer) = if heights[a].is_some() { (pa, pb) } else { (pb, pa) };
                    let [x, z] = cut(inner, outer, h, holds);
                    ring.push(([x, h, z], false));
                }
            }
            // The covered part's a convex ring but where two opposite corners alone are in it:
            // then each is its own corner, cut off.
            let opposite = heights.iter().filter(|h| h.is_some()).count() == 2
                && heights[0].is_some() == heights[2].is_some();
            let pieces: Vec<Vec<([f64; 3], bool)>> = if opposite {
                let n = ring.len();
                (0..n)
                    .filter(|&k| ring[k].1)
                    .map(|k| vec![ring[(k + n - 1) % n], ring[k], ring[(k + 1) % n]])
                    .collect()
            } else {
                vec![ring]
            };
            for piece in pieces {
                fan(&mut sheet.floor, &piece, up);
                // The cut: from each cut point to the next, where both are cut points.
                for k in 0..piece.len() {
                    let (a, b) = (piece[k], piece[(k + 1) % piece.len()]);
                    if !a.1 && !b.1 {
                        wall(&mut sheet.curtain, a.0, b.0);
                    }
                }
            }
            // Where the layer runs to the grid's edge, it's cut there too.
            for k in 0..4 {
                let (a, b) = (corners[k], corners[(k + 1) % 4]);
                let on_edge = |c: (usize, usize)| c.0 == 0 || c.1 == 0 || c.0 == nx - 1 || c.1 == nz - 1;
                let along = (a.0 == b.0 && (a.0 == 0 || a.0 == nx - 1))
                    || (a.1 == b.1 && (a.1 == 0 || a.1 == nz - 1));
                if along && on_edge(a) && on_edge(b) {
                    let (Some(ha), Some(hb)) = (heights[k], heights[(k + 1) % 4]) else {
                        continue;
                    };
                    let (pa, pb) = (place(a.0, a.1), place(b.0, b.1));
                    wall(&mut sheet.curtain, [pa[0], ha, pa[1]], [pb[0], hb, pb[1]]);
                }
            }
        }
    }
}

/// Where the side from `inner`, in the layer, to `outer`, out of it, leaves the shape, at height h;
/// half way, where the shape holds both ends and something else cuts the layer.
fn cut(inner: [f64; 2], outer: [f64; 2], h: f64, holds: &dyn Fn([f64; 3]) -> bool) -> [f64; 2] {
    let at = |t: f64| {
        [
            inner[0] + (outer[0] - inner[0]) * t,
            inner[1] + (outer[1] - inner[1]) * t,
        ]
    };
    let inside = |t: f64| {
        let [x, z] = at(t);
        holds([x, h, z])
    };
    if inside(1.0) || !inside(0.0) {
        return at(0.5);
    }
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..8 {
        let mid = (lo + hi) / 2.0;
        if inside(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    at((lo + hi) / 2.0)
}

fn vertex(p: [f64; 3], lift: f32, normal: [f32; 3], uv: [f32; 2]) -> ShapeVertex {
    ShapeVertex {
        place: [p[0] as f32, p[1] as f32 + lift, p[2] as f32],
        normal,
        uv,
    }
}

/// Adds a convex ring of points as a fan of triangles facing up.
fn fan(mesh: &mut Mesh, ring: &[([f64; 3], bool)], up: [f32; 3]) {
    if ring.len() < 3 {
        return;
    }
    let first = mesh.corners.len() as u32;
    for (p, _) in ring {
        let uv = [p[0] as f32 / REPEAT_FT, p[2] as f32 / REPEAT_FT];
        mesh.corners.push(vertex(*p, LIFT_FT, up, uv));
    }
    for k in 1..ring.len() as u32 - 1 {
        mesh.triangles.extend([first, first + k + 1, first + k]);
    }
}

/// Adds a curtain CURTAIN_FT tall from a to b, its texture running along it and up.
fn wall(mesh: &mut Mesh, a: [f64; 3], b: [f64; 3]) {
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let long = dx.hypot(dz);
    if long < 1e-9 {
        return;
    }
    let normal = [(dz / long) as f32, 0.0, (-dx / long) as f32];
    let u = |p: [f64; 3]| (p[0] + p[2]) as f32 / REPEAT_FT;
    let first = mesh.corners.len() as u32;
    for (p, v) in [(a, 0.0), (b, 0.0), (b, 1.0), (a, 1.0)] {
        // Its texture's held from half way up, so only its top fades.
        mesh.corners
            .push(vertex(p, LIFT_FT + v * CURTAIN_FT, normal, [u(p), 0.5 + v / 2.0]));
    }
    mesh.triangles
        .extend([first, first + 1, first + 2, first, first + 2, first + 3]);
}

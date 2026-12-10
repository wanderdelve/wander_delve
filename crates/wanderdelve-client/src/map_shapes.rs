//! The shapes the map draws the ground as, a port of the old client's `mapShapes.js`: from the
//! platters' parts, a cell each, the land, and the ground you can't reach. Steep cells are
//! blocked, small specks of them let through, and everything you can't walk or swim to from the
//! sea or the places given is filled in. Each mask is blurred and traced where it's partway up,
//! so its edges come out smoothed into closed outlines, then filled as triangles to draw.

use std::collections::HashMap;

use wanderdelve_ground::platter::{PLATTER_TILES, Platter, STEEP_STEPS};

use crate::map::{PART_FT, TILE_PARTS};

/// A platter's cells a side.
const SIDE: usize = PLATTER_TILES as usize * TILE_PARTS;
/// A cell at least half steep is blocked.
pub const BLOCK_STEPS: u8 = STEEP_STEPS.div_ceil(2);
/// Blocked patches smaller than this many cells are let through.
pub const SPECK: usize = 8;
/// How far water's surface can rise from a cell to the next for you to swim on up it, in feet:
/// under a cascade's slope, an eighth, since a cell's level is its water's average. More is a
/// falls, which you can swim down but not up.
pub const SWIM_RISE_FT: f32 = PART_FT as f32 / 8.0 * 0.75;
/// Climbing into a cell this much steep or more, by more than `CLIMB_RISE_FT`, is taken as
/// blocked: its steep cells likely lie across the way up in bands, as in a stepped gully.
pub const UPHILL_STEPS: u8 = STEEP_STEPS.div_ceil(5);
pub const CLIMB_RISE_FT: f32 = 4.0;
/// The sea's level, in feet, past the tiles.
const SEA_LEVEL_FT: f32 = 0.0;

/// The continent's cells, padded a cell all round: `kind` 0 for no tile, 1 land, 2 water;
/// `level` the water's surface, NaN on land; `top` the ground's height, or the water's where it's
/// higher; `steep` each cell's steep share, in 63rds. `x0` and `z0` are the first cell's.
#[derive(Debug, Clone)]
pub struct Grid {
    pub w: usize,
    pub h: usize,
    pub x0: i64,
    pub z0: i64,
    pub kind: Vec<u8>,
    level: Vec<f32>,
    top: Vec<f32>,
    steep: Vec<u8>,
}

/// The grid of the platters' parts, or None with no platters.
pub fn grid(platters: &[((i64, i64), &Platter)]) -> Option<Grid> {
    let px0 = platters.iter().map(|(at, _)| at.0).min()?;
    let pz0 = platters.iter().map(|(at, _)| at.1).min()?;
    let px1 = platters.iter().map(|(at, _)| at.0).max()?;
    let pz1 = platters.iter().map(|(at, _)| at.1).max()?;
    let w = (px1 - px0 + 1) as usize * SIDE + 2;
    let h = (pz1 - pz0 + 1) as usize * SIDE + 2;
    let mut g = Grid {
        w,
        h,
        x0: px0 * SIDE as i64 - 1,
        z0: pz0 * SIDE as i64 - 1,
        kind: vec![0; w * h],
        level: vec![SEA_LEVEL_FT; w * h],
        top: vec![SEA_LEVEL_FT; w * h],
        steep: vec![0; w * h],
    };
    let corners = TILE_PARTS + 1;
    for ((px, pz), platter) in platters {
        for (&index, tile) in &platter.tiles {
            let ci = (px - px0) as usize * SIDE + (index % PLATTER_TILES as usize) * TILE_PARTS + 1;
            let cj = (pz - pz0) as usize * SIDE + (index / PLATTER_TILES as usize) * TILE_PARTS + 1;
            for b in 0..TILE_PARTS {
                for a in 0..TILE_PARTS {
                    let part = b * TILE_PARTS + a;
                    let k = (cj + b) * w + ci + a;
                    let c = b * corners + a;
                    let hs = &tile.heights;
                    let ground = hs.get(c..=c + corners + 1).map_or(0.0, |_| {
                        (hs[c] + hs[c + 1] + hs[c + corners] + hs[c + corners + 1]) / 4.0
                    });
                    let water = tile.water.as_ref().and_then(|w| w.get(part).copied().flatten());
                    g.kind[k] = if water.is_some() { 2 } else { 1 };
                    g.level[k] = water.unwrap_or(f32::NAN);
                    g.top[k] = water.map_or(ground, |l| ground.max(l));
                    g.steep[k] = tile
                        .steep
                        .as_ref()
                        .and_then(|s| s.get(part).copied())
                        .unwrap_or(0);
                }
            }
        }
    }
    Some(g)
}

/// Spreads `queue`'s first `length` cells to every cell connected to them that `open(next,
/// from)` lets in, marking them in `seen`, by their sides, or by their corners too. Gives how
/// many it holds then.
fn spread(
    g: &Grid,
    queue: &mut Vec<usize>,
    seen: &mut [bool],
    corners: bool,
    mut open: impl FnMut(usize, usize) -> bool,
) -> usize {
    const SIDES: [(isize, isize); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
    const ALL: [(isize, isize); 8] = [
        (-1, 0),
        (1, 0),
        (0, -1),
        (0, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
        (1, 1),
    ];
    let steps: &[(isize, isize)] = if corners { &ALL } else { &SIDES };
    let mut head = 0;
    while head < queue.len() {
        let k = queue[head];
        head += 1;
        let (i, j) = ((k % g.w) as isize, (k / g.w) as isize);
        for (di, dj) in steps {
            let (ni, nj) = (i + di, j + dj);
            if ni < 0 || nj < 0 || ni >= g.w as isize || nj >= g.h as isize {
                continue;
            }
            let n = nj as usize * g.w + ni as usize;
            if seen[n] || !open(n, k) {
                continue;
            }
            seen[n] = true;
            queue.push(n);
        }
    }
    queue.len()
}

/// Which cells are land.
pub fn land_mask(g: &Grid) -> Vec<bool> {
    g.kind.iter().map(|&k| k == 1).collect()
}

/// Which cells you can't reach: cells blocked, or walled off by blocked ones from the sea and
/// from `seeds`, [x, z] in feet. Water's reached by swimming, but not up a falls.
pub fn solid_mask(g: &Grid, seeds: &[[f64; 2]]) -> Vec<bool> {
    let n = g.w * g.h;
    let mut blocked: Vec<bool> = (0..n)
        .map(|k| g.kind[k] == 1 && g.steep[k] >= BLOCK_STEPS)
        .collect();
    // Small specks are let through, a speck's cells touching by their corners too, so a cliff
    // running slantwise stays whole.
    let mut seen = vec![false; n];
    let mut queue = Vec::new();
    for k in 0..n {
        if !blocked[k] || seen[k] {
            continue;
        }
        seen[k] = true;
        queue.clear();
        queue.push(k);
        let size = spread(g, &mut queue, &mut seen, true, |m, _| blocked[m]);
        if size < SPECK {
            for &q in &queue {
                blocked[q] = false;
            }
        }
    }
    // Reach from the sea and the seeds.
    seen.fill(false);
    queue.clear();
    for k in 0..n {
        if g.kind[k] == 0 {
            seen[k] = true;
            queue.push(k);
        }
    }
    for [x, z] in seeds {
        let i = (x / PART_FT).floor() as i64 - g.x0;
        let j = (z / PART_FT).floor() as i64 - g.z0;
        if i < 0 || j < 0 || i >= g.w as i64 || j >= g.h as i64 {
            continue;
        }
        let k = j as usize * g.w + i as usize;
        if !seen[k] && !blocked[k] {
            seen[k] = true;
            queue.push(k);
        }
    }
    // A rise past what's allowed shuts a way; one that can't be told, as from land, doesn't.
    let rises = |by: f32, most: f32| by > most;
    spread(g, &mut queue, &mut seen, false, |m, from| {
        !blocked[m]
            && !rises(g.level[m] - g.level[from], SWIM_RISE_FT)
            && !(g.steep[m] >= UPHILL_STEPS && rises(g.top[m] - g.top[from], CLIMB_RISE_FT))
    });
    (0..n).map(|k| g.kind[k] != 0 && !seen[k]).collect()
}

/// The mask's thin parts: its cells in no 3×3 block of its cells, like a cliff a cell or two
/// across, which smoothing the mask as a whole wipes out.
pub fn thin_mask(mask: &[bool], g: &Grid) -> Vec<bool> {
    let (w, h) = (g.w, g.h);
    let mut core = vec![false; w * h];
    for j in 1..h.saturating_sub(1) {
        for i in 1..w.saturating_sub(1) {
            core[j * w + i] = (0..3).all(|dj| (0..3).all(|di| mask[(j + dj - 1) * w + i + di - 1]));
        }
    }
    (0..w * h)
        .map(|k| {
            let (i, j) = ((k % w) as isize, (k / w) as isize);
            mask[k]
                && !(-1..=1).any(|dj| {
                    (-1..=1).any(|di| {
                        let (ni, nj) = (i + di, j + dj);
                        ni >= 0
                            && nj >= 0
                            && ni < w as isize
                            && nj < h as isize
                            && core[nj as usize * w + ni as usize]
                    })
                })
        })
        .collect()
}

/// How a mask's blurred: by a 3×3 kernel of ones, or one weighting the middle twice, which keeps
/// more of a line a cell wide.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kernel {
    Box,
    Soft,
}

impl Kernel {
    fn middle(self) -> u32 {
        match self {
            Kernel::Box => 1,
            Kernel::Soft => 2,
        }
    }
}

/// The mask blurred `passes` times, 0 to the kernel's sum to the power of twice the passes.
fn blurred(mask: &[bool], w: usize, h: usize, passes: usize, kernel: Kernel) -> Vec<u32> {
    let mid = kernel.middle();
    let mut field: Vec<u32> = mask.iter().map(|&m| u32::from(m)).collect();
    for _ in 0..passes {
        let mut across = vec![0; w * h];
        for j in 0..h {
            for i in 0..w {
                let k = j * w + i;
                across[k] = mid * field[k]
                    + if i > 0 { field[k - 1] } else { 0 }
                    + if i + 1 < w { field[k + 1] } else { 0 };
            }
        }
        field = (0..w * h)
            .map(|k| {
                mid * across[k]
                    + if k >= w { across[k - w] } else { 0 }
                    + if k + w < w * h { across[k + w] } else { 0 }
            })
            .collect();
    }
    field
}

/// The segments each case of a square's corners makes (bits: 1 nw, 2 ne, 4 se, 8 sw inside), as
/// pairs of its edges: 0 north, 1 east, 2 south, 3 west. The saddles, 5 and 10, are settled by
/// the middle.
const CASES: [&[(u8, u8)]; 16] = [
    &[],
    &[(3, 0)],
    &[(0, 1)],
    &[(3, 1)],
    &[(1, 2)],
    &[],
    &[(0, 2)],
    &[(3, 2)],
    &[(2, 3)],
    &[(2, 0)],
    &[],
    &[(2, 1)],
    &[(1, 3)],
    &[(1, 0)],
    &[(0, 3)],
    &[],
];

/// The outlines of the mask's shapes, smoothed by blurring it `passes` times with `kernel` and
/// tracing where it's `level` of the way up: closed loops of [x, z] in feet. A higher level draws
/// shapes smaller, and keeps narrow gaps between them open.
pub fn outlines(mask: &[bool], g: &Grid, passes: usize, level: f64, kernel: Kernel) -> Vec<Vec<[f64; 2]>> {
    let (w, h) = (g.w, g.h);
    let f = blurred(mask, w, h, passes, kernel);
    let top = f64::from(kernel.middle() + 2).powi(2 * passes as i32) * level;
    let over = |v: u32| f64::from(v) > top;
    // An edge's key: one running east from corner (i, j) is (j*w+i)*2, one running south +1.
    let key = |i: usize, j: usize, side: u8| match side {
        0 => (j * w + i) * 2,
        1 => (j * w + i + 1) * 2 + 1,
        2 => ((j + 1) * w + i) * 2,
        _ => (j * w + i) * 2 + 1,
    };
    let mut ends: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut order = Vec::new();
    let mut link = |a: usize, b: usize| {
        for (from, to) in [(a, b), (b, a)] {
            let list = ends.entry(from).or_insert_with(|| {
                order.push(from);
                Vec::new()
            });
            list.push(to);
        }
    };
    for j in 0..h.saturating_sub(1) {
        for i in 0..w.saturating_sub(1) {
            let k = j * w + i;
            let (a, b, c, d) = (f[k], f[k + 1], f[k + w + 1], f[k + w]);
            let bits = usize::from(over(a))
                | usize::from(over(b)) << 1
                | usize::from(over(c)) << 2
                | usize::from(over(d)) << 3;
            let pairs: &[(u8, u8)] = match bits {
                5 | 10 => {
                    // Joined through the middle where it's inside, cutting off the corners that
                    // aren't.
                    let joined = f64::from(a + b + c + d) / 4.0 > top;
                    if (bits == 5) == joined {
                        &[(0, 1), (2, 3)]
                    } else {
                        &[(3, 0), (1, 2)]
                    }
                }
                n => CASES[n],
            };
            for &(s, t) in pairs {
                link(key(i, j, s), key(i, j, t));
            }
        }
    }
    // Where on its edge the outline crosses, in feet.
    let point = |edge: usize| {
        let p = edge >> 1;
        let (i, j) = ((p % w) as f64, (p / w) as f64);
        let q = if edge & 1 == 1 { p + w } else { p + 1 };
        let t = (top - f64::from(f[p])) / (f64::from(f[q]) - f64::from(f[p]));
        let (x, z) = if edge & 1 == 1 { (i, j + t) } else { (i + t, j) };
        [
            (g.x0 as f64 + x + 0.5) * PART_FT,
            (g.z0 as f64 + z + 0.5) * PART_FT,
        ]
    };
    let mut loops = Vec::new();
    let mut used = std::collections::HashSet::new();
    for &start in &order {
        if used.contains(&start) {
            continue;
        }
        let mut points = Vec::new();
        let (mut prev, mut at) = (usize::MAX, start);
        while used.insert(at) {
            points.push(point(at));
            let next = &ends[&at];
            let Some(&n) = next
                .iter()
                .find(|&&e| e != prev && !used.contains(&e))
                .or_else(|| next.iter().find(|&&e| e != prev))
            else {
                break;
            };
            (prev, at) = (at, n);
        }
        if points.len() >= 3 {
            loops.push(points);
        }
    }
    loops
}

/// Loops filled even-odd, as triangles: their corners, [x, z] in feet, and the corners of each
/// triangle by index.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fill {
    pub corners: Vec<[f32; 2]>,
    pub triangles: Vec<u32>,
}

/// Whether `p` is inside a closed loop.
fn inside(points: &[[f64; 2]], p: [f64; 2]) -> bool {
    let mut within = false;
    let mut m = points.len() - 1;
    for (k, a) in points.iter().enumerate() {
        let b = points[m];
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            within = !within;
        }
        m = k;
    }
    within
}

/// Loops filled even-odd: each loop inside an even number of others is a shape, with those just
/// inside it as its holes.
pub fn fill(loops: &[Vec<[f64; 2]>]) -> Fill {
    let boxes: Vec<([f64; 2], [f64; 2])> = loops
        .iter()
        .map(|l| crate::map::bounds(l).unwrap_or(([0.0; 2], [0.0; 2])))
        .collect();
    let holds = |outer: usize, p: [f64; 2]| {
        let (lo, hi) = boxes[outer];
        p[0] >= lo[0] && p[0] <= hi[0] && p[1] >= lo[1] && p[1] <= hi[1] && inside(&loops[outer], p)
    };
    let within: Vec<Vec<usize>> = (0..loops.len())
        .map(|k| {
            (0..loops.len())
                .filter(|&o| o != k && holds(o, loops[k][0]))
                .collect()
        })
        .collect();
    let depth: Vec<usize> = within.iter().map(Vec::len).collect();
    let area = |k: usize| {
        let (lo, hi) = boxes[k];
        (hi[0] - lo[0]) * (hi[1] - lo[1])
    };
    let mut holes: Vec<Vec<usize>> = vec![Vec::new(); loops.len()];
    for k in (0..loops.len()).filter(|&k| !depth[k].is_multiple_of(2)) {
        if let Some(&parent) = within[k]
            .iter()
            .filter(|&&o| depth[o] + 1 == depth[k])
            .min_by(|&&a, &&b| area(a).total_cmp(&area(b)))
        {
            holes[parent].push(k);
        }
    }
    let mut out = Fill::default();
    for k in (0..loops.len()).filter(|&k| depth[k].is_multiple_of(2)) {
        let mut data: Vec<f64> = loops[k].iter().flatten().copied().collect();
        let mut starts = Vec::new();
        for &hole in &holes[k] {
            starts.push(data.len() / 2);
            data.extend(loops[hole].iter().flatten());
        }
        let base = out.corners.len() as u32;
        let Ok(triangles) = earcutr::earcut(&data, &starts, 2) else {
            continue;
        };
        out.corners
            .extend(data.as_chunks::<2>().0.iter().map(|p| [p[0] as f32, p[1] as f32]));
        out.triangles
            .extend(triangles.into_iter().map(|t| base + t as u32));
    }
    out
}

/// Everything the map draws of the ground: the land, what's solid smoothed, its thin parts
/// smoothed less so a cliff a cell or two across shows, and the land's outlines for its shore.
#[derive(Debug, Clone, Default)]
pub struct Shapes {
    pub land: Fill,
    pub shore: Vec<Vec<[f64; 2]>>,
    pub solid: Fill,
    pub thin: Fill,
}

/// The shapes of a continent's platters, reaching the ground from the sea and from `seeds`, [x,
/// z] in feet.
pub fn shapes(platters: &[((i64, i64), &Platter)], seeds: &[[f64; 2]]) -> Shapes {
    let Some(g) = grid(platters) else {
        return Shapes::default();
    };
    let solid = solid_mask(&g, seeds);
    let land = outlines(&land_mask(&g), &g, 1, 0.7, Kernel::Box);
    Shapes {
        land: fill(&land),
        shore: land,
        solid: fill(&outlines(&solid, &g, 2, 0.5, Kernel::Box)),
        thin: fill(&outlines(&thin_mask(&solid, &g), &g, 1, 0.28, Kernel::Soft)),
    }
}

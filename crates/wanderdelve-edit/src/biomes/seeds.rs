//! Which biome each 8 ft cell is, from the biomes painted on a Land's 64 ft squares, its seeds,
//! as the old browser editor's `v2/seedMap.js` works them out. The same seeds always give the same
//! cells, so painting again never compounds:
//!
//! 1. Wobble: a place is looked up moved by noise, a few hundred feet in broad swings and a little
//!    more finely, so painted squares and long straight edges lose their shape.
//! 2. Smooth and share: round the moved place, each biome's share is how much of the squares
//!    within the border's half width are it, the nearer counting more. Corners round off, and
//!    across a border the share runs from all of one to all of the other over its width. The
//!    width is the pair's, varied slowly along the border.
//! 3. Mix: the cell's biome is picked by its shares against patchy noise, in a fixed order, so
//!    near a border the two interleave in fingers, islands and speckles, not along a line.
//!
//! A tile keeps at most 4 biomes.

use std::collections::HashMap;

use wanderdelve_ground::{CELL_FT, TILE_CELLS, TILE_FT};

use crate::noise::fbm;

/// A seed square's side, feet.
pub const SQUARE_FT: f64 = 64.0;
/// The most biomes a tile keeps.
pub const TILE_BIOMES: usize = 4;
/// A border's width where neither biome sets its own, feet.
pub const DEFAULT_BORDER_FT: f64 = 400.0;

/// How a seed map shapes its borders.
#[derive(Debug, Clone, Copy)]
pub struct Style {
    /// The wobble's layers: wavelength and how far, feet, and octaves.
    pub wobble: &'static [(f64, f64, u32)],
    /// A border's width where neither biome sets its own, feet.
    pub border: f64,
}

/// Biomes painted by hand: broad swings hide the squares, and borders are wide.
pub const PAINTED: Style = Style {
    wobble: &[(1600.0, 520.0, 3), (240.0, 60.0, 1)],
    border: DEFAULT_BORDER_FT,
};

/// Biomes by the kind of ground: they stay on the ground they suit, moved only finely, and their
/// borders are narrow.
pub const BY_GROUND: Style = Style {
    wobble: &[(240.0, 60.0, 1)],
    border: 96.0,
};
/// The border's width varies by this much either way, over about this many feet.
const NATURAL: (f64, f64) = (1500.0, 0.5);
/// The mix noise's layers: wavelength and weight.
const MIX: [(f64, f64); 3] = [(90.0, 0.55), (35.0, 0.3), (12.0, 0.15)];
/// The mix noise is looked up moved, so its blobs draw out into fingers: wavelength and feet.
const MIX_STRETCH: (f64, f64) = (260.0, 90.0);
/// Stretches the mix noise toward even odds from 0 to 1.
const MIX_CONTRAST: f64 = 1.9;
const SEED: i32 = 0x5eed;
/// A border's half width at least, which rounds the squares' corners.
const LEAST_HALF_FT: f64 = 40.0;
/// A tile's shares are worked out every this many cells, 16 ft, and blended between.
const SHARE_STEP: usize = 2;

/// Each biome's share somewhere, in the order they were met, summing to 1.
type Shares = Vec<(u16, f64)>;

/// Works cells out from seeds.
pub struct SeedMap<F> {
    /// Square (sx, sz)'s seed, a terrain code: biome id times 16 plus sub-biome.
    seed: F,
    /// Biomes' own border widths, feet, by their own ground's code.
    widths: HashMap<u16, f64>,
    style: Style,
    /// Half the widest border, at its widest.
    most_half: f64,
}

impl<F: Fn(i64, i64) -> u16> SeedMap<F> {
    /// Cells from `seed`, square (sx, sz)'s code, in `style`, with `widths`, the biomes' border
    /// widths in feet by their own ground's code, the style's for those not in it.
    pub fn new(seed: F, style: Style, widths: HashMap<u16, f64>) -> Self {
        let widest = widths.values().copied().fold(style.border, f64::max);
        let most_half = widest / 2.0 * (1.0 + NATURAL.1);
        SeedMap {
            seed,
            widths,
            style,
            most_half,
        }
    }

    /// How far a seed reaches the cells, feet.
    pub fn reach(&self) -> f64 {
        self.style.wobble.iter().map(|w| w.1).sum::<f64>() + self.most_half
    }

    /// The border's width between two biomes: the mean of their own.
    fn border(&self, a: u16, b: u16) -> f64 {
        let own = |c: u16| {
            let c = c - c % 16;
            self.widths.get(&c).copied().unwrap_or(self.style.border)
        };
        (own(a) + own(b)) / 2.0
    }

    fn square(&self, i: i64, j: i64) -> u16 {
        (self.seed)(i, j)
    }

    /// The terrain at (x, z), feet from the Land's origin.
    pub fn at(&self, x: f64, z: f64) -> u16 {
        pick(&self.shares_at(x, z), x, z)
    }

    /// Each biome's share at (x, z), wobbled, over the border's width there.
    fn shares_at(&self, x: f64, z: f64) -> Shares {
        let (qx, qz) = wobbled(self.style.wobble, x, z);
        let near = self.shares(qx, qz, self.most_half, 2);
        if near.len() == 1 {
            return near;
        }
        let mut sorted = near.clone();
        sorted.sort_by(|p, q| q.1.total_cmp(&p.1));
        let half = (self.border(sorted[0].0, sorted[1].0) / 2.0 * natural(x, z)).max(LEAST_HALF_FT);
        self.shares(qx, qz, half, 1)
    }

    /// Each biome's share of the squares within `half` ft of (x, z), weighed by a smooth kernel,
    /// looking at every `step`th square each way.
    fn shares(&self, x: f64, z: f64, half: f64, step: usize) -> Shares {
        let r2 = half * half;
        let (i0, i1) = (
            ((x - half) / SQUARE_FT).floor() as i64,
            ((x + half) / SQUARE_FT).floor() as i64,
        );
        let (j0, j1) = (
            ((z - half) / SQUARE_FT).floor() as i64,
            ((z + half) / SQUARE_FT).floor() as i64,
        );
        let mut out: Shares = Vec::new();
        let mut total = 0.0;
        for cj in (j0..=j1).step_by(step) {
            let dz = (cj as f64 + 0.5) * SQUARE_FT - z;
            for ci in (i0..=i1).step_by(step) {
                let dx = (ci as f64 + 0.5) * SQUARE_FT - x;
                let d2 = dx * dx + dz * dz;
                if d2 >= r2 {
                    continue;
                }
                let w = 1.0 - d2 / r2;
                if w == 0.0 {
                    continue;
                }
                add(&mut out, self.square(ci, cj), w);
                total += w;
            }
        }
        if total == 0.0 {
            let s = self.square((x / SQUARE_FT).floor() as i64, (z / SQUARE_FT).floor() as i64);
            return vec![(s, 1.0)];
        }
        for (_, w) in &mut out {
            *w /= total;
        }
        out
    }

    /// Tile (tx, tz)'s cells, row by row, kept to TILE_BIOMES biomes. A tile with one seed all
    /// round it, as far as anything reaches, is all that.
    pub fn tile(&self, tx: i64, tz: i64) -> Vec<u16> {
        let mut cells = self.tile_unkept(tx, tz);
        limit_biomes(&mut cells, TILE_CELLS);
        cells
    }

    /// Tile (tx, tz)'s cells, row by row, as many biomes as come.
    pub fn tile_unkept(&self, tx: i64, tz: i64) -> Vec<u16> {
        let reach = self.reach();
        let (x0, z0) = (tx as f64 * TILE_FT, tz as f64 * TILE_FT);
        let (i0, i1) = (
            ((x0 - reach) / SQUARE_FT).floor() as i64,
            ((x0 + TILE_FT + reach) / SQUARE_FT).floor() as i64,
        );
        let (j0, j1) = (
            ((z0 - reach) / SQUARE_FT).floor() as i64,
            ((z0 + TILE_FT + reach) / SQUARE_FT).floor() as i64,
        );
        let first = self.square(i0, j0);
        let one = (j0..=j1).all(|cj| (i0..=i1).all(|ci| self.square(ci, cj) == first));
        if one {
            return vec![first; TILE_CELLS * TILE_CELLS];
        }
        // The shares change slowly, so they're worked out every SHARE_STEP cells and blended.
        let nodes = TILE_CELLS / SHARE_STEP + 1;
        let at = |n: usize| (n as f64 * SHARE_STEP as f64 + 0.5) * CELL_FT;
        let mut grid = Vec::with_capacity(nodes * nodes);
        for b in 0..nodes {
            for a in 0..nodes {
                grid.push(self.shares_at(x0 + at(a), z0 + at(b)));
            }
        }
        let mut cells = vec![0u16; TILE_CELLS * TILE_CELLS];
        let step = SHARE_STEP as f64;
        for j in 0..TILE_CELLS {
            let b = (nodes - 2).min(j / SHARE_STEP);
            let v = j as f64 / step - b as f64;
            for i in 0..TILE_CELLS {
                let a = (nodes - 2).min(i / SHARE_STEP);
                let u = i as f64 / step - a as f64;
                let corners = [
                    (&grid[b * nodes + a], (1.0 - u) * (1.0 - v)),
                    (&grid[b * nodes + a + 1], u * (1.0 - v)),
                    (&grid[(b + 1) * nodes + a], (1.0 - u) * v),
                    (&grid[(b + 1) * nodes + a + 1], u * v),
                ];
                let mut shares: Shares = Vec::new();
                for (map, w) in corners {
                    if w == 0.0 {
                        continue;
                    }
                    for &(s, share) in map {
                        add(&mut shares, s, share * w);
                    }
                }
                let (x, z) = (x0 + (i as f64 + 0.5) * CELL_FT, z0 + (j as f64 + 0.5) * CELL_FT);
                cells[j * TILE_CELLS + i] = pick(&shares, x, z);
            }
        }
        cells
    }
}

fn add(shares: &mut Shares, s: u16, w: f64) {
    match shares.iter_mut().find(|(t, _)| *t == s) {
        Some((_, sum)) => *sum += w,
        None => shares.push((s, w)),
    }
}

/// The terrain `shares` give at (x, z), by the mix noise there, in order of code, so where the
/// noise is low the same biome comes through all along a border.
fn pick(shares: &Shares, x: f64, z: f64) -> u16 {
    if shares.len() == 1 {
        return shares[0].0;
    }
    let n = mix_at(x, z);
    let mut order = shares.clone();
    order.sort_by_key(|&(s, _)| s);
    let mut sum = 0.0;
    for &(s, share) in &order {
        sum += share;
        if n < sum {
            return s;
        }
    }
    order[order.len() - 1].0
}

/// Where (x, z) is looked up, moved by `wobble`.
pub fn wobbled(wobble: &[(f64, f64, u32)], x: f64, z: f64) -> (f64, f64) {
    let (mut dx, mut dz) = (0.0, 0.0);
    for (k, &(wavelength, ft, octaves)) in wobble.iter().enumerate() {
        let k = k as i32;
        dx += ft * fbm(x, z, SEED + 2 * k, wavelength, octaves);
        dz += ft * fbm(x, z, SEED + 2 * k + 1, wavelength, octaves);
    }
    (x + dx, z + dz)
}

/// How much wider or narrower than its own the border near (x, z) is.
fn natural(x: f64, z: f64) -> f64 {
    1.0 + NATURAL.1 * fbm(x, z, SEED + 10, NATURAL.0, 2)
}

/// The mix noise at (x, z), patchy, from 0 to 1, about even odds.
fn mix_at(x: f64, z: f64) -> f64 {
    let (wavelength, ft) = MIX_STRETCH;
    let sx = x + ft * fbm(x, z, SEED + 30, wavelength, 2);
    let sz = z + ft * fbm(x, z, SEED + 31, wavelength, 2);
    let mut n = 0.0;
    for (k, &(wavelength, weight)) in MIX.iter().enumerate() {
        n += weight * fbm(sx, sz, SEED + 20 + k as i32, wavelength, 2);
    }
    (0.5 + 0.5 * MIX_CONTRAST * n).clamp(0.0, 0.999)
}

/// Keeps `cells`, a square `side` wide, to TILE_BIOMES biomes: those with the most cells, the
/// lower id first between equals, spread a step at a time over the rest.
pub fn limit_biomes(cells: &mut [u16], side: usize) {
    let biome = |c: u16| c / 16;
    let mut counts: Vec<(u16, usize)> = Vec::new();
    for &c in cells.iter() {
        match counts.iter_mut().find(|(b, _)| *b == biome(c)) {
            Some((_, n)) => *n += 1,
            None => counts.push((biome(c), 1)),
        }
    }
    if counts.len() <= TILE_BIOMES {
        return;
    }
    counts.sort_by(|p, q| q.1.cmp(&p.1).then(p.0.cmp(&q.0)));
    let kept: Vec<u16> = counts.iter().take(TILE_BIOMES).map(|&(b, _)| b).collect();
    let mut done = vec![false; cells.len()];
    let mut front = Vec::new();
    for (k, &c) in cells.iter().enumerate() {
        if kept.contains(&biome(c)) {
            done[k] = true;
            front.push(k);
        }
    }
    while !front.is_empty() {
        let mut next = Vec::new();
        for &k in &front {
            let (i, j) = ((k % side) as i64, (k / side) as i64);
            for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (a, b) = (i + di, j + dj);
                if a < 0 || b < 0 || a >= side as i64 || b >= side as i64 {
                    continue;
                }
                let n = b as usize * side + a as usize;
                if done[n] {
                    continue;
                }
                done[n] = true;
                cells[n] = cells[k];
                next.push(n);
            }
        }
        front = next;
    }
}

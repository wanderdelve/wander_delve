//! What kind of ground each 64 ft square is, for the biome a Land's climate gives it where none is
//! painted: steep, a shore by the sea, wet, high, or flat, the rest.
//!
//! Steep and wet ground are sorted as the old browser editor's lay-out (`model/biomeFill.js`)
//! sorted them. A wet hollow is where water would pool, flat ground a lot of land drains into, or
//! ground by still water. Both come from the squares' middles' heights over the box and
//! DRAIN_MARGIN squares round it: the hollows are filled lowest first from the edges, the sea and
//! still water (priority flood), and what pools is how deep that fills a square; then each
//! square's own rain and what drains into it flows on to the squares lower than it, shared by how
//! steeply each lies, so flow spreads over slopes and gathers in valleys.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use wanderdelve_source::land::Ground;

use super::seeds::SQUARE_FT;

/// A kind of ground.
#[derive(clap::ValueEnum, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Flat,
    Steep,
    Wet,
    Shore,
    High,
}

impl Kind {
    pub const ALL: [Kind; 5] = [Kind::Flat, Kind::Steep, Kind::Wet, Kind::Shore, Kind::High];

    /// Its name, as biomes' tags have it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Flat => "flat",
            Kind::Steep => "steep",
            Kind::Wet => "wet",
            Kind::Shore => "shore",
            Kind::High => "high",
        }
    }
}

/// A square's side, cells.
const SQUARE_CELLS: i64 = 8;
/// Ground steeper than this is steep.
pub const STEEP_DEG: f64 = 35.0;
/// Ground flatter than this is wet where enough drains into it.
pub const FLAT_DEG: f64 = 8.0;
/// Ground this near still water is wet.
pub const STILL_SHORE_FT: f64 = 40.0;
/// How many squares' rain has to drain into a flat one for it to be wet.
pub const DRAIN_SQUARES: f64 = 600.0;
/// How deep water would stand in a hollow for it to be wet.
pub const POOL_FT: f64 = 6.0;
/// Ground within this of the sea, and no more than SHORE_RISE_FT over it, is a shore.
pub const SEA_SHORE_FT: f64 = 128.0;
pub const SHORE_RISE_FT: f64 = 10.0;
/// Ground this far over the lowest within FLOOR_FT is high.
pub const HIGH_FT: f64 = 800.0;
pub const FLOOR_FT: f64 = 3000.0;
/// Squares round the box that drain into it.
const DRAIN_MARGIN: i64 = 16;
/// How much higher in ft each square filled over a flat is than the one before.
const RISE: f64 = 1e-3;
/// How much more of the flow goes the steeper way down.
const SPREAD: f64 = 1.1;

const NEIGHBOURS: [(i64, i64); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

/// The kinds of the squares from (sx0, sz0) to before (sx1, sz1), row by row.
pub fn sort(ground: &Ground, (sx0, sz0): (i64, i64), (sx1, sz1): (i64, i64)) -> Vec<Kind> {
    let floor_squares = (FLOOR_FT / SQUARE_FT).ceil() as i64;
    let margin = DRAIN_MARGIN.max(floor_squares);
    let (gx0, gz0) = (sx0 - margin, sz0 - margin);
    let (nw, nh) = (
        (sx1 - sx0 + 2 * margin) as usize,
        (sz1 - sz0 + 2 * margin) as usize,
    );
    let n = nw * nh;
    let at = |k: usize| (gx0 + (k % nw) as i64, gz0 + (k / nw) as i64);
    let mut height = vec![f64::NEG_INFINITY; n];
    let mut water = vec![false; n];
    let mut still = vec![false; n];
    let mut sea = vec![None; n];
    for k in 0..n {
        let (sx, sz) = at(k);
        let h = ground.height(sx * SQUARE_CELLS + 4, sz * SQUARE_CELLS + 4);
        let w = ground.water(sx, sz).filter(|w| w.wet != 0);
        if let Some(h) = h {
            height[k] = f64::from(h) / 4.0;
        }
        still[k] = w.is_some_and(|w| (2..=4).contains(&w.kind));
        sea[k] = w.filter(|w| w.kind == 1).map(|w| f64::from(w.level) / 4.0);
        water[k] = h.is_none() || still[k] || sea[k].is_some();
    }
    let (filled, order) = fill_hollows(&height, &water, nw, nh);
    let drained = drain(&filled, &order, nw, nh);
    let floor = lowest_round(&height, nw, nh, floor_squares as usize);
    let shore_squares = (SEA_SHORE_FT / SQUARE_FT).ceil() as i64;
    let mut out = Vec::with_capacity(((sx1 - sx0) * (sz1 - sz0)) as usize);
    for j in margin..margin + (sz1 - sz0) {
        for i in margin..margin + (sx1 - sx0) {
            let k = j as usize * nw + i as usize;
            let (sx, sz) = at(k);
            let slope = slope_deg(ground, sx, sz);
            let near = |reach: i64, ft: f64, f: &dyn Fn(usize) -> bool| {
                (-reach..=reach).any(|b| {
                    (-reach..=reach).any(|a| {
                        let (ni, nj) = (i + a, j + b);
                        let inside = ni >= 0 && nj >= 0 && (ni as usize) < nw && (nj as usize) < nh;
                        let close = (a as f64).hypot(b as f64) * SQUARE_FT <= ft + SQUARE_FT / 2.0;
                        inside && close && f(nj as usize * nw + ni as usize)
                    })
                })
            };
            let by_still = near(1, STILL_SHORE_FT, &|m| still[m]);
            let by_sea = near(shore_squares, SEA_SHORE_FT, &|m| {
                sea[m].is_some_and(|level| height[k] <= level + SHORE_RISE_FT)
            });
            let wet = by_still
                || filled[k] - height[k] >= POOL_FT
                || (slope < FLAT_DEG && drained[k] >= DRAIN_SQUARES);
            out.push(if slope > STEEP_DEG {
                Kind::Steep
            } else if by_sea {
                Kind::Shore
            } else if wet {
                Kind::Wet
            } else if height[k] - floor[k] >= HIGH_FT {
                Kind::High
            } else {
                Kind::Flat
            });
        }
    }
    out
}

/// A square's slope, degrees: the mean of four cells' round its middle, so one edge doesn't
/// decide it.
pub(crate) fn slope_deg(ground: &Ground, sx: i64, sz: i64) -> f64 {
    let mut sum = 0.0;
    for (di, dj) in [(2, 2), (5, 2), (2, 5), (5, 5)] {
        let (gx, gz) = (sx * SQUARE_CELLS + di, sz * SQUARE_CELLS + dj);
        let h = |a: i64, b: i64| ground.height(gx + a, gz + b).map(|h| f64::from(h) / 4.0);
        let (Some(nw), Some(ne), Some(sw), Some(se)) = (h(0, 0), h(1, 0), h(0, 1), h(1, 1)) else {
            continue;
        };
        let cell = SQUARE_FT / SQUARE_CELLS as f64;
        let dx = (ne + se - nw - sw) / 2.0 / cell;
        let dz = (sw + se - nw - ne) / 2.0 / cell;
        sum += dx.hypot(dz);
    }
    (sum / 4.0).atan().to_degrees()
}

/// The lowest ground within `r` squares each way of each square, off the ground not counting.
fn lowest_round(height: &[f64], nw: usize, nh: usize, r: usize) -> Vec<f64> {
    let low = |h: f64| if h.is_finite() { h } else { f64::INFINITY };
    let mut rows = vec![f64::INFINITY; height.len()];
    for j in 0..nh {
        for i in 0..nw {
            let (a, b) = (i.saturating_sub(r), (i + r).min(nw - 1));
            rows[j * nw + i] = (a..=b)
                .map(|x| low(height[j * nw + x]))
                .fold(f64::INFINITY, f64::min);
        }
    }
    let mut out = vec![f64::INFINITY; height.len()];
    for j in 0..nh {
        for i in 0..nw {
            let (a, b) = (j.saturating_sub(r), (j + r).min(nh - 1));
            out[j * nw + i] = (a..=b).map(|y| rows[y * nw + i]).fold(f64::INFINITY, f64::min);
        }
    }
    out
}

/// The heights with every hollow filled to its lip, each square a little over the one it's filled
/// from so water always has a way down, and the squares in the order they were filled, lowest
/// first. The grid's edges and its water are where water leaves.
fn fill_hollows(height: &[f64], water: &[bool], nw: usize, nh: usize) -> (Vec<f64>, Vec<usize>) {
    let key = |h: f64| Reverse(OrderedF64(h));
    let mut filled = vec![0.0; height.len()];
    let mut seen = vec![false; height.len()];
    let mut heap = BinaryHeap::new();
    let mut order = Vec::with_capacity(height.len());
    let mut pushed = 0usize;
    for k in 0..height.len() {
        let (i, j) = (k % nw, k / nw);
        if !water[k] && i > 0 && j > 0 && i < nw - 1 && j < nh - 1 {
            continue;
        }
        filled[k] = height[k];
        seen[k] = true;
        heap.push((key(height[k]), Reverse(pushed), k));
        pushed += 1;
    }
    while let Some((_, _, k)) = heap.pop() {
        order.push(k);
        let (i, j) = ((k % nw) as i64, (k / nw) as i64);
        for (a, b) in NEIGHBOURS {
            let (ni, nj) = (i + a, j + b);
            if ni < 0 || nj < 0 || ni >= nw as i64 || nj >= nh as i64 {
                continue;
            }
            let m = nj as usize * nw + ni as usize;
            if seen[m] {
                continue;
            }
            seen[m] = true;
            filled[m] = height[m].max(filled[k] + RISE);
            heap.push((key(filled[m]), Reverse(pushed), m));
            pushed += 1;
        }
    }
    (filled, order)
}

/// How many squares' rain reaches each, its own counted: highest first, each passes what it has on
/// to the squares lower than it, shared by (drop / distance) ^ SPREAD.
fn drain(filled: &[f64], order: &[usize], nw: usize, nh: usize) -> Vec<f64> {
    let mut drained = vec![1.0; filled.len()];
    let mut share = [0.0; 8];
    for &k in order.iter().rev() {
        if filled[k] == f64::NEG_INFINITY {
            continue;
        }
        let (i, j) = ((k % nw) as i64, (k / nw) as i64);
        let mut sum = 0.0;
        for (d, &(a, b)) in NEIGHBOURS.iter().enumerate() {
            let (ni, nj) = (i + a, j + b);
            let inside = ni >= 0 && nj >= 0 && ni < nw as i64 && nj < nh as i64;
            let drop = if inside {
                filled[k] - filled[nj as usize * nw + ni as usize]
            } else {
                0.0
            };
            share[d] = if drop > 0.0 && drop.is_finite() {
                (drop / (a as f64).hypot(b as f64)).powf(SPREAD)
            } else {
                0.0
            };
            sum += share[d];
        }
        if sum == 0.0 {
            continue;
        }
        for (d, &(a, b)) in NEIGHBOURS.iter().enumerate() {
            if share[d] > 0.0 {
                let m = (j + b) as usize * nw + (i + a) as usize;
                drained[m] += drained[k] * share[d] / sum;
            }
        }
    }
    drained
}

/// A float ordered as `total_cmp` has it, for the heap.
#[derive(PartialEq)]
struct OrderedF64(f64);

impl Eq for OrderedF64 {}

impl PartialOrd for OrderedF64 {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for OrderedF64 {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

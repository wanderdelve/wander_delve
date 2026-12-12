//! Where water runs and pools on a grid of ground heights: each pit filled to where it spills, the
//! cell each cell drains to, and how much ground drains through each (the old editor's
//! `v2/hydrology.js`).
//!
//! A grid's heights run row by row, `nx` cells across (x) by `nz` down (z), each `cell` ft square.
//! Water leaves at its outlets: the sea, the grid's edge, or ground past the part looked at.
//!
//! Pits are filled by Priority-Flood with epsilon (Barnes, Lehman and Mulla 2014): from the
//! outlets in, lowest first, each cell reached stands at least `EPS` over the one it was reached
//! from, so the filled surface falls all the way to an outlet, through pits and across flats.

use crate::noise::{Mulberry, hash2};

/// How much higher each filled cell stands than the one it was reached from, feet.
/// Seeds the draws of where water wanders.
const WANDER_SEED: i32 = 0x5bd1;

pub const EPS: f64 = 1e-8;
/// Ground filled deeper than this, feet, is under a pit's water.
pub const POOL_FT: f64 = 0.01;

const DI: [i64; 8] = [1, -1, 0, 0, 1, 1, -1, -1];
const DJ: [i64; 8] = [0, 0, 1, -1, 1, -1, 1, -1];

/// The grid's edge cells, as outlets.
pub fn edges(nx: usize, nz: usize) -> Vec<u8> {
    let mut out = vec![0; nx * nz];
    for i in 0..nx {
        out[i] = 1;
        out[(nz - 1) * nx + i] = 1;
    }
    for j in 0..nz {
        out[j * nx] = 1;
        out[j * nx + nx - 1] = 1;
    }
    out
}

/// A grid drained.
pub struct Drained {
    /// Each cell's height with its pit filled.
    pub filled: Vec<f64>,
    /// The cells, outlets first, each after the cell it drains to.
    pub order: Vec<u32>,
    /// The cell each was reached from in filling, or `NONE` for an outlet.
    pub from: Vec<u32>,
    /// The neighbour of eight each drains to, the steepest fall on the filled surface; `NONE` for
    /// an outlet.
    pub receiver: Vec<u32>,
    /// The ground draining through each, its own cell's included, square feet.
    pub area: Vec<f64>,
}

/// Drains the grid `heights`, `nx` by `nz` cells `cell` ft across, to `outlets`. Given a `rho8`
/// seed, a diagonal's fall is over a run drawn at random from 1 to 2 for each cell rather than the
/// square root of 2 (Rho8, Fairfield and Leymarie 1991), so over many seeds water takes the way
/// between the grid's eight directions that the ground falls.
pub fn drain(heights: &[f64], nx: usize, nz: usize, cell: f64, outlets: &[u8], rho8: Option<u32>) -> Drained {
    let n = nx * nz;
    let mut filled = vec![0.0; n];
    let mut order = Vec::with_capacity(n);
    let mut from = vec![NONE; n];
    let mut seen = vec![false; n];
    let mut heap = Heap::with_capacity(n);
    // Outlets with no other cell beside them, such as open sea, pass no water on, so they go
    // first and only the rest are filled from.
    let beside_land = |k: usize| {
        let (i, j) = ((k % nx) as i64, (k / nx) as i64);
        (0..8).any(|d| {
            let (a, b) = (i + DI[d], j + DJ[d]);
            a >= 0 && b >= 0 && a < nx as i64 && b < nz as i64 && outlets[b as usize * nx + a as usize] == 0
        })
    };
    for k in 0..n {
        if outlets[k] != 0 {
            seen[k] = true;
            filled[k] = heights[k];
            if beside_land(k) {
                heap.push(k, filled[k]);
            } else {
                order.push(k as u32);
            }
        }
    }
    while let Some(k) = heap.pop() {
        order.push(k as u32);
        let (i, j) = ((k % nx) as i64, (k / nx) as i64);
        for d in 0..8 {
            let (a, b) = (i + DI[d], j + DJ[d]);
            if a < 0 || b < 0 || a >= nx as i64 || b >= nz as i64 {
                continue;
            }
            let m = b as usize * nx + a as usize;
            if seen[m] {
                continue;
            }
            seen[m] = true;
            from[m] = k as u32;
            filled[m] = heights[m].max(filled[k] + EPS);
            heap.push(m, filled[m]);
        }
    }
    let receiver = receivers(&filled, nx, nz, outlets, rho8);
    let mut area = vec![cell * cell; n];
    for &k in order.iter().rev() {
        let r = receiver[k as usize];
        if r != NONE {
            area[r as usize] += area[k as usize];
        }
    }
    Drained {
        filled,
        order,
        from,
        receiver,
        area,
    }
}

fn receivers(filled: &[f64], nx: usize, nz: usize, outlets: &[u8], rho8: Option<u32>) -> Vec<u32> {
    let mut receiver = vec![NONE; nx * nz];
    let mut random =
        rho8.map(|s| Mulberry::new(0x9e37_79b9 ^ (s as i32).wrapping_mul(0x85eb_ca6b_u32 as i32) as u32));
    let mut run = [
        1.0,
        1.0,
        1.0,
        1.0,
        std::f64::consts::SQRT_2,
        std::f64::consts::SQRT_2,
        std::f64::consts::SQRT_2,
        std::f64::consts::SQRT_2,
    ];
    for k in 0..nx * nz {
        if outlets[k] != 0 {
            continue;
        }
        let (i, j) = ((k % nx) as i64, (k / nx) as i64);
        if let Some(random) = &mut random {
            let r = 2.0 - random.draw();
            run[4..].fill(r);
        }
        let (mut best, mut steepest) = (NONE, 0.0);
        for d in 0..8 {
            let (a, b) = (i + DI[d], j + DJ[d]);
            if a < 0 || b < 0 || a >= nx as i64 || b >= nz as i64 {
                continue;
            }
            let m = b as usize * nx + a as usize;
            let fall = (filled[k] - filled[m]) / run[d];
            if fall > steepest {
                best = m as u32;
                steepest = fall;
            }
        }
        receiver[k] = best;
    }
    receiver
}

/// No basin: an outlet nothing drains to.
pub const NONE: u32 = u32::MAX;

/// The grid parted by where its water leaves: each basin is the cells filling reached from one
/// outlet, so no water crosses from one to another, and each can be drained on its own.
pub struct Basins {
    /// Each cell's basin, or `NONE`.
    pub label: Vec<u32>,
    /// Where each cell is in its basin's cells.
    pub slot: Vec<u32>,
    /// Each basin's cells in the order filling reached them, its outlet first.
    pub cells: Vec<Vec<usize>>,
}

/// The basins of the grid `drained`, numbered in the order filling reached their outlets.
pub fn basins(drained: &Drained) -> Basins {
    let n = drained.filled.len();
    let mut root = vec![0usize; n];
    let mut size = vec![0u32; n];
    for &k in &drained.order {
        let k = k as usize;
        let f = drained.from[k];
        root[k] = if f == NONE { k } else { root[f as usize] };
        size[root[k]] += 1;
    }
    let mut label = vec![NONE; n];
    let mut slot = vec![0u32; n];
    let mut cells: Vec<Vec<usize>> = Vec::new();
    for &k in &drained.order {
        let k = k as usize;
        let r = root[k];
        if size[r] < 2 {
            continue;
        }
        if r == k {
            label[k] = cells.len() as u32;
            cells.push(Vec::with_capacity(size[r] as usize));
        } else {
            label[k] = label[r];
        }
        let basin = &mut cells[label[k] as usize];
        slot[k] = basin.len() as u32;
        basin.push(k);
    }
    Basins { label, slot, cells }
}

/// One basin drained, by where its cells are in its list.
pub struct BasinDrained {
    /// Its cells, its outlet first, each after the cell it drains to.
    pub order: Vec<u32>,
    /// The cell each drains to, or `NONE` for the outlet.
    pub receiver: Vec<u32>,
    /// The ground draining through each, its own cell's included, square feet.
    pub area: Vec<f64>,
}

/// Drains basin `id` of `basins` alone, as `drain` does the whole grid, `heights` its cells'
/// heights in its order, `cell` ft across. A diagonal's run is drawn for each cell and `step`
/// (Rho8), by its place rather than in turn, so the basins can drain in any order. With `wander`,
/// each cell drains instead to one of the neighbours lower than it, drawn for it and `step`, the
/// likelier the steeper the fall to it (by its square), so water's way follows the slope's true
/// direction on average, rather than running straight along the grid's eight.
#[allow(clippy::too_many_arguments)]
pub fn drain_basin(
    heights: &[f64],
    basins: &Basins,
    id: u32,
    nx: usize,
    nz: usize,
    cell: f64,
    step: u32,
    wander: bool,
) -> BasinDrained {
    let cells = &basins.cells[id as usize];
    let n = cells.len();
    let mut filled = vec![0.0; n];
    let mut seen = vec![false; n];
    let mut order = Vec::with_capacity(n);
    let mut heap = Heap::with_capacity(n);
    let beside = |c: usize, d: usize| {
        let (a, b) = ((c % nx) as i64 + DI[d], (c / nx) as i64 + DJ[d]);
        if a < 0 || b < 0 || a >= nx as i64 || b >= nz as i64 {
            return None;
        }
        let m = b as usize * nx + a as usize;
        (basins.label[m] == id).then(|| basins.slot[m] as usize)
    };
    seen[0] = true;
    filled[0] = heights[0];
    heap.push(0, filled[0]);
    while let Some(k) = heap.pop() {
        order.push(k as u32);
        for d in 0..8 {
            let Some(m) = beside(cells[k], d) else { continue };
            if seen[m] {
                continue;
            }
            seen[m] = true;
            filled[m] = heights[m].max(filled[k] + EPS);
            heap.push(m, filled[m]);
        }
    }
    let mut receiver = vec![NONE; n];
    for k in 1..n {
        let c = cells[k];
        let diagonal = 1.0 + hash2((c % nx) as i32, (c / nx) as i32, step as i32);
        let (mut best, mut steepest) = (NONE, 0.0);
        for d in 0..8 {
            let Some(m) = beside(c, d) else { continue };
            let run = if d < 4 { 1.0 } else { diagonal };
            let fall = (filled[k] - filled[m]) / run;
            if fall > steepest {
                best = m as u32;
                steepest = fall;
            }
        }
        receiver[k] = best;
        if wander {
            let mut lower = [(NONE, 0.0f64); 8];
            let mut total = 0.0;
            for (d, slot) in lower.iter_mut().enumerate() {
                let Some(m) = beside(c, d) else { continue };
                let run = if d < 4 { 1.0 } else { std::f64::consts::SQRT_2 };
                let fall = (filled[k] - filled[m]) / run;
                if fall > 0.0 {
                    *slot = (m as u32, fall * fall);
                    total += fall * fall;
                }
            }
            let mut pick = hash2((c % nx) as i32, (c / nx) as i32, step as i32 ^ WANDER_SEED) * total;
            for &(m, w) in lower.iter().filter(|(_, w)| *w > 0.0) {
                receiver[k] = m;
                pick -= w;
                if pick <= 0.0 {
                    break;
                }
            }
        }
    }
    let mut area = vec![cell * cell; n];
    for &k in order.iter().rev() {
        let r = receiver[k as usize];
        if r != NONE {
            area[r as usize] += area[k as usize];
        }
    }
    BasinDrained {
        order,
        receiver,
        area,
    }
}

/// A pit, filled deeper than `POOL_FT` somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pit {
    /// The height it fills to.
    pub level: f64,
    /// Its deepest.
    pub depth: f64,
    pub cells: usize,
    /// Its deepest cell.
    pub lowest: usize,
}

/// The grid's pits.
pub fn pits(heights: &[f64], nx: usize, nz: usize, drained: &Drained) -> Vec<Pit> {
    let n = nx * nz;
    let mut label = vec![usize::MAX; n];
    let mut found: Vec<Pit> = Vec::new();
    let under = |k: usize| drained.filled[k] - heights[k] > POOL_FT;
    let mut stack = Vec::new();
    for &k in &drained.order {
        let k = k as usize;
        if label[k] != usize::MAX || !under(k) {
            continue;
        }
        let mut pit = Pit {
            level: 0.0,
            depth: 0.0,
            cells: 0,
            lowest: k,
        };
        label[k] = found.len();
        stack.push(k);
        while let Some(c) = stack.pop() {
            pit.cells += 1;
            pit.level = pit.level.max(drained.filled[c]);
            if drained.filled[c] - heights[c] > pit.depth {
                pit.depth = drained.filled[c] - heights[c];
                pit.lowest = c;
            }
            let (i, j) = ((c % nx) as i64, (c / nx) as i64);
            for d in 0..8 {
                let (a, b) = (i + DI[d], j + DJ[d]);
                if a < 0 || b < 0 || a >= nx as i64 || b >= nz as i64 {
                    continue;
                }
                let m = b as usize * nx + a as usize;
                if label[m] == usize::MAX && under(m) {
                    label[m] = label[k];
                    stack.push(m);
                }
            }
        }
        found.push(pit);
    }
    found
}

/// A binary min-heap of cells by their heights, ties going to the lower cell, so filling's the
/// same every time.
struct Heap {
    keys: Vec<u32>,
    values: Vec<f64>,
}

impl Heap {
    fn with_capacity(n: usize) -> Heap {
        Heap {
            keys: Vec::with_capacity(n),
            values: Vec::with_capacity(n),
        }
    }

    fn below(v: f64, k: u32, w: f64, l: u32) -> bool {
        v < w || (v == w && k < l)
    }

    fn push(&mut self, key: usize, value: f64) {
        let key = key as u32;
        self.keys.push(key);
        self.values.push(value);
        let mut n = self.keys.len() - 1;
        while n > 0 {
            let up = (n - 1) / 2;
            if !Heap::below(value, key, self.values[up], self.keys[up]) {
                break;
            }
            self.keys[n] = self.keys[up];
            self.values[n] = self.values[up];
            n = up;
        }
        self.keys[n] = key;
        self.values[n] = value;
    }

    fn pop(&mut self) -> Option<usize> {
        let top = *self.keys.first()? as usize;
        let key = self.keys.pop().expect("one");
        let value = self.values.pop().expect("one");
        let size = self.keys.len();
        if size == 0 {
            return Some(top);
        }
        let mut n = 0;
        loop {
            let mut child = 2 * n + 1;
            if child >= size {
                break;
            }
            let right = child + 1;
            if right < size
                && Heap::below(
                    self.values[right],
                    self.keys[right],
                    self.values[child],
                    self.keys[child],
                )
            {
                child = right;
            }
            if !Heap::below(self.values[child], self.keys[child], value, key) {
                break;
            }
            self.keys[n] = self.keys[child];
            self.values[n] = self.values[child];
            n = child;
        }
        self.keys[n] = key;
        self.values[n] = value;
        Some(top)
    }
}

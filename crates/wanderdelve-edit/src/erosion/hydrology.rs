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

use super::noise::Mulberry;

/// How much higher each filled cell stands than the one it was reached from, feet.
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
    pub order: Vec<usize>,
    /// The cell each was reached from in filling, or none for an outlet.
    pub from: Vec<Option<usize>>,
    /// The neighbour of eight each drains to, the steepest fall on the filled surface; none for an
    /// outlet.
    pub receiver: Vec<Option<usize>>,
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
    let mut from = vec![None; n];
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
                order.push(k);
            }
        }
    }
    while let Some(k) = heap.pop() {
        order.push(k);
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
            from[m] = Some(k);
            filled[m] = heights[m].max(filled[k] + EPS);
            heap.push(m, filled[m]);
        }
    }
    let receiver = receivers(&filled, nx, nz, outlets, rho8);
    let mut area = vec![cell * cell; n];
    for &k in order.iter().rev() {
        if let Some(r) = receiver[k] {
            area[r] += area[k];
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

fn receivers(filled: &[f64], nx: usize, nz: usize, outlets: &[u8], rho8: Option<u32>) -> Vec<Option<usize>> {
    let mut receiver = vec![None; nx * nz];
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
        let (mut best, mut steepest) = (None, 0.0);
        for d in 0..8 {
            let (a, b) = (i + DI[d], j + DJ[d]);
            if a < 0 || b < 0 || a >= nx as i64 || b >= nz as i64 {
                continue;
            }
            let m = b as usize * nx + a as usize;
            let fall = (filled[k] - filled[m]) / run[d];
            if fall > steepest {
                best = Some(m);
                steepest = fall;
            }
        }
        receiver[k] = best;
    }
    receiver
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
    keys: Vec<usize>,
    values: Vec<f64>,
}

impl Heap {
    fn with_capacity(n: usize) -> Heap {
        Heap {
            keys: Vec::with_capacity(n),
            values: Vec::with_capacity(n),
        }
    }

    fn below(v: f64, k: usize, w: f64, l: usize) -> bool {
        v < w || (v == w && k < l)
    }

    fn push(&mut self, key: usize, value: f64) {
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
        let top = *self.keys.first()?;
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

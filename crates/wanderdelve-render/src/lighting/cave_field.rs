//! Light spreading through cave air, as the old client's `lighting/caveField.js` has it. A cave's
//! air is a grid of points, one per 4 ft column every VOXEL_FT up: point (ci, cj, c) is at the
//! middle of column (ci, cj), c * VOXEL_FT up. Light flows from its seeds to each air point by the
//! shortest way through air, stepping to any of the 26 points round it, so it rounds corners and
//! fades with the way it went, never through rock. Each point keeps how far the light came, and the
//! way it came from, so rock facing the light is lit more.

use std::collections::HashMap;

pub const VOXEL_FT: f64 = 4.0;
const STEP: f64 = VOXEL_FT;
/// A field stops growing past this many points.
const MAX_POINTS: usize = 250_000;

/// What a grid point is: rock, cave air, or cave air where the ground opens over it (a mouth),
/// which tells whether the light reaches the open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Air {
    Rock,
    Cave,
    Open,
}

/// A point the light starts at: `d` feet already come, and `dir` the unit way back to where.
#[derive(Debug, Clone, PartialEq)]
pub struct Seed {
    pub at: [i64; 3],
    pub d: f64,
    pub dir: [f64; 3],
}

/// The light through a cave from its seeds, out to its radius.
#[derive(Debug, Clone)]
pub struct CaveField {
    /// Each point's place, by its column and step.
    pub index: HashMap<[i64; 3], usize>,
    /// Each point's column and step, how far the light came to it, and the unit way back.
    pub at: Vec<[i64; 3]>,
    pub d: Vec<f32>,
    pub dir: Vec<[f32; 3]>,
    /// Whether it reaches air under a mouth.
    pub reaches_open: bool,
    /// The box round the points reached, feet, x0, y0, z0, x1, y1, z1.
    pub bounds: [f64; 6],
    pub radius: f64,
}

/// The 26 steps round a point, each with its length.
fn neighbours() -> Vec<([i64; 3], f64)> {
    let mut out = Vec::new();
    for dc in -1..=1i64 {
        for db in -1..=1i64 {
            for da in -1..=1i64 {
                let axes = da.abs() + db.abs() + dc.abs();
                if axes > 0 {
                    out.push(([da, db, dc], STEP * (axes as f64).sqrt()));
                }
            }
        }
    }
    out
}

/// The point (ci, cj, c)'s place in continent feet.
pub fn point_at([ci, cj, c]: [i64; 3]) -> [f64; 3] {
    [
        (ci as f64 + 0.5) * VOXEL_FT,
        c as f64 * STEP,
        (cj as f64 + 0.5) * VOXEL_FT,
    ]
}

impl CaveField {
    /// The light from `seeds` through the air `air` says is where, the points within `radius`.
    pub fn new(seeds: &[Seed], radius: f64, air: &mut dyn FnMut(i64, i64, i64) -> Air) -> CaveField {
        let mut airs: HashMap<[i64; 3], Air> = HashMap::new();
        let mut air_at = |p: [i64; 3]| *airs.entry(p).or_insert_with(|| air(p[0], p[1], p[2]));
        let mut field = CaveField {
            index: HashMap::new(),
            at: Vec::new(),
            d: Vec::new(),
            dir: Vec::new(),
            reaches_open: false,
            bounds: [
                f64::INFINITY,
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ],
            radius,
        };
        let mut work = Work::default();
        for seed in seeds {
            if seed.d < radius && air_at(seed.at) != Air::Rock {
                work.offer(&mut field, seed.at, seed.d, seed.dir);
            }
        }
        let steps = neighbours();
        while let Some((dist, n)) = work.heap.pop() {
            if work.done[n] || dist > work.d[n] {
                continue;
            }
            work.done[n] = true;
            let [ci, cj, c] = field.at[n];
            if air_at([ci, cj, c]) == Air::Open {
                field.reaches_open = true;
            }
            let p = point_at([ci, cj, c]);
            for k in 0..3 {
                field.bounds[k] = field.bounds[k].min(p[k] - STEP);
                field.bounds[k + 3] = field.bounds[k + 3].max(p[k] + STEP);
            }
            let way = work.dir[n];
            for &([da, db, dc], cost) in &steps {
                let next = dist + cost;
                if next >= radius {
                    continue;
                }
                if air_at([ci + da, cj + db, c + dc]) == Air::Rock {
                    continue;
                }
                // Not between two rock points that meet corner to corner.
                if da != 0 && (db != 0 || dc != 0) && air_at([ci + da, cj, c]) == Air::Rock {
                    continue;
                }
                if db != 0 && (da != 0 || dc != 0) && air_at([ci, cj + db, c]) == Air::Rock {
                    continue;
                }
                if dc != 0 && (da != 0 || db != 0) && air_at([ci, cj, c + dc]) == Air::Rock {
                    continue;
                }
                // The way back: the way the light was coming, turned toward the step just taken.
                let s = cost / STEP;
                let back = [-da as f64 / s, -dc as f64 / s, -db as f64 / s];
                let sum = [way[0] + back[0], way[1] + back[1], way[2] + back[2]];
                let length = (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt();
                let length = if length == 0.0 { 1.0 } else { length };
                work.offer(
                    &mut field,
                    [ci + da, cj + db, c + dc],
                    next,
                    sum.map(|v| v / length),
                );
            }
        }
        let Work { d, dir, .. } = work;
        field.d = d.iter().map(|&v| v as f32).collect();
        field.dir = dir.iter().map(|w| w.map(|v| v as f32)).collect();
        field
    }

    /// How far the light came to continent feet `p`, and the unit way it came from: by the field's
    /// points of the grid cube round it, or those a step further where none of those is air. None
    /// where the light doesn't reach.
    pub fn at(&self, [x, y, z]: [f64; 3]) -> Option<(f64, [f64; 3])> {
        let b = self.bounds;
        if x < b[0] || y < b[1] || z < b[2] || x > b[3] || y > b[4] || z > b[5] {
            return None;
        }
        let corner = [
            (x / VOXEL_FT - 0.5).floor() as i64,
            (z / VOXEL_FT - 0.5).floor() as i64,
            (y / STEP).floor() as i64,
        ];
        self.nearest([x, y, z], corner, 0, 1)
            .or_else(|| self.nearest([x, y, z], corner, -1, 2))
    }

    fn nearest(
        &self,
        [x, y, z]: [f64; 3],
        [a, b, c]: [i64; 3],
        from: i64,
        to: i64,
    ) -> Option<(f64, [f64; 3])> {
        let mut best = f64::INFINITY;
        let mut pick = None;
        for dc in from..=to {
            for db in from..=to {
                for da in from..=to {
                    let q = [a + da, b + db, c + dc];
                    let Some(&n) = self.index.get(&q) else {
                        continue;
                    };
                    if f64::from(self.d[n]) >= self.radius {
                        continue;
                    }
                    let p = point_at(q);
                    let d = f64::from(self.d[n])
                        + ((x - p[0]).powi(2) + (y - p[1]).powi(2) + (z - p[2]).powi(2)).sqrt();
                    if d < best {
                        (best, pick) = (d, Some(n));
                    }
                }
            }
        }
        pick.map(|n| (best, self.dir[n].map(f64::from)))
    }
}

/// The seeds for a light at continent feet `p`: the air points of the grid cube round it.
pub fn light_seeds([x, y, z]: [f64; 3]) -> Vec<Seed> {
    let (a, b, c) = (
        (x / VOXEL_FT - 0.5).floor() as i64,
        (z / VOXEL_FT - 0.5).floor() as i64,
        (y / STEP).floor() as i64,
    );
    let mut out = Vec::new();
    for dc in 0..=1 {
        for db in 0..=1 {
            for da in 0..=1 {
                let at = [a + da, b + db, c + dc];
                let p = point_at(at);
                let to = [x - p[0], y - p[1], z - p[2]];
                let d = (to[0] * to[0] + to[1] * to[1] + to[2] * to[2]).sqrt();
                let dir = if d > 0.0 {
                    to.map(|v| v / d)
                } else {
                    [0.0, 1.0, 0.0]
                };
                out.push(Seed { at, d, dir });
            }
        }
    }
    out
}

/// A field as it's worked out, in f64: each point's distance and way back, whether it's settled,
/// and the points still to settle.
#[derive(Default)]
struct Work {
    d: Vec<f64>,
    dir: Vec<[f64; 3]>,
    done: Vec<bool>,
    heap: Heap,
}

impl Work {
    fn offer(&mut self, field: &mut CaveField, p: [i64; 3], dist: f64, way: [f64; 3]) {
        let n = match field.index.get(&p) {
            Some(&n) => n,
            None => {
                if field.at.len() >= MAX_POINTS {
                    return;
                }
                let n = field.at.len();
                field.index.insert(p, n);
                field.at.push(p);
                self.d.push(f64::INFINITY);
                self.dir.push([0.0; 3]);
                self.done.push(false);
                n
            }
        };
        if self.done[n] || dist >= self.d[n] {
            return;
        }
        self.d[n] = dist;
        self.dir[n] = way;
        self.heap.push(dist, n);
    }
}

/// A binary heap of (priority, value), lowest first, ordering ties as the old client's does.
#[derive(Debug, Default)]
struct Heap {
    keys: Vec<f64>,
    values: Vec<usize>,
}

impl Heap {
    fn push(&mut self, key: f64, value: usize) {
        let mut i = self.keys.len();
        self.keys.push(key);
        self.values.push(value);
        while i > 0 {
            let up = (i - 1) >> 1;
            if self.keys[up] <= key {
                break;
            }
            self.keys[i] = self.keys[up];
            self.values[i] = self.values[up];
            i = up;
        }
        self.keys[i] = key;
        self.values[i] = value;
    }

    fn pop(&mut self) -> Option<(f64, usize)> {
        if self.keys.is_empty() {
            return None;
        }
        let top = (self.keys[0], self.values[0]);
        let key = self.keys.pop().expect("not empty");
        let value = self.values.pop().expect("not empty");
        if !self.keys.is_empty() {
            let mut i = 0;
            loop {
                let mut low = 2 * i + 1;
                if low >= self.keys.len() {
                    break;
                }
                if low + 1 < self.keys.len() && self.keys[low + 1] < self.keys[low] {
                    low += 1;
                }
                if self.keys[low] >= key {
                    break;
                }
                self.keys[i] = self.keys[low];
                self.values[i] = self.values[low];
                i = low;
            }
            self.keys[i] = key;
            self.values[i] = value;
        }
        Some(top)
    }
}

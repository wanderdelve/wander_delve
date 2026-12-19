//! How much of the day reaches each spot of a structure, in its own feet, as the old client's
//! `world/structures/daylight.js` has it: 1 under the open sky, and inside, where something's over
//! you, as much as comes in at its doors, windows and open sides, spreading round corners through
//! the air and never through what's solid. Glass lets it through.
//!
//! The structure's space is cut into CELL_FT cells. A cell with nothing over it (no floor or roof
//! above its middle) is open to the sky. From each covered cell beside an open one, with nothing
//! solid between their middles, the day spreads cell by cell through covered air, fading to nothing
//! REACH_FT in.
//!
//! A point takes the day from the cell just in front of it. When that cell's middle is in something
//! solid (the wall the point's on, a roof's thickness, a plinth), it looks further out the way the
//! point faces, a half cell at a time, so a face beside a solid cell isn't lit as if it were inside
//! it, and never through the wall behind it.

use std::collections::VecDeque;

use wanderdelve_ground::{PreparedStructure, Through};

pub const CELL_FT: f64 = 4.0;
pub const REACH_FT: f64 = 28.0;
/// A surface takes the day from this far in front of it,
const OUT_FT: f64 = 1.5;
/// and looks this much further out, past a solid cell.
const SEEK_FT: f64 = 2.0 * CELL_FT;

/// A cell in something solid.
const SOLID: f32 = -2.0;
/// A covered cell the day doesn't reach.
const UNLIT: f32 = -1.0;

/// The day through a structure, cell by cell.
#[derive(Debug, Clone, PartialEq)]
pub struct Daylight {
    /// Its first cell's low corner.
    pub origin: [f64; 3],
    /// How many cells across, up and along.
    pub size: [usize; 3],
    /// The highest thing over each column's middle, -infinity for nothing: what's above it is open
    /// to the sky. Along x first.
    pub over: Vec<f32>,
    /// Each cell's distance in from the open air, UNLIT for none within reach, SOLID for one in
    /// something solid. Along x, then up, then along z.
    pub dist: Vec<f32>,
}

impl Daylight {
    /// The day in `prepared`, or None for a structure with nothing in it.
    pub fn of(prepared: &PreparedStructure) -> Option<Daylight> {
        let [x0, y0, z0, x1, y1, z1] = prepared.bounds();
        if !x0.is_finite() {
            return None;
        }
        let pad = CELL_FT;
        let snap = |v: f64| ((v - pad) / CELL_FT).floor() * CELL_FT;
        let origin = [snap(x0), snap(y0), snap(z0)];
        let count = |hi: f64, o: f64| ((hi + pad - o) / CELL_FT).ceil() as usize + 1;
        let size = [count(x1, origin[0]), count(y1, origin[1]), count(z1, origin[2])];
        let [nx, ny, nz] = size;
        let middle = |i: usize, j: usize, k: usize| {
            [
                origin[0] + (i as f64 + 0.5) * CELL_FT,
                origin[1] + (j as f64 + 0.5) * CELL_FT,
                origin[2] + (k as f64 + 0.5) * CELL_FT,
            ]
        };
        let mut over = vec![0.0f32; nx * nz];
        for k in 0..nz {
            for i in 0..nx {
                let [x, _, z] = middle(i, 0, k);
                over[k * nx + i] = prepared.cover_at(x, z) as f32;
            }
        }
        let index = |i: usize, j: usize, k: usize| (k * ny + j) * nx + i;
        let open = |i: usize, j: usize, k: usize| middle(i, j, k)[1] > f64::from(over[k * nx + i]);
        let clear = |a: [f64; 3], b: [f64; 3]| {
            !prepared.enters(a, b, Through::Light) && !prepared.enters(b, a, Through::Light)
        };
        let step = |(i, j, k): (usize, usize, usize), [di, dj, dk]: [i64; 3]| {
            let (a, b, c) = (i as i64 + di, j as i64 + dj, k as i64 + dk);
            let inside =
                a >= 0 && b >= 0 && c >= 0 && (a as usize) < nx && (b as usize) < ny && (c as usize) < nz;
            inside.then_some((a as usize, b as usize, c as usize))
        };
        const STEPS: [[i64; 3]; 6] = [
            [1, 0, 0],
            [-1, 0, 0],
            [0, 1, 0],
            [0, -1, 0],
            [0, 0, 1],
            [0, 0, -1],
        ];
        let mut dist = vec![UNLIT; nx * ny * nz];
        let mut queue = VecDeque::new();
        for k in 0..nz {
            for j in 0..ny {
                for i in 0..nx {
                    if open(i, j, k) {
                        continue;
                    }
                    let here = middle(i, j, k);
                    if prepared.solid_at(here, Through::Light) {
                        dist[index(i, j, k)] = SOLID;
                        continue;
                    }
                    // Only a covered cell beside an open one is looked at closely.
                    let lit = STEPS
                        .iter()
                        .filter_map(|&s| step((i, j, k), s))
                        .any(|(a, b, c)| open(a, b, c) && clear(middle(a, b, c), here));
                    if lit {
                        dist[index(i, j, k)] = CELL_FT as f32;
                        queue.push_back((i, j, k));
                    }
                }
            }
        }
        while let Some((i, j, k)) = queue.pop_front() {
            let d = dist[index(i, j, k)] + CELL_FT as f32;
            if f64::from(d) > REACH_FT {
                continue;
            }
            let here = middle(i, j, k);
            for s in STEPS {
                let Some((a, b, c)) = step((i, j, k), s) else {
                    continue;
                };
                if open(a, b, c) {
                    continue;
                }
                let n = index(a, b, c);
                if dist[n] == SOLID || (dist[n] != UNLIT && dist[n] <= d) {
                    continue;
                }
                if !clear(here, middle(a, b, c)) {
                    continue;
                }
                dist[n] = d;
                queue.push_back((a, b, c));
            }
        }
        Some(Daylight {
            origin,
            size,
            over,
            dist,
        })
    }

    /// A cell's day, or None for one in something solid. Outside the field is open sky.
    fn cell_day(&self, i: i64, j: i64, k: i64) -> Option<f64> {
        let [nx, ny, nz] = self.size.map(|n| n as i64);
        if i < 0 || j < 0 || k < 0 || i >= nx || j >= ny || k >= nz {
            return Some(1.0);
        }
        let (i, j, k) = (i as usize, j as usize, k as usize);
        if self.origin[1] + (j as f64 + 0.5) * CELL_FT > f64::from(self.over[k * self.size[0] + i]) {
            return Some(1.0);
        }
        let d = self.dist[(k * self.size[1] + j) * self.size[0] + i];
        if d == SOLID {
            return None;
        }
        if d == UNLIT {
            return Some(0.0);
        }
        let t = (1.0 - f64::from(d) / REACH_FT).max(0.0);
        Some(t * t)
    }

    /// The day at `p` on a surface facing `way`, taken a little in front of it.
    pub fn at(&self, p: [f64; 3], way: [f64; 3]) -> f64 {
        let cell = |k: usize, out: f64| ((p[k] + way[k] * out - self.origin[k]) / CELL_FT).floor() as i64;
        let mut out = OUT_FT;
        while out <= OUT_FT + SEEK_FT {
            if let Some(day) = self.cell_day(cell(0, out), cell(1, out), cell(2, out)) {
                return day;
            }
            out += CELL_FT / 2.0;
        }
        0.0
    }
}

/// The day at `p` facing `way` in a structure whose day is `day`: everywhere 1 in one with nothing
/// in it.
pub fn day_at(day: Option<&Daylight>, p: [f64; 3], way: [f64; 3]) -> f64 {
    day.map_or(1.0, |d| d.at(p, way))
}

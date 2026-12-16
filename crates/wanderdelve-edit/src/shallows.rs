//! Shallows: the sea floor shelved up toward the shore in an area, a port of the old browser
//! editor's `shallows.js`. Out from the shore the floor runs from `depth` feet deep down to the deep
//! sea floor over `width` feet, and it eases back to the floor as it was over `fade` feet at the
//! area's edge. Only ground under the sea is raised, and never to within a foot of its surface, so
//! the coast stays where it is.

use wanderdelve_ground::CELL_FT;

use crate::draft::{Draft, SEA};
use crate::outlines;
use crate::wetting::{Area, Point};

pub const WIDTH_FT: f64 = 1800.0;
pub const DEPTH_FT: f64 = 8.0;
pub const FADE_FT: f64 = 1000.0;
/// The deep sea floor.
pub const FLOOR_FT: f64 = -100.0;
/// How far under the sea's surface shallows stay at least.
const UNDER_FT: f64 = 1.0;
/// How finely the distance to the shore is worked out, unless that's too many points.
const STEP_FT: f64 = 64.0;
const MOST_POINTS: f64 = 4_000_000.0;

#[derive(Clone, Copy, Debug)]
pub struct Shelf {
    pub width: f64,
    pub depth: f64,
    pub fade: f64,
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Shelf {
    pub fn check(&self) -> Result<(), String> {
        if !(self.width > 0.0 && self.width <= 20_000.0) {
            return Err(
                "give a width over 0 and at most 20000 ft, how far out from the shore they reach".into(),
            );
        }
        if !(self.depth >= UNDER_FT && self.depth < -FLOOR_FT) {
            return Err(format!(
                "give a depth at the shore from {UNDER_FT} to under {} ft",
                -FLOOR_FT
            ));
        }
        if !(self.fade >= 0.0 && self.fade <= 20_000.0) {
            return Err("give a fade from 0 to 20000 ft".into());
        }
        Ok(())
    }

    /// How much of them stands at `p`, 0 to 1.
    fn share(&self, area: &Area, p: Point) -> f64 {
        match area {
            Area::Circle(at, radius) => {
                let past = (p[0] - at[0]).hypot(p[1] - at[1]) - radius;
                1.0 - smooth(past / self.fade.max(1e-9))
            }
            Area::Ring(points) => {
                if !outlines::inside(points, p) {
                    return 0.0;
                }
                let edge = (0..points.len())
                    .map(|k| outlines::nearest_on(p, points[k], points[(k + 1) % points.len()]).1)
                    .fold(f64::INFINITY, f64::min);
                if self.fade > 0.0 {
                    smooth(edge / self.fade)
                } else {
                    1.0
                }
            }
            Area::Line(..) => 0.0,
        }
    }

    /// Raises the sea floor in `area` of `draft`.
    pub fn raise(&self, draft: &mut Draft, area: &Area) {
        let grown = match *area {
            Area::Circle(at, radius) => Area::Circle(at, radius + self.fade),
            ref other => other.clone(),
        };
        let (lo, hi) = grown.bounds();
        let shore = Shore::near(draft, lo, hi, self.width);
        let mut heights = Vec::new();
        for gz in lo.1..=hi.1 + 1 {
            for gx in lo.0..=hi.0 + 1 {
                let p = [gx as f64 * CELL_FT, gz as f64 * CELL_FT];
                let Some(ground) = draft.height((gx, gz)).map(|h| f64::from(h) / 4.0) else {
                    continue;
                };
                let at_sea = [(gx - 1, gz - 1), (gx, gz - 1), (gx - 1, gz), (gx, gz)]
                    .into_iter()
                    .any(|c| draft.wet(c).is_some_and(|w| w.kind == SEA));
                if ground >= -UNDER_FT || !at_sea {
                    continue;
                }
                let d = shore.distance(p);
                if d >= self.width {
                    continue;
                }
                let share = self.share(area, p);
                let shelf = -self.depth + (self.depth + FLOOR_FT) * smooth(d / self.width);
                let to = (FLOOR_FT + share * (shelf - FLOOR_FT)).min(-UNDER_FT);
                if share > 0.0 && to > ground {
                    heights.push(((gx, gz), (to * 4.0).round() as i32));
                }
            }
        }
        for (at, h) in heights {
            draft.set_height(at, h);
        }
    }
}

/// How far the land is from points `step` feet apart.
struct Shore {
    from: Point,
    step: f64,
    nx: usize,
    nz: usize,
    /// In steps.
    far: Vec<f64>,
}

impl Shore {
    /// Round the cells from `lo` to `hi` and `width` feet past them, so land just outside counts.
    fn near(draft: &Draft, lo: (i64, i64), hi: (i64, i64), width: f64) -> Shore {
        let mut step = STEP_FT;
        let first = [lo.0, lo.1].map(|v| v as f64 * CELL_FT - width);
        let last = [hi.0, hi.1].map(|v| (v + 1) as f64 * CELL_FT + width);
        let count = |d: usize, step: f64| ((last[d] - first[d]) / step).ceil() + 1.0;
        while count(0, step) * count(1, step) > MOST_POINTS {
            step *= 2.0;
        }
        let (nx, nz) = (count(0, step) as usize, count(1, step) as usize);
        let land: Vec<bool> = (0..nx * nz)
            .map(|k| {
                let p = [
                    first[0] + (k % nx) as f64 * step,
                    first[1] + (k / nx) as f64 * step,
                ];
                draft.height_at(p).is_some_and(|h| h > 0.0)
            })
            .collect();
        Shore {
            from: first,
            step,
            nx,
            nz,
            far: distances(&land, nx, nz),
        }
    }

    /// How far `p` is from land, feet, between the points round it.
    fn distance(&self, p: Point) -> f64 {
        let at = |d: usize, n: usize| {
            let v = ((p[d] - self.from[d]) / self.step).clamp(0.0, (n - 1) as f64);
            let k = (v.floor() as usize).min(n.saturating_sub(2));
            (k, v - k as f64)
        };
        let ((i, u), (j, v)) = (at(0, self.nx), at(1, self.nz));
        let far = |a: usize, b: usize| self.far[(j + b) * self.nx + i + a];
        let row = |b: usize| far(0, b) * (1.0 - u) + far(1, b) * u;
        (row(0) * (1.0 - v) + row(1) * v) * self.step
    }
}

/// How far each point of a grid is from the nearest of `on`, in steps: the exact distance, a
/// column and then a row at a time (Felzenszwalb and Huttenlocher's way).
fn distances(on: &[bool], nx: usize, nz: usize) -> Vec<f64> {
    const FAR: f64 = 1e15;
    let mut grid: Vec<f64> = on.iter().map(|&on| if on { 0.0 } else { FAR }).collect();
    let mut pass = |start: usize, every: usize, n: usize| {
        let f: Vec<f64> = (0..n).map(|k| grid[start + k * every]).collect();
        // The parabolas lowest anywhere, and where each starts being so.
        let mut low: Vec<(usize, f64)> = vec![(0, f64::NEG_INFINITY)];
        for q in 1..n {
            loop {
                let (p, from) = low[low.len() - 1];
                let meet = (f[q] - f[p] + (q * q) as f64 - (p * p) as f64) / (2.0 * (q as f64 - p as f64));
                if meet <= from && low.len() > 1 {
                    low.pop();
                } else {
                    low.push((q, meet));
                    break;
                }
            }
        }
        let mut k = 0;
        for q in 0..n {
            while k + 1 < low.len() && low[k + 1].1 < q as f64 {
                k += 1;
            }
            let p = low[k].0;
            grid[start + q * every] = (q as f64 - p as f64).powi(2) + f[p];
        }
    };
    for i in 0..nx {
        pass(i, nx, nz);
    }
    for j in 0..nz {
        pass(j * nx, 1, nx);
    }
    grid.into_iter().map(f64::sqrt).collect()
}

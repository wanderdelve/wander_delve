//! Erosion over an area of a Land, or all of it (the old editor's `create/erodeArea.js`): the
//! ground worn by drops of rain (`droplets`), then cut by running water and rounded by creep
//! (`eroder`), in rock of varying hardness (`rock`). The drops go first, so the rills they wear
//! lead the valleys rather than the grid's lines.
//!
//! It works on a grid of 16 ft cells, coarser only past `MOST_CELLS`, which holds a whole
//! continent about 70,000 by 40,000 ft. The grid reaches half the area's size past it, 2,000 ft
//! at most, so water running in from round it counts. Only the area changes, its change easing
//! in over `FEATHER_FT` inside its edge. Water leaves at the grid's edge and into the sea, and
//! the sea is left as it is. The grid's change is laid on the ground smoothly on a
//! finer grid where it fits, so the ground's own detail stays, and the pits that leaves are
//! breached there.
//!
//! A `Run` takes it a step at a time, so a window can show how far along it is and the ground as
//! it stands, and stop it.

pub mod droplets;
pub mod eroder;
pub mod flow;
pub mod hydrology;
pub mod noise;
pub mod rock;

use serde::{Deserialize, Serialize};
use wanderdelve_ground::CELL_FT;
use wanderdelve_source::edit::{Corner, SQUARE_CELLS};
use wanderdelve_source::land::Ground;
use wanderdelve_source::placements::CHUNK_FT;

pub use eroder::Style;
use eroder::{BREACH_FT, Eroder, Grid, Tuning, breach_pits, hold_of};

/// How far in from an area's edge its change eases in over, feet.
pub const FEATHER_FT: f64 = 200.0;
/// The most steps a run takes.
pub const MOST_STEPS: u32 = 1000;
const COARSE_FT: f64 = 16.0;
const MOST_CELLS: usize = 12_000_000;
const MARGIN: f64 = 0.5;
const MOST_MARGIN_FT: f64 = 2000.0;
const FINE_FT: f64 = CELL_FT;
const MOST_FINE_CELLS: usize = 16_000_000;
/// The ground off the Land's edge, for erosion: the sea floor.
const OFF_FT: f64 = -100.0;

/// How the style's named in files and on the command line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    #[default]
    Mountains,
    Hills,
}

impl From<Shape> for Style {
    fn from(s: Shape) -> Style {
        match s {
            Shape::Mountains => Style::Mountains,
            Shape::Hills => Style::Hills,
        }
    }
}

/// Which erosion: the fine one, on 16 ft cells, worn by rain first, in a style; or the broad one,
/// on `VALLEY_FT` cells, carving the main valleys and the ridges between them. The broad one
/// gives the ground its own surface, softened, so the ground's smaller shapes go, and the fine one
/// adds detail back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    Erode(Style),
    Valleys,
}

/// The cells the broad pass works on, feet.
pub const VALLEY_FT: f64 = 128.0;
/// The broad pass's steps unless it's told otherwise.
pub const VALLEY_STEPS: u32 = 300;

/// How the broad pass cuts: water cuts only where a million square feet drains, so only main
/// valleys form; creep's strong and slopes gentler than the fine pass's, so they come out broad,
/// about 1,000 to 3,000 ft across, with rounded ridges between.
const VALLEY_TUNING: Tuning = Tuning {
    k: 0.05,
    channel_sqft: 1_000_000.0,
    creep: 800.0,
    hold_deg: 40.0,
    top_deg: 50.0,
    slide_deg: 40.0,
    rough_ft: 20.0,
};
/// How many times the broad pass's ground is softened before it's laid, so its grid doesn't show.
const VALLEY_SOFTENS: usize = 2;

/// Why erosion over `area` (none for all the Land) for `steps` can't run, if it can't.
pub fn check(area: Option<&[[f64; 2]]>, steps: u32) -> Result<(), String> {
    if let Some(points) = area {
        if points.len() < 3 {
            return Err("give an area three points or more round it".into());
        }
        if !points.iter().flatten().all(|v| v.is_finite()) {
            return Err("give each of the area's points as X,Z in feet".into());
        }
    }
    if !(1..=MOST_STEPS).contains(&steps) {
        return Err(format!("give an amount from 1 to {MOST_STEPS} steps"));
    }
    Ok(())
}

/// A lattice of places, `nx` by `nz`, `cell` ft apart from (x0, z0).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Lattice {
    nx: usize,
    nz: usize,
    cell: f64,
    x0: f64,
    z0: f64,
}

impl Lattice {
    fn place(&self, k: usize) -> [f64; 2] {
        [
            self.x0 + (k % self.nx) as f64 * self.cell,
            self.z0 + (k / self.nx) as f64 * self.cell,
        ]
    }

    fn edge(&self, k: usize) -> bool {
        let (i, j) = (k % self.nx, k / self.nx);
        i == 0 || j == 0 || i == self.nx - 1 || j == self.nz - 1
    }
}

/// Whether (x, z) is sea: under the ground's sea water, or off the Land. Low ground the sea doesn't
/// cover is ground like any other, where water pools in pits and spills on.
fn sea_at(ground: &Ground, x: f64, z: f64) -> bool {
    let (gx, gz) = ((x / CELL_FT).floor() as i64, (z / CELL_FT).floor() as i64);
    if ground.height(gx, gz).is_none() {
        return true;
    }
    let (sx, sz) = (gx.div_euclid(SQUARE_CELLS), gz.div_euclid(SQUARE_CELLS));
    let bit = gz.rem_euclid(SQUARE_CELLS) * SQUARE_CELLS + gx.rem_euclid(SQUARE_CELLS);
    ground
        .water(sx, sz)
        .is_some_and(|w| w.kind == SEA && w.wet >> bit & 1 == 1)
}

/// The kind of water that's sea.
const SEA: u8 = 1;

/// The ground's height at (x, z), feet, read between its corners; the sea floor off it.
fn height_at(ground: &Ground, x: f64, z: f64) -> f64 {
    let (u, v) = (x / CELL_FT, z / CELL_FT);
    let (i, j) = (u.floor() as i64, v.floor() as i64);
    let (fu, fv) = (u - i as f64, v - j as f64);
    let at = |a, b| ground.height(a, b).map_or(OFF_FT, |h| f64::from(h) / 4.0);
    let (nw, ne, sw, se) = (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1));
    (nw * (1.0 - fu) + ne * fu) * (1.0 - fv) + (sw * (1.0 - fu) + se * fu) * fv
}

/// Whether (x, z) is inside the ring `points`.
pub fn in_ring(points: &[[f64; 2]], x: f64, z: f64) -> bool {
    let mut inside = false;
    let mut j = points.len() - 1;
    for i in 0..points.len() {
        let (a, b) = (points[i], points[j]);
        if (a[1] > z) != (b[1] > z) && x < (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// How far (x, z) is from the ring `points`' nearest edge, feet.
pub fn to_edge(points: &[[f64; 2]], x: f64, z: f64) -> f64 {
    let mut best = f64::INFINITY;
    for i in 0..points.len() {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let length2 = dx * dx + dz * dz;
        let t = if length2 > 0.0 {
            (((x - a[0]) * dx + (z - a[1]) * dz) / length2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        best = best.min((x - a[0] - dx * t).hypot(z - a[1] - dz * t));
    }
    best
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The box of the area, or of all the Land's ground.
fn bounds(ground: &Ground, area: Option<&[[f64; 2]]>) -> Option<[f64; 4]> {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    let mut grow = |x: f64, z: f64| {
        b = [b[0].min(x), b[1].min(z), b[2].max(x), b[3].max(z)];
    };
    match area {
        Some(points) => points.iter().for_each(|p| grow(p[0], p[1])),
        None => ground.chunks().for_each(|(cx, cz)| {
            grow(f64::from(cx) * CHUNK_FT, f64::from(cz) * CHUNK_FT);
            grow(f64::from(cx + 1) * CHUNK_FT, f64::from(cz + 1) * CHUNK_FT);
        }),
    }
    b[0].is_finite().then_some(b)
}

/// Erosion under way over an area of a Land, or all of it, a step at a time, so a window can
/// show how far along it is, show the ground as it stands, and stop it.
pub struct Run {
    area: Option<Vec<[f64; 2]>>,
    bounds: [f64; 4],
    coarse: Lattice,
    start: Vec<f64>,
    smooth: bool,
    eroder: Option<Eroder>,
    steps: u32,
    done: u32,
}

impl Run {
    /// Readies erosion over the ring `area`, or all the Land's ground for none, in `style`, for
    /// `steps`: the ground read onto the coarse grid and worn by drops of rain. None when there's
    /// no ground to erode.
    pub fn start(
        ground: &Ground,
        area: Option<&[[f64; 2]]>,
        style: Style,
        steps: u32,
    ) -> Result<Option<Run>, String> {
        Run::begin(ground, area, Pass::Erode(style), steps)
    }

    /// Readies the broad pass over the ring `area`, or all the Land's ground for none, for
    /// `steps`.
    pub fn valleys(ground: &Ground, area: Option<&[[f64; 2]]>, steps: u32) -> Result<Option<Run>, String> {
        Run::begin(ground, area, Pass::Valleys, steps)
    }

    fn begin(
        ground: &Ground,
        area: Option<&[[f64; 2]]>,
        pass: Pass,
        steps: u32,
    ) -> Result<Option<Run>, String> {
        check(area, steps)?;
        let Some(b) = bounds(ground, area) else {
            return Ok(None);
        };
        let margin = match area {
            Some(_) => (MARGIN * (b[2] - b[0]).max(b[3] - b[1])).min(MOST_MARGIN_FT),
            None => 0.0,
        };
        let cell = match pass {
            Pass::Erode(_) => COARSE_FT,
            Pass::Valleys => VALLEY_FT,
        };
        let coarse = lattice(b, cell, MOST_CELLS, margin, 1.0);
        let n = coarse.nx * coarse.nz;
        let heights: Vec<f64> = (0..n)
            .map(|k| {
                let [x, z] = coarse.place(k);
                height_at(ground, x, z)
            })
            .collect();
        let mut weight = vec![0.0; n];
        let mut outlets = vec![0u8; n];
        for k in 0..n {
            let [x, z] = coarse.place(k);
            let sea = sea_at(ground, x, z);
            if coarse.edge(k) || sea {
                outlets[k] = 1;
            }
            if !sea && area.is_none_or(|p| in_ring(p, x, z)) {
                weight[k] = area.map_or(1.0, |p| smooth(to_edge(p, x, z) / FEATHER_FT));
            }
        }
        let grid = Grid {
            heights,
            nx: coarse.nx,
            nz: coarse.nz,
            cell: coarse.cell,
            x0: coarse.x0,
            z0: coarse.z0,
        };
        let (worn, tuning) = match pass {
            Pass::Erode(style) => {
                let hold = hold_of(&grid.heights, Some(&weight), style.top());
                let worn = Grid {
                    heights: droplets::wear(&grid, &weight, &hold),
                    ..grid.clone()
                };
                (worn, Tuning::from(style))
            }
            Pass::Valleys => (grid.clone(), VALLEY_TUNING),
        };
        Ok(Some(Run {
            area: area.map(<[[f64; 2]]>::to_vec),
            bounds: b,
            coarse,
            start: grid.heights,
            smooth: pass == Pass::Valleys,
            eroder: Some(Eroder::new(worn, tuning, weight, outlets)),
            steps,
            done: 0,
        }))
    }

    /// How far along it is, 0 to 1.
    pub fn progress(&self) -> f64 {
        f64::from(self.done) / f64::from(self.steps + 1)
    }

    /// Takes one step more; false once every step's taken.
    pub fn step(&mut self) -> bool {
        let Some(eroder) = self.eroder.as_mut().filter(|_| self.done < self.steps) else {
            return false;
        };
        eroder.step();
        self.done += 1;
        true
    }

    /// The heights it gives the corners it changes so far, quarter feet, laid on `ground` as it
    /// was when it started, smoothly but without the last touches `finish` gives.
    pub fn preview(&self, ground: &Ground) -> Vec<(Corner, i32)> {
        let Some(eroder) = &self.eroder else {
            return Vec::new();
        };
        let change: Vec<f64> = eroder
            .heights()
            .iter()
            .zip(&self.start)
            .map(|(a, b)| a - b)
            .collect();
        self.corners(ground, &change, false)
    }

    /// The heights it gives the corners it changes, quarter feet, laid on `ground` as it was when
    /// it started: the tallest ground keeping its height, shallow pits breached, and the change
    /// eased in at the area's edge.
    pub fn finish(mut self, ground: &Ground) -> Vec<(Corner, i32)> {
        let Some(eroder) = self.eroder.take() else {
            return Vec::new();
        };
        let after = eroder.finish();
        let change: Vec<f64> = after.iter().zip(&self.start).map(|(a, b)| a - b).collect();
        self.corners(ground, &change, true)
    }

    /// The coarse `change` laid on `ground`'s corners inside the area, on dry ground, breaching
    /// what pits it leaves when `breach` says to.
    fn corners(&self, ground: &Ground, change: &[f64], breach: bool) -> Vec<(Corner, i32)> {
        let after: Vec<f64>;
        let change = if self.smooth {
            let mut heights: Vec<f64> = change.iter().zip(&self.start).map(|(d, h)| d + h).collect();
            for _ in 0..VALLEY_SOFTENS {
                heights = soften(&heights, self.coarse.nx, self.coarse.nz);
            }
            after = heights;
            &after[..]
        } else {
            change
        };
        let b = self.bounds;
        let area = self.area.as_deref();
        let inside = |x: f64, z: f64| area.is_none_or(|p| in_ring(p, x, z));
        let fine = lattice(b, FINE_FT, MOST_FINE_CELLS, FINE_FT, 0.0);
        let moved = laid(ground, &self.coarse, change, self.smooth, &fine, &inside, breach);
        let read = |i: i64, j: i64| {
            let (i, j) = (
                i.clamp(0, fine.nx as i64 - 1) as usize,
                j.clamp(0, fine.nz as i64 - 1) as usize,
            );
            moved[j * fine.nx + i]
        };
        let mut out = Vec::new();
        let span = |a: f64, b: f64| (a / CELL_FT).floor() as i64..=(b / CELL_FT).ceil() as i64;
        for gz in span(b[1], b[3]) {
            for gx in span(b[0], b[2]) {
                let (x, z) = (gx as f64 * CELL_FT, gz as f64 * CELL_FT);
                let Some(h) = ground.height(gx, gz) else { continue };
                if sea_at(ground, x, z) || !inside(x, z) {
                    continue;
                }
                let (u, v) = ((x - fine.x0) / fine.cell, (z - fine.z0) / fine.cell);
                let (i, j) = (u.floor() as i64, v.floor() as i64);
                let (fu, fv) = (u - i as f64, v - j as f64);
                let d = (read(i, j) * (1.0 - fu) + read(i + 1, j) * fu) * (1.0 - fv)
                    + (read(i, j + 1) * (1.0 - fu) + read(i + 1, j + 1) * fu) * fv;
                let d = if self.smooth { d - f64::from(h) / 4.0 } else { d };
                // Breaching on the fine lattice cuts right to the edge, so ease it in there too.
                let d = d * area.map_or(1.0, |p| smooth(to_edge(p, x, z) / FEATHER_FT));
                let after = (f64::from(h) + d * 4.0).round() as i32;
                if after != h {
                    out.push(((gx, gz), after));
                }
            }
        }
        out
    }
}

/// A lattice over the box `b` and `margin` past it, `cell` ft apart or as many times twice that
/// as keeps it to `most` places; `snap` lines it up on its cell from the origin, or 0 on the box.
fn lattice(b: [f64; 4], mut cell: f64, most: usize, margin: f64, snap: f64) -> Lattice {
    loop {
        let (x0, z0) = if snap > 0.0 {
            (
                ((b[0] - margin) / cell).floor() * cell,
                ((b[1] - margin) / cell).floor() * cell,
            )
        } else {
            (b[0] - margin, b[1] - margin)
        };
        let nx = ((b[2] + margin - x0) / cell).ceil() as usize + 1;
        let nz = ((b[3] + margin - z0) / cell).ceil() as usize + 1;
        if nx * nz <= most {
            break Lattice { nx, nz, cell, x0, z0 };
        }
        cell *= 2.0;
    }
}

/// The heights erosion gives the corners it changes, quarter feet: over the ring `area`, or all
/// the Land's ground for none, in `style`, for `steps`. `progress` hears how far along it is, 0
/// to 1, and stops it by returning false, when it gives back None.
pub fn heights(
    ground: &Ground,
    area: Option<&[[f64; 2]]>,
    pass: Pass,
    steps: u32,
    progress: &mut dyn FnMut(f64) -> bool,
) -> Result<Option<Vec<(Corner, i32)>>, String> {
    let Some(mut run) = Run::begin(ground, area, pass, steps)? else {
        return Ok(Some(Vec::new()));
    };
    loop {
        if !progress(run.progress()) {
            return Ok(None);
        }
        if !run.step() {
            break;
        }
    }
    let out = run.finish(ground);
    progress(1.0);
    Ok(Some(out))
}

/// How far the ground on the `fine` lattice moves for the coarse `change`, inside the area, or
/// when `whole` the heights it takes. The
/// coarse change is read between its cells smoothly (Catmull-Rom), so it bends rather than kinks,
/// and laid on the ground's own heights; or, when `whole`, `change` is the coarse heights
/// themselves, and the ground takes them, smooth, losing its own detail. The pits that leaves no
/// deeper than `BREACH_FT` are breached, each cut widened a cell each side so it reads on coarser
/// grids too.
fn laid(
    ground: &Ground,
    coarse: &Lattice,
    change: &[f64],
    whole: bool,
    fine: &Lattice,
    inside: &dyn Fn(f64, f64) -> bool,
    breach: bool,
) -> Vec<f64> {
    let at = |i: i64, j: i64| {
        let (i, j) = (
            i.clamp(0, coarse.nx as i64 - 1) as usize,
            j.clamp(0, coarse.nz as i64 - 1) as usize,
        );
        change[j * coarse.nx + i]
    };
    let spline = |a: f64, b: f64, c: f64, d: f64, t: f64| {
        b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
    };
    let (fx, fz) = (fine.nx, fine.nz);
    let mut rows = vec![0.0; coarse.nz * fx];
    for r in 0..coarse.nz {
        for i in 0..fx {
            let u = (fine.x0 + i as f64 * fine.cell - coarse.x0) / coarse.cell;
            let c = u.floor() as i64;
            let r = r as i64;
            rows[r as usize * fx + i] =
                spline(at(c - 1, r), at(c, r), at(c + 1, r), at(c + 2, r), u - c as f64);
        }
    }
    let column = |r: i64, i: usize| rows[r.clamp(0, coarse.nz as i64 - 1) as usize * fx + i];
    let n = fx * fz;
    let mut now = vec![0.0; n];
    let mut h = vec![0.0; n];
    let mut w = vec![0.0; n];
    let mut out = vec![0u8; n];
    for j in 0..fz {
        let z = fine.z0 + j as f64 * fine.cell;
        let v = (z - coarse.z0) / coarse.cell;
        let r = v.floor() as i64;
        for i in 0..fx {
            let x = fine.x0 + i as f64 * fine.cell;
            let k = j * fx + i;
            now[k] = height_at(ground, x, z);
            let sea = sea_at(ground, x, z);
            let within = inside(x, z) && !sea;
            let d = if within {
                spline(
                    column(r - 1, i),
                    column(r, i),
                    column(r + 1, i),
                    column(r + 2, i),
                    v - r as f64,
                )
            } else {
                0.0
            };
            h[k] = if within && whole { d } else { now[k] + d };
            w[k] = if within { 1.0 } else { 0.0 };
            if fine.edge(k) || sea {
                out[k] = 1;
            }
        }
    }
    if !breach {
        return if whole {
            h
        } else {
            h.iter().zip(&now).map(|(a, b)| a - b).collect()
        };
    }
    let before = h.clone();
    breach_pits(&mut h, fx, fz, fine.cell, &w, &out, BREACH_FT);
    // Widen each cut a cell each side.
    let cut: Vec<usize> = (0..n).filter(|&k| h[k] < before[k]).collect();
    for k in cut {
        let (i, j) = (k % fx, k / fx);
        for b in j.saturating_sub(1)..=(j + 1).min(fz - 1) {
            for a in i.saturating_sub(1)..=(i + 1).min(fx - 1) {
                let m = b * fx + a;
                if w[m] > 0.0 {
                    h[m] = h[m].min(h[k]);
                }
            }
        }
    }
    if whole {
        return h;
    }
    h.iter().zip(&now).map(|(a, b)| a - b).collect()
}

/// `values` on an `nx` by `nz` grid softened once, each the average round it weighted 1 2 1 each
/// way.
fn soften(values: &[f64], nx: usize, nz: usize) -> Vec<f64> {
    let at = |i: usize, j: usize| values[j * nx + i];
    let across: Vec<f64> = (0..nx * nz)
        .map(|k| {
            let (i, j) = (k % nx, k / nx);
            (at(i.saturating_sub(1), j) + 2.0 * at(i, j) + at((i + 1).min(nx - 1), j)) / 4.0
        })
        .collect();
    (0..nx * nz)
        .map(|k| {
            let (i, j) = (k % nx, k / nx);
            let up = across[j.saturating_sub(1) * nx + i];
            let down = across[(j + 1).min(nz - 1) * nx + i];
            (up + 2.0 * across[k] + down) / 4.0
        })
        .collect()
}

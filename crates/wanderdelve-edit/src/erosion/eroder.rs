//! Erodes a grid of ground heights as running water and creep would (the old editor's
//! `v2/erosion.js`): stream-power erosion, k A^m S, cut where much ground drains and the ground
//! falls steeply, and creep, which rounds the ground off as soil slides. Valleys cut and join
//! downhill, with ridges and spurs between them, and pits are cut through at their spills.
//!
//! First the ground's roughened a few feet, so water running down an even slope bends. Every
//! `RECOUNT` steps the ground's parted into basins by where its water leaves (`hydrology`), and
//! each step works on each basin alone, on as many threads as there are, reading the ground over
//! its divides as it stood at the step's start, so it comes out the same however many share it.
//! Each step routes water over the ground as it stands, a diagonal's run drawn at random each step
//! (Rho8), then cuts each cell toward the cell it drains to, from the outlets up, implicitly
//! (Braun and Willett 2013): h = (h + F h_r) / (1 + F), F = k A^m / the distance. Softer rock
//! (`rock`) is cut faster. Water only cuts where at least `CHANNEL_SQFT` drains. Then ground
//! steeper than it holds slides back, and creep moves ground downhill, faster the nearer it is to
//! the slide angle (Roering et al. 1999), so a valley's sides fall back to a V. Up a mountain's top
//! half the steepest ground rises to `top` degrees at its peak, so its crest stands too steep to
//! walk while its lower flanks stay walkable. Last, the tallest ground keeps its height, and pits
//! no deeper than `BREACH_FT` are breached, as a lake's outlet cuts down (Lindsay 2016).
//!
//! With `varied` weather and rock, each step's a storm (`weather`): its strength drawn, mostly weak
//! and now and then several times the average, raining in patches, and rivers carry the rain
//! gathered upstream. Wet ground slides at a lower angle, and creep feels storms a little. Rock's
//! hardness varies over patches a few hundred feet across too, and its layers are thicker, tilted
//! and folded (`rock::wavy_hardness`). Hard rock stands steeper, up to cliffs, and creeps slower.
//!
//! `weight` says how much each cell may change: 0 for ground read only, which still passes its
//! water along, to 1, easing the change in at an area's edge.

use super::hydrology::{Basins, NONE, basins, drain, drain_basin, pits};
use super::rock::{Body, body_at, hardness, wavy_hardness};
use super::weather::Storm;
use crate::noise::fbm;

pub const K: f64 = 1e-2;
pub const M: f64 = 0.5;
/// Water cuts only where at least this much ground drains, square feet.
pub const CHANNEL_SQFT: f64 = 60_000.0;
pub const STEPS: u32 = 150;
/// The angle creep holds ground under, degrees, and the steepest ground stands at all.
pub const SLIDE_DEG: f64 = 40.0;
pub const HOLD_DEG: f64 = 48.0;
/// Where the steepest ground starts rising toward a peak's, the share of the way up.
const STEEP_FROM: f64 = 0.5;
pub const BREACH_FT: f64 = 40.0;
const BREACHES: usize = 5;
const ROUGH_FT: f64 = 6.0;
const ROUGH_WAVE_FT: f64 = 512.0;
const ROUGH_SEED: i32 = 0x0051_ed27;
const NEAREST: f64 = 0.95;
const SETTLES: usize = 20;
/// How many steps the basins hold before they're found again.
pub const RECOUNT: u32 = 10;
/// Rock's hardness also varies over patches about this far across, times from 1 / `LOCAL_SPREAD`
/// to `LOCAL_SPREAD`, on top of its bodies' and layers', so hard knobs stand in hard bodies.
const LOCAL_FT: f64 = 500.0;
const LOCAL_SPREAD: f64 = 2.0;
const LOCAL_SEED: i32 = 0x6b17;
/// The steepest the softest and hardest rock stand, degrees, and the hardness at each end.
const SOFT_HOLD_DEG: f64 = 34.0;
const HARD_HOLD_DEG: f64 = 70.0;
const SOFT_ROCK: f64 = 0.25;
const HARD_ROCK: f64 = 6.0;
/// How much each cell's steepest slope is jittered, degrees, and over how far, so cliff faces
/// break up rather than lining up with the grid.
const JITTER_DEG: f64 = 6.0;
const JITTER_FT: f64 = 48.0;
const JITTER_SEED: i32 = 0x1e77;
/// How much lower than it holds dry ground stands where a storm's rain is heaviest, degrees.
const WET_SLIDE_DEG: f64 = 6.0;
/// How much of a storm's strength creep feels: 0 none, 1 all.
const CREEP_STORMINESS: f64 = 0.25;

/// How eroded ground's shaped: mountains' sharp crests, or hills' rounded ones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    #[default]
    Mountains,
    Hills,
}

impl Style {
    /// How much creep moves ground a step, square feet.
    pub fn creep(self) -> f64 {
        match self {
            Style::Mountains => 2.0,
            Style::Hills => 20.0,
        }
    }

    /// The steepest ground stands at a peak, degrees.
    pub fn top(self) -> f64 {
        match self {
            Style::Mountains => 62.0,
            Style::Hills => HOLD_DEG,
        }
    }
}

/// How an erosion cuts and rounds: how fast water cuts (`k`), how much ground must drain for it to
/// (`channel_sqft`), how much creep moves a step, square feet (`creep`), the steepest ground stands
/// low down and at a peak (`hold_deg`, `top_deg`), the angle creep holds it under (`slide_deg`),
/// how far it's roughened first (`rough_ft`), and whether the weather and the rock vary
/// (`varied`): storms of their own strength, raining on some places more than others, and rock
/// whose hardness also sets how steep it stands and how fast it creeps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    pub k: f64,
    pub channel_sqft: f64,
    pub creep: f64,
    pub hold_deg: f64,
    pub top_deg: f64,
    pub slide_deg: f64,
    pub rough_ft: f64,
    pub varied: bool,
}

impl From<Style> for Tuning {
    fn from(style: Style) -> Tuning {
        Tuning {
            k: K,
            channel_sqft: CHANNEL_SQFT,
            creep: style.creep(),
            hold_deg: HOLD_DEG,
            top_deg: style.top(),
            slide_deg: SLIDE_DEG,
            rough_ft: ROUGH_FT,
            varied: true,
        }
    }
}

/// A grid of ground heights, row by row, with where its first cell is, feet.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    pub heights: Vec<f64>,
    pub nx: usize,
    pub nz: usize,
    pub cell: f64,
    pub x0: f64,
    pub z0: f64,
}

impl Grid {
    fn place(&self, k: usize) -> (f64, f64) {
        (
            self.x0 + (k % self.nx) as f64 * self.cell,
            self.z0 + (k / self.nx) as f64 * self.cell,
        )
    }
}

/// Erosion under way, a step at a time.
pub struct Eroder {
    grid: Grid,
    start: Vec<f64>,
    weight: Vec<f64>,
    outlets: Vec<u8>,
    bodies: Vec<Body>,
    hold: Vec<f64>,
    critical: Vec<f64>,
    /// How much harder each cell's rock is than its body's, and how fast it creeps, times the most.
    local: Vec<f32>,
    creeps: Vec<f32>,
    tuning: Tuning,
    step: u32,
    basins: Basins,
    batches: Vec<Vec<u32>>,
    workers: usize,
}

impl Eroder {
    /// Starts eroding `grid` as `tuning` says, or a style's tuning, each cell changing as much as
    /// `weight` says, water leaving at `outlets`.
    pub fn new(mut grid: Grid, tuning: impl Into<Tuning>, weight: Vec<f64>, outlets: Vec<u8>) -> Eroder {
        let tuning = tuning.into();
        let n = grid.nx * grid.nz;
        let start = grid.heights.clone();
        let bodies: Vec<Body> = (0..n)
            .map(|k| {
                let (x, z) = grid.place(k);
                body_at(x, z)
            })
            .collect();
        let local: Vec<f32> = (0..n)
            .map(|k| {
                let (x, z) = grid.place(k);
                if tuning.varied {
                    LOCAL_SPREAD.powf(fbm(x, z, LOCAL_SEED, LOCAL_FT, 3)) as f32
                } else {
                    1.0
                }
            })
            .collect();
        let mut hold = hold_between(&start, Some(&weight), tuning.hold_deg, tuning.top_deg);
        let mut creeps = vec![1.0f32; n];
        if tuning.varied {
            for k in 0..n {
                let (x, z) = grid.place(k);
                let rock = wavy_hardness(x, start[k], z, &bodies[k]) * f64::from(local[k]);
                let jitter = JITTER_DEG * fbm(x, z, JITTER_SEED, JITTER_FT, 2);
                hold[k] = rock_hold(hold[k], rock, jitter);
                creeps[k] = (1.0 / rock).min(1.0) as f32;
            }
        }
        let critical = hold
            .iter()
            .map(|most| {
                (most.atan() - (tuning.hold_deg - tuning.slide_deg).to_radians())
                    .tan()
                    .powi(2)
            })
            .collect();
        for k in 0..n {
            let (x, z) = grid.place(k);
            grid.heights[k] += weight[k] * tuning.rough_ft * fbm(x, z, ROUGH_SEED, ROUGH_WAVE_FT, 2);
        }
        Eroder {
            grid,
            start,
            weight,
            outlets,
            bodies,
            hold,
            critical,
            local,
            creeps,
            tuning,
            step: 0,
            basins: Basins {
                label: Vec::new(),
                slot: Vec::new(),
                cells: Vec::new(),
            },
            batches: Vec::new(),
            workers: std::thread::available_parallelism()
                .map_or(1, |n| n.get())
                .min(n.div_ceil(WORKER_CELLS))
                .max(1),
        }
    }

    /// The heights as they stand.
    pub fn heights(&self) -> &[f64] {
        &self.grid.heights
    }

    /// Makes each cell cut under `level` ft, from over it, joined to the cells `sea` marks through
    /// such cells, sea too: an outlet that changes no more, so ground cut under the sea's level
    /// that the sea reaches becomes sea. Ground that started under it stays ground. Marks them in
    /// `sea`.
    pub fn flood_below(&mut self, level: f64, sea: &mut [u8]) {
        let Grid { nx, nz, .. } = self.grid;
        let h = &self.grid.heights;
        let mut queue: Vec<usize> = (0..sea.len()).filter(|&k| sea[k] != 0).collect();
        while let Some(k) = queue.pop() {
            let (i, j) = (k % nx, k / nx);
            for (a, b) in [
                (i.wrapping_sub(1), j),
                (i + 1, j),
                (i, j.wrapping_sub(1)),
                (i, j + 1),
            ] {
                if a >= nx || b >= nz {
                    continue;
                }
                let m = b * nx + a;
                if sea[m] == 0 && h[m] < level && self.start[m] >= level {
                    sea[m] = 1;
                    self.outlets[m] = 1;
                    self.weight[m] = 0.0;
                    queue.push(m);
                }
            }
        }
    }

    /// Splits the work across `workers` threads; the heights come out the same however many.
    pub fn set_workers(&mut self, workers: usize) {
        self.workers = workers.max(1);
    }

    /// One step more.
    pub fn step(&mut self) {
        self.step += 1;
        let Grid { nx, nz, cell, .. } = self.grid;
        if (self.step - 1).is_multiple_of(RECOUNT) {
            let drained = drain(&self.grid.heights, nx, nz, cell, &self.outlets, None);
            self.basins = basins(&drained);
            self.batches = batches(&self.basins, self.workers);
        }
        let storm = if self.tuning.varied {
            let Grid { x0, z0, .. } = self.grid;
            Storm::of(self.step, x0, z0, nx as f64 * cell, nz as f64 * cell)
        } else {
            Storm::even()
        };
        let before = std::mem::take(&mut self.grid.heights);
        let done: Vec<Vec<(u32, Vec<f64>)>> = std::thread::scope(|scope| {
            let this = &*self;
            let before = &before;
            let storm = &storm;
            let running: Vec<_> = this
                .batches
                .iter()
                .map(|batch| {
                    scope.spawn(move || {
                        batch
                            .iter()
                            .map(|&id| (id, this.erode_basin(id, before, storm)))
                            .collect()
                    })
                })
                .collect();
            running
                .into_iter()
                .map(|r| r.join().expect("a basin erodes"))
                .collect()
        });
        self.grid.heights = before.clone();
        for (id, heights) in done.into_iter().flatten() {
            for (&c, h) in self.basins.cells[id as usize].iter().zip(heights) {
                self.grid.heights[c] = h;
            }
        }
        self.creep_step(1.0 + CREEP_STORMINESS * (storm.strength - 1.0));
        for (i, h) in self.grid.heights.iter_mut().enumerate() {
            if self.weight[i] < 1.0 {
                *h = before[i] + self.weight[i] * (*h - before[i]);
            }
        }
    }

    /// Basin `id`'s heights after a step's cutting and sliding, in its cells' order, from the
    /// heights `before` it; ground over its divide is read as it stood before.
    fn erode_basin(&self, id: u32, before: &[f64], storm: &Storm) -> Vec<f64> {
        let Grid {
            nx, nz, cell, x0, z0, ..
        } = self.grid;
        let cells = &self.basins.cells[id as usize];
        let mut h: Vec<f64> = cells.iter().map(|&c| before[c]).collect();
        let drained = drain_basin(&h, &self.basins, id, nx, nz, cell, self.step, self.tuning.varied);
        let diagonal = cell * std::f64::consts::SQRT_2;
        let place = |c: usize| (x0 + (c % nx) as f64 * cell, z0 + (c / nx) as f64 * cell);
        let rain: Vec<f64> = cells
            .iter()
            .map(|&c| {
                let (x, z) = place(c);
                storm.rain(x, z)
            })
            .collect();
        // The rain gathered through each cell, square feet of ground times the rain on it.
        let mut water: Vec<f64> = rain.iter().map(|r| r * cell * cell).collect();
        for &i in drained.order.iter().rev() {
            let r = drained.receiver[i as usize];
            if r != NONE {
                water[r as usize] += water[i as usize];
            }
        }
        for &i in &drained.order {
            let (i, r) = (i as usize, drained.receiver[i as usize]);
            let c = cells[i];
            if r == NONE
                || self.weight[c] == 0.0
                || drained.area[i] < self.tuning.channel_sqft
                || h[i] <= h[r as usize]
            {
                continue;
            }
            let r = r as usize;
            let (x, z) = place(c);
            let rock = if self.tuning.varied {
                wavy_hardness(x, h[i], z, &self.bodies[c])
            } else {
                hardness(x, h[i], z, &self.bodies[c])
            };
            let soft = 1.0 / (rock * f64::from(self.local[c]));
            let run = if c % nx != cells[r] % nx && c / nx != cells[r] / nx {
                diagonal
            } else {
                cell
            };
            let f = self.tuning.k * soft * water[i].powf(M) / run;
            h[i] = (h[i] + f * h[r]) / (1.0 + f);
        }
        // Ground undercut slides back, lowest first.
        for &i in &drained.order {
            let i = i as usize;
            let c = cells[i];
            if self.weight[c] == 0.0 {
                continue;
            }
            let most = if self.tuning.varied {
                wetted(self.hold[c], rain[i])
            } else {
                self.hold[c]
            };
            let (side, corner) = (most * cell, most * diagonal);
            let (ci, cj) = ((c % nx) as i64, (c / nx) as i64);
            let mut top = h[i];
            for dj in -1..=1i64 {
                for di in -1..=1i64 {
                    let (a, b) = (ci + di, cj + dj);
                    if (di == 0 && dj == 0) || a < 0 || a >= nx as i64 || b < 0 || b >= nz as i64 {
                        continue;
                    }
                    let m = b as usize * nx + a as usize;
                    let there = if self.basins.label[m] == id {
                        h[self.basins.slot[m] as usize]
                    } else {
                        before[m]
                    };
                    top = top.min(there + if di != 0 && dj != 0 { corner } else { side });
                }
            }
            h[i] = top;
        }
        h
    }

    /// The heights eroded: the tallest ground keeping its height, shallow pits breached, and
    /// what that leaves too steep slid back.
    pub fn finish(mut self) -> Vec<f64> {
        let Grid { nx, nz, cell, .. } = self.grid;
        hold_peak(&mut self.grid.heights, &self.start, &self.weight);
        breach_pits(
            &mut self.grid.heights,
            nx,
            nz,
            cell,
            &self.weight,
            &self.outlets,
            BREACH_FT,
        );
        settle(&mut self.grid.heights, &self.weight, nx, nz, cell, &self.hold);
        self.grid.heights
    }

    /// Creep, in as many smaller steps as keep it stable: each cell moves toward each of its four
    /// neighbours by `creep` over the cell's area, times 1 / (1 - (S / Sc)^2), so slopes near the
    /// slide angle move fast and gentle ones slowly. Outlets and read-only cells stay.
    fn creep_step(&mut self, storm: f64) {
        let Grid { nx, nz, cell, .. } = self.grid;
        let rate = storm * self.tuning.creep / (cell * cell);
        let parts = (rate / (1.0 - NEAREST * NEAREST) / 0.2).ceil().max(1.0) as usize;
        let each = rate / parts as f64;
        let most = NEAREST * NEAREST;
        let sc2: Vec<f64> = self.critical.iter().map(|c| c * cell * cell).collect();
        let creeps = &self.creeps;
        let pull = |d: f64, a: usize, b: usize| {
            let slow = 0.5 * f64::from(creeps[a] + creeps[b]);
            slow * d / (1.0 - most.min(2.0 * d * d / (sc2[a] + sc2[b])))
        };
        let (outlets, weight) = (&self.outlets, &self.weight);
        let h = &mut self.grid.heights;
        let mut next = h.clone();
        let rows = nz.div_ceil(self.workers).max(1);
        for _ in 0..parts {
            let now = &*h;
            std::thread::scope(|scope| {
                for (band, out) in next.chunks_mut(rows * nx).enumerate() {
                    scope.spawn(move || {
                        for (k, slot) in out.iter_mut().enumerate() {
                            let c = band * rows * nx + k;
                            let (i, j) = (c % nx, c / nx);
                            let v = now[c];
                            if i == 0
                                || j == 0
                                || i == nx - 1
                                || j == nz - 1
                                || outlets[c] != 0
                                || weight[c] == 0.0
                            {
                                *slot = v;
                                continue;
                            }
                            *slot = v + each
                                * (pull(now[c - 1] - v, c, c - 1)
                                    + pull(now[c + 1] - v, c, c + 1)
                                    + pull(now[c - nx] - v, c, c - nx)
                                    + pull(now[c + nx] - v, c, c + nx));
                        }
                    });
                }
            });
            h.copy_from_slice(&next);
        }
    }
}

/// The steepest rock of `rock` hardness stands, rise over run, from `hold`, what ground of
/// average rock holds: down toward `SOFT_HOLD_DEG` in soft rock, up toward `HARD_HOLD_DEG` in
/// hard, evenly by the hardness's ratio, then `jitter` degrees steeper.
pub(crate) fn rock_hold(hold: f64, rock: f64, jitter: f64) -> f64 {
    let deg = hold.atan().to_degrees();
    let deg = if rock >= 1.0 {
        let t = (rock.ln() / HARD_ROCK.ln()).min(1.0);
        deg + (HARD_HOLD_DEG - deg).max(0.0) * t
    } else {
        let t = (rock.ln() / SOFT_ROCK.ln()).min(1.0);
        deg - (deg - SOFT_HOLD_DEG).max(0.0) * t
    };
    (deg + jitter).clamp(5.0, HARD_HOLD_DEG).to_radians().tan()
}

/// The steepest ground that holds `hold` stands while rain `rain` times the average soaks it,
/// rise over run: wet ground slides at a lower angle.
pub(crate) fn wetted(hold: f64, rain: f64) -> f64 {
    let t = ((rain - 1.0) / 3.0).clamp(0.0, 1.0);
    let less = (WET_SLIDE_DEG * t).to_radians().tan();
    ((hold - less) / (1.0 + hold * less)).max(0.05)
}

/// The fewest cells worth a thread of their own: threads start anew each step, which takes longer
/// than the work on fewer.
const WORKER_CELLS: usize = 4096;

/// The basins shared out among `workers`, biggest first, each to the one with least so far.
fn batches(basins: &Basins, workers: usize) -> Vec<Vec<u32>> {
    let mut ids: Vec<u32> = (0..basins.cells.len() as u32).collect();
    ids.sort_by_key(|&id| std::cmp::Reverse(basins.cells[id as usize].len()));
    let mut out = vec![Vec::new(); workers];
    let mut load = vec![0usize; workers];
    for id in ids {
        let least = (0..workers).min_by_key(|&w| load[w]).expect("a worker");
        load[least] += basins.cells[id as usize].len();
        out[least].push(id);
    }
    out
}

/// The steepest each cell may stand, rise over run: `HOLD_DEG`, rising from `STEEP_FROM` of the way
/// up from the lowest to the tallest cell `weight` lets change all the way to `top` degrees at it,
/// eased in and out, by where the cell stood before it was cut.
pub fn hold_of(heights: &[f64], weight: Option<&[f64]>, top: f64) -> Vec<f64> {
    hold_between(heights, weight, HOLD_DEG, top)
}

/// As `hold_of`, from `low` degrees rather than `HOLD_DEG`.
pub fn hold_between(heights: &[f64], weight: Option<&[f64]>, low: f64, top: f64) -> Vec<f64> {
    let (mut base, mut peak) = (f64::INFINITY, f64::NEG_INFINITY);
    for (i, &h) in heights.iter().enumerate() {
        if weight.is_none_or(|w| w[i] == 1.0) {
            base = base.min(h);
            peak = peak.max(h);
        }
    }
    let (low, high, flat) = (low.to_radians(), top.to_radians(), top == low);
    if peak.partial_cmp(&base) != Some(std::cmp::Ordering::Greater) || flat {
        return vec![low.tan(); heights.len()];
    }
    heights
        .iter()
        .map(|&h| {
            let t = (((h - base) / (peak - base) - STEEP_FROM) / (1.0 - STEEP_FROM)).clamp(0.0, 1.0);
            (low + (high - low) * t * t * (3.0 - 2.0 * t)).tan()
        })
        .collect()
}

/// Lowers each cell that stands steeper than its `most` (rise over run) over any of its eight
/// neighbours to that, in `order`, lowest first, so ground undercut by a valley slides back.
pub fn slide_step(h: &mut [f64], order: &[usize], w: &[f64], nx: usize, nz: usize, cell: f64, most: &[f64]) {
    for &c in order {
        if w[c] == 0.0 {
            continue;
        }
        let (side, corner) = (most[c] * cell, most[c] * cell * std::f64::consts::SQRT_2);
        let (i, j) = ((c % nx) as i64, (c / nx) as i64);
        let mut top = h[c];
        for dj in -1..=1i64 {
            for di in -1..=1i64 {
                let (a, b) = (i + di, j + dj);
                if (di == 0 && dj == 0) || a < 0 || a >= nx as i64 || b < 0 || b >= nz as i64 {
                    continue;
                }
                let run = if di != 0 && dj != 0 { corner } else { side };
                top = top.min(h[b as usize * nx + a as usize] + run);
            }
        }
        h[c] = top;
    }
}

/// Slides `h` back till no cell stands steeper than its `most`, lowest first, a pass at a time
/// till nothing moves, then eases the slide in by `w`.
pub fn settle(h: &mut [f64], w: &[f64], nx: usize, nz: usize, cell: f64, most: &[f64]) {
    let mut order: Vec<usize> = (0..h.len()).collect();
    order.sort_by(|&a, &b| h[a].total_cmp(&h[b]).then(a.cmp(&b)));
    let start = h.to_vec();
    let mut was = h.to_vec();
    for _ in 0..SETTLES {
        was.copy_from_slice(h);
        slide_step(h, &order, w, nx, nz, cell, most);
        if *h == *was {
            break;
        }
    }
    for i in 0..h.len() {
        if w[i] < 1.0 {
            h[i] = start[i] + w[i] * (h[i] - start[i]);
        }
    }
}

/// Breaches the pits no deeper than `deepest` ft: from each one's lowest cell along the way filling
/// reached it, out through its spill, each cell on the way no lower than the lowest is cut to fall
/// evenly to the first that is, or to an outlet lower. A pit whose way crosses read-only ground,
/// or reaches an outlet no lower, is left.
pub fn breach_pits(h: &mut [f64], nx: usize, nz: usize, cell: f64, w: &[f64], out: &[u8], deepest: f64) {
    for _ in 0..BREACHES {
        let drained = drain(h, nx, nz, cell, out, None);
        let mut cut = 0;
        for pit in pits(h, nx, nz, &drained) {
            if pit.depth > deepest || w[pit.lowest] == 0.0 {
                continue;
            }
            let floor = h[pit.lowest];
            let mut way = Vec::new();
            let to = |c: u32| (c != NONE).then_some(c as usize);
            let mut c = to(drained.from[pit.lowest]);
            while let Some(k) = c {
                if h[k] < floor || w[k] <= 0.0 || out[k] != 0 {
                    break;
                }
                way.push(k);
                c = to(drained.from[k]);
            }
            let Some(end) = c.map(|k| h[k]).filter(|&e| e < floor) else {
                continue;
            };
            let steps = way.len() as f64 + 1.0;
            for (n, &k) in way.iter().enumerate() {
                h[k] = h[k].min(floor + (end - floor) * (n as f64 + 1.0) / steps);
            }
            cut += 1;
        }
        if cut == 0 {
            return;
        }
    }
}

/// Stretches the ground up from the lowest starting cell that may change, so the tallest of them
/// stands as tall as it started, eased in as each cell's weight says.
fn hold_peak(h: &mut [f64], start: &[f64], w: &[f64]) {
    let (mut base, mut peak, mut now) = (f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for i in 0..h.len() {
        if w[i] < 1.0 {
            continue;
        }
        base = base.min(start[i]);
        peak = peak.max(start[i]);
        now = now.max(h[i]);
    }
    let above = |v: f64| v.partial_cmp(&base) == Some(std::cmp::Ordering::Greater);
    if !above(now) || !above(peak) {
        return;
    }
    let scale = (peak - base) / (now - base);
    for i in 0..h.len() {
        if w[i] > 0.0 {
            h[i] += w[i] * (base + (h[i] - base) * scale - h[i]);
        }
    }
}

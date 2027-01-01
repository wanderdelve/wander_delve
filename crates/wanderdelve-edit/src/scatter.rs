//! Filling an area with what its biomes grow, as the old browser editor did
//! (`client/src/model/scatterFill.js`): each biome's `scatters` place their objects uniformly at
//! random, an object to each `spacing` × `spacing` square on average, so clumps and gaps come on
//! their own. A new object's footprint may not overlap one already standing; nothing else keeps
//! them apart. Each scatter's conditions are bands, [min, max] at full density or [min, max,
//! share] at that share of it, and none outside them all:
//!
//! - slope: degrees
//! - aboveFloor: feet over the lowest ground within about `FLOOR_FT`, so each valley has its own
//!   tree line
//! - water: feet from the nearest water, negative under it
//! - edge: feet from where the biome meets another
//! - cliff: feet from ground steeper than the walkable limit
//!
//! Where there's no water, edge or cliff in reach, it's `FAR_FT` away. `subBiomes` gives a share by
//! sub-biome id, full for one not named. Scatters run in their biome's order, big trees first, the
//! first of every biome's, then the second, and so on, so smaller things fill round them. The same
//! area, biomes and seed give the same layout: each 64 ft chunk draws its own numbers, from the
//! seed, the biome, the scatter and where the chunk is. A scatter with `stands` grows each of its
//! sets where that set's own fractal noise, `stands` feet across, is strongest, so the kinds stand
//! together in groves rather than mixed evenly.

use std::collections::{BTreeSet, HashMap};

use serde::Deserialize;
use wanderdelve_ground::CELL_FT;

use crate::noise::{fbm, hash2};
use crate::walking::WALK_DEG;

/// How far round a place its floor, the lowest ground, is looked for.
pub const FLOOR_FT: f64 = 1000.0;
/// How far round the area edges, water and cliffs are looked for.
const MARGIN_FT: f64 = 256.0;
/// How far water, an edge or a cliff is when there's none in reach.
pub const FAR_FT: f64 = 9999.0;
const BUCKET_FT: f64 = 32.0;
const DEFAULT_SCALE: [f64; 2] = [0.85, 1.15];
/// A chunk's side, ft.
pub(crate) const CHUNK_FT: f64 = 64.0;

/// Bands: [min, max] at full density, or [min, max, share].
pub type Bands = Vec<Vec<f64>>;

/// A scatter's conditions, each a list of bands.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Where {
    pub slope: Option<Bands>,
    pub above_floor: Option<Bands>,
    pub water: Option<Bands>,
    pub edge: Option<Bands>,
    pub cliff: Option<Bands>,
}

/// What a biome places when an area's filled, as its definition's `scatters` give it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Scatter {
    /// Variant sets, `<package>:<collection>/<set>`, or `<package>:<id>` for that object's set.
    pub objects: Vec<String>,
    pub spacing: f64,
    pub scale: Option<[f64; 2]>,
    #[serde(default, rename = "where")]
    pub conditions: Where,
    /// A share of full density by sub-biome id.
    #[serde(default)]
    pub sub_biomes: HashMap<String, f64>,
    /// Feet across its stands: each set grows where its own noise is strongest, so like grows with
    /// like, mixing only at the stands' edges. Every set's as likely anywhere if none.
    pub stands: Option<f64>,
}

/// How far a set's noise is rolled up or down where it's picked, so stands' edges mix.
const STAND_MIX: f64 = 0.25;

impl Scatter {
    /// Which of `count` sets grows at (x, z), `roll` from 0 to 1 drawn for it: one picked evenly,
    /// or with stands, the one whose noise there, rolled up or down a little, is strongest.
    fn set_at(&self, count: usize, x: f64, z: f64, salt: i32, roll: f64) -> usize {
        set_in_stands(self.stands, count, x, z, salt, roll)
    }
}

/// Which of `count` sets grows at (x, z), `roll` from 0 to 1 drawn for it: one picked evenly, or
/// with `stands` feet across, the one whose noise there, rolled up or down a little, is strongest.
pub(crate) fn set_in_stands(
    stands: Option<f64>,
    count: usize,
    x: f64,
    z: f64,
    salt: i32,
    roll: f64,
) -> usize {
    let even = ((roll * count as f64) as usize).min(count - 1);
    let Some(across) = stands.filter(|s| *s > 0.0 && count > 1) else {
        return even;
    };
    let mut best = (even, f64::NEG_INFINITY);
    for set in 0..count {
        let seed = salt.wrapping_add((set as i32 + 1).wrapping_mul(0x2545_f491));
        let jitter = (hash2(set as i32, 0, seed ^ (roll * 1e6) as i32) - 0.5) * STAND_MIX;
        let strength = fbm(x, z, seed, across, 2) + jitter;
        if strength > best.1 {
            best = (set, strength);
        }
    }
    best.0
}

impl Scatter {
    /// Its bands for each condition, in order: those it gives, or with no slope or water bands,
    /// dry ground no steeper than the walkable limit.
    fn bands(&self) -> [Option<Bands>; 5] {
        let w = &self.conditions;
        [
            Some(w.slope.clone().unwrap_or_else(|| vec![vec![0.0, WALK_DEG]])),
            w.above_floor.clone(),
            Some(w.water.clone().unwrap_or_else(|| vec![vec![0.0, f64::INFINITY]])),
            w.edge.clone(),
            w.cliff.clone(),
        ]
    }

    /// The share of full density it has on `cell`.
    pub fn share(&self, cell: &Cell) -> f64 {
        let mut share = self.sub_biomes.get(&cell.sub.to_string()).copied().unwrap_or(1.0);
        let values = [cell.slope, cell.above_floor, cell.water, cell.edge, cell.cliff];
        for (bands, value) in self.bands().iter().zip(values) {
            if share == 0.0 {
                return 0.0;
            }
            share *= band_share(bands.as_ref(), value);
        }
        share
    }

    /// The most share of full density it can have anywhere: over 1 where a band or sub-biome
    /// thickens it.
    pub fn peak(&self) -> f64 {
        let mut peak = self.sub_biomes.values().fold(1.0f64, |m, &v| m.max(v));
        for bands in self.bands() {
            let most = bands.map_or(1.0, |b| {
                b.iter()
                    .fold(0.0f64, |m, band| m.max(band.get(2).copied().unwrap_or(1.0)))
            });
            peak *= most;
        }
        peak
    }
}

/// The share of full density `bands` give `value`: the most of those it's in, or 1 with no bands.
pub fn band_share(bands: Option<&Bands>, value: f64) -> f64 {
    let Some(bands) = bands else {
        return 1.0;
    };
    let mut share = 0.0f64;
    for band in bands {
        let (min, max, at) = (band[0], band[1], band.get(2).copied().unwrap_or(1.0));
        if value >= min && value <= max {
            share = share.max(at);
        }
    }
    share
}

/// How many fall in a chunk expecting `mean`, a Poisson count, so the chunks' counts vary as
/// uniformly random places' do, rather than evening out.
fn poisson(mean: f64, roll: &mut impl FnMut() -> f64) -> usize {
    let limit = (-mean).exp();
    let (mut count, mut p) = (0, roll());
    while p > limit {
        count += 1;
        p *= roll();
    }
    count
}

/// Distances in feet, over a grid nx by nz of `CELL_FT` cells, to the nearest cell `from` marks
/// (infinity where none), by two chamfer passes.
fn distances(from: &[bool], nx: usize, nz: usize) -> Vec<f32> {
    let mut d: Vec<f32> = from
        .iter()
        .map(|&v| if v { 0.0 } else { f32::INFINITY })
        .collect();
    let (a, b) = (CELL_FT as f32, (CELL_FT * std::f64::consts::SQRT_2) as f32);
    let relax = |d: &mut Vec<f32>, k: usize, n: usize, w: f32| {
        if d[n] + w < d[k] {
            d[k] = d[n] + w;
        }
    };
    for j in 0..nz {
        for i in 0..nx {
            let k = j * nx + i;
            if i > 0 {
                relax(&mut d, k, k - 1, a);
            }
            if j > 0 {
                relax(&mut d, k, k - nx, a);
                if i > 0 {
                    relax(&mut d, k, k - nx - 1, b);
                }
                if i < nx - 1 {
                    relax(&mut d, k, k - nx + 1, b);
                }
            }
        }
    }
    for j in (0..nz).rev() {
        for i in (0..nx).rev() {
            let k = j * nx + i;
            if i < nx - 1 {
                relax(&mut d, k, k + 1, a);
            }
            if j < nz - 1 {
                relax(&mut d, k, k + nx, a);
                if i < nx - 1 {
                    relax(&mut d, k, k + nx + 1, b);
                }
                if i > 0 {
                    relax(&mut d, k, k + nx - 1, b);
                }
            }
        }
    }
    d
}

/// The smallest of `values` (nx by nz) within `r` places each way of each, as a square.
fn window_min(values: &[f32], nx: usize, nz: usize, r: usize) -> Vec<f32> {
    let mut rows = vec![0.0f32; nx * nz];
    for j in 0..nz {
        for i in 0..nx {
            let m = (i.saturating_sub(r)..=(i + r).min(nx - 1))
                .fold(f32::INFINITY, |m, q| m.min(values[j * nx + q]));
            rows[j * nx + i] = m;
        }
    }
    let mut out = vec![0.0f32; nx * nz];
    for i in 0..nx {
        for j in 0..nz {
            let m = (j.saturating_sub(r)..=(j + r).min(nz - 1))
                .fold(f32::INFINITY, |m, q| m.min(rows[q * nx + i]));
            out[j * nx + i] = m;
        }
    }
    out
}

/// The land a fill reads, each at a cell's middle.
pub trait Land {
    /// The ground's height, or None off the land.
    fn height_at(&self, x: f64, z: f64) -> Option<f64>;
    /// How steep the ground is, degrees.
    fn slope_at(&self, x: f64, z: f64) -> f64;
    /// The biome, by its place in the Land's list, and the sub-biome.
    fn biome_at(&self, x: f64, z: f64) -> (usize, u8);
    /// The water's surface, or None where there's none.
    fn water_at(&self, x: f64, z: f64) -> Option<f64>;
}

/// A cell as a fill reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub biome: usize,
    pub sub: u8,
    pub slope: f64,
    pub height: f64,
    pub above_floor: f64,
    pub water: f64,
    pub edge: f64,
    pub cliff: f64,
}

/// The land round an area, read once: each cell's biome, slope and height, how far it is from
/// water, a biome's edge and a cliff, and the floor round it.
pub struct Grid {
    x0: f64,
    z0: f64,
    nx: usize,
    nz: usize,
    there: Vec<bool>,
    height: Vec<f32>,
    slope: Vec<f32>,
    biome: Vec<(usize, u8)>,
    wet: Vec<bool>,
    to_water: Vec<f32>,
    to_dry: Vec<f32>,
    to_edge: Vec<f32>,
    to_cliff: Vec<f32>,
    fx0: f64,
    fz0: f64,
    fnx: usize,
    floor: Vec<f32>,
}

impl Grid {
    /// The land round `bounds` ([x0, z0, x1, z1]), from `land`.
    pub fn new(land: &impl Land, bounds: [f64; 4]) -> Grid {
        let x0 = ((bounds[0] - MARGIN_FT) / CELL_FT).floor() * CELL_FT;
        let z0 = ((bounds[1] - MARGIN_FT) / CELL_FT).floor() * CELL_FT;
        let nx = ((bounds[2] + MARGIN_FT - x0) / CELL_FT).ceil() as usize;
        let nz = ((bounds[3] + MARGIN_FT - z0) / CELL_FT).ceil() as usize;
        let n = nx * nz;
        let (mut height, mut slope) = (vec![0.0f32; n], vec![0.0f32; n]);
        let (mut there, mut wet, mut steep) = (vec![false; n], vec![false; n], vec![false; n]);
        let mut biome = vec![(0, 0); n];
        for j in 0..nz {
            for i in 0..nx {
                let k = j * nx + i;
                let (x, z) = (x0 + (i as f64 + 0.5) * CELL_FT, z0 + (j as f64 + 0.5) * CELL_FT);
                let Some(h) = land.height_at(x, z) else {
                    continue;
                };
                there[k] = true;
                height[k] = h as f32;
                slope[k] = land.slope_at(x, z) as f32;
                steep[k] = f64::from(slope[k]) > WALK_DEG;
                biome[k] = land.biome_at(x, z);
                wet[k] = land.water_at(x, z).is_some_and(|level| level > h);
            }
        }
        // Where the biome meets another: cells with a neighbour of another biome.
        let mut meets = vec![false; n];
        for j in 0..nz {
            for i in 0..nx {
                let k = j * nx + i;
                if !there[k] {
                    continue;
                }
                let differs = |o: usize| there[o] && biome[o].0 != biome[k].0;
                meets[k] = (i < nx - 1 && differs(k + 1)) || (j < nz - 1 && differs(k + nx));
            }
        }
        let dry: Vec<bool> = (0..n).map(|k| there[k] && !wet[k]).collect();
        // The floor: the lowest ground round each 64 ft chunk's middle, within about FLOOR_FT.
        let fx0 = ((bounds[0] - FLOOR_FT) / CHUNK_FT).floor() * CHUNK_FT;
        let fz0 = ((bounds[1] - FLOOR_FT) / CHUNK_FT).floor() * CHUNK_FT;
        let fnx = ((bounds[2] + FLOOR_FT - fx0) / CHUNK_FT).ceil() as usize;
        let fnz = ((bounds[3] + FLOOR_FT - fz0) / CHUNK_FT).ceil() as usize;
        let mut lows = vec![0.0f32; fnx * fnz];
        for j in 0..fnz {
            for i in 0..fnx {
                let (x, z) = (
                    fx0 + (i as f64 + 0.5) * CHUNK_FT,
                    fz0 + (j as f64 + 0.5) * CHUNK_FT,
                );
                lows[j * fnx + i] = land.height_at(x, z).map_or(f32::INFINITY, |h| h as f32);
            }
        }
        let floor = window_min(&lows, fnx, fnz, (FLOOR_FT / CHUNK_FT).round() as usize);
        Grid {
            x0,
            z0,
            nx,
            nz,
            to_water: distances(&wet, nx, nz),
            to_dry: distances(&dry, nx, nz),
            to_edge: distances(&meets, nx, nz),
            to_cliff: distances(&steep, nx, nz),
            there,
            height,
            slope,
            biome,
            wet,
            fx0,
            fz0,
            fnx,
            floor,
        }
    }

    /// The cell at (x, z), or None off the land.
    pub fn at(&self, x: f64, z: f64) -> Option<Cell> {
        let (i, j) = (
            ((x - self.x0) / CELL_FT).floor(),
            ((z - self.z0) / CELL_FT).floor(),
        );
        if i < 0.0 || j < 0.0 || i >= self.nx as f64 || j >= self.nz as f64 {
            return None;
        }
        let k = j as usize * self.nx + i as usize;
        if !self.there[k] {
            return None;
        }
        let fi = ((x - self.fx0) / CHUNK_FT).floor() as usize;
        let fj = ((z - self.fz0) / CHUNK_FT).floor() as usize;
        let f = self
            .floor
            .get(fj * self.fnx + fi)
            .copied()
            .unwrap_or(f32::INFINITY);
        let h = self.height[k];
        let far = |d: f32| f64::from(d).min(FAR_FT);
        Some(Cell {
            biome: self.biome[k].0,
            sub: self.biome[k].1,
            slope: f64::from(self.slope[k]),
            height: f64::from(h),
            above_floor: if f.is_finite() {
                f64::from(h - f.min(h))
            } else {
                0.0
            },
            water: if self.wet[k] {
                -far(self.to_dry[k])
            } else {
                far(self.to_water[k])
            },
            edge: far(self.to_edge[k]),
            cliff: far(self.to_cliff[k]),
        })
    }
}

/// The area a fill fills.
pub struct Area<'a> {
    /// West, north, east and south, ft.
    pub bounds: [f64; 4],
    pub inside: &'a dyn Fn(f64, f64) -> bool,
    /// The biomes it fills, by place, or None for any.
    pub biomes: Option<Vec<usize>>,
}

/// A biome's scatters, by its place in the Land's list.
pub struct Biome {
    pub id: usize,
    pub scatters: Vec<Scatter>,
}

/// Something a fill places.
#[derive(Clone, Debug, PartialEq)]
pub struct Planned {
    pub kind: String,
    pub at: [f64; 2],
    /// Radians.
    pub yaw: f64,
    pub scale: f64,
}

/// What a fill reads besides the land.
pub struct Fill<'a> {
    pub area: Area<'a>,
    pub grid: &'a Grid,
    pub biomes: &'a [Biome],
    /// The kinds in each variant set a scatter names; none for one that names nothing.
    pub kinds: &'a dyn Fn(&str) -> Vec<String>,
    /// How far a kind's footprint reaches, standing at x and z, at a scale.
    pub reach: &'a dyn Fn(&str, f64, f64, f64) -> f64,
    /// What stands already and stays, which new things keep clear of: where, and its reach.
    pub standing: Vec<([f64; 2], f64)>,
    /// Whether something may stand there: its kind, x, z and scale.
    pub allowed: &'a dyn Fn(&str, f64, f64, f64) -> bool,
    /// Another gives another layout.
    pub seed: i32,
}

/// Something standing: x, z and its reach, ft.
type Standing = (f64, f64, f64);

/// What stands, sorted into buckets `BUCKET_FT` across, to keep new things clear of it.
#[derive(Default)]
struct Buckets {
    buckets: HashMap<(i64, i64), Vec<Standing>>,
    most: f64,
}

impl Buckets {
    fn key(x: f64, z: f64) -> (i64, i64) {
        ((x / BUCKET_FT).floor() as i64, (z / BUCKET_FT).floor() as i64)
    }

    fn add(&mut self, x: f64, z: f64, reach: f64) {
        self.buckets
            .entry(Self::key(x, z))
            .or_default()
            .push((x, z, reach));
        self.most = self.most.max(reach);
    }

    fn clear(&self, x: f64, z: f64, reach: f64) -> bool {
        let r = ((reach + self.most) / BUCKET_FT).ceil() as i64;
        let (bi, bj) = Self::key(x, z);
        for j in bj - r..=bj + r {
            for i in bi - r..=bi + r {
                for &(ox, oz, or) in self.buckets.get(&(i, j)).into_iter().flatten() {
                    if (ox - x).hypot(oz - z) < or + reach {
                        return false;
                    }
                }
            }
        }
        true
    }
}

/// Where to put what an area's biomes grow, saying how far it's got, 0 to 1, as it goes.
pub fn plan(fill: &Fill<'_>, progress: &mut dyn FnMut(f64)) -> Vec<Planned> {
    let mut buckets = Buckets::default();
    for &(at, reach) in &fill.standing {
        buckets.add(at[0], at[1], reach);
    }
    let [x0, z0, x1, z1] = fill.area.bounds;
    let (ci0, cj0) = ((x0 / CHUNK_FT).floor() as i32, (z0 / CHUNK_FT).floor() as i32);
    let (ci1, cj1) = ((x1 / CHUNK_FT).floor() as i32, (z1 / CHUNK_FT).floor() as i32);
    // Which biomes are in the area, by its cells.
    let mut present = BTreeSet::new();
    let mut z = z0 + CELL_FT / 2.0;
    while z < z1 {
        let mut x = x0 + CELL_FT / 2.0;
        while x < x1 {
            if (fill.area.inside)(x, z)
                && let Some(cell) = fill.grid.at(x, z)
                && fill.area.biomes.as_ref().is_none_or(|b| b.contains(&cell.biome))
            {
                present.insert(cell.biome);
            }
            x += CELL_FT * 2.0;
        }
        z += CELL_FT * 2.0;
    }
    let biomes: Vec<&Biome> = present
        .iter()
        .filter_map(|id| fill.biomes.iter().find(|b| b.id == *id))
        .filter(|b| !b.scatters.is_empty())
        .collect();
    let mut out = Vec::new();
    let rounds = biomes.iter().map(|b| b.scatters.len()).max().unwrap_or(0);
    for k in 0..rounds {
        for def in &biomes {
            let Some(scatter) = def.scatters.get(k) else {
                continue;
            };
            let sets: Vec<Vec<String>> = scatter
                .objects
                .iter()
                .map(|o| (fill.kinds)(o))
                .filter(|kinds| !kinds.is_empty())
                .collect();
            if sets.is_empty() || scatter.spacing <= 0.0 {
                continue;
            }
            let [s0, s1] = scatter.scale.unwrap_or(DEFAULT_SCALE);
            let peak = scatter.peak();
            let expected = CHUNK_FT * CHUNK_FT / (scatter.spacing * scatter.spacing) * peak;
            let salt = fill
                .seed
                .wrapping_mul(7919)
                .wrapping_add(def.id as i32 * 131)
                .wrapping_add(k as i32 * 17);
            for cj in cj0..=cj1 {
                progress((k as f64 + f64::from(cj - cj0) / f64::from(cj1 - cj0 + 1)) / rounds as f64);
                for ci in ci0..=ci1 {
                    // Each chunk its own numbers, the same whatever's round it.
                    let mut draw: u32 = 0;
                    let mut roll = || {
                        draw += 1;
                        hash2(ci, cj, salt ^ draw.wrapping_mul(0x9e37_79b1) as i32)
                    };
                    let count = poisson(expected, &mut roll);
                    for _ in 0..count {
                        let (x, z) = (
                            (f64::from(ci) + roll()) * CHUNK_FT,
                            (f64::from(cj) + roll()) * CHUNK_FT,
                        );
                        let (take, pick_set, pick_kind, size, turn) =
                            (roll(), roll(), roll(), roll(), roll());
                        if x < x0 || z < z0 || x > x1 || z > z1 || !(fill.area.inside)(x, z) {
                            continue;
                        }
                        let Some(cell) = fill.grid.at(x, z) else {
                            continue;
                        };
                        if cell.biome != def.id || take * peak >= scatter.share(&cell) {
                            continue;
                        }
                        let kinds = &sets[scatter.set_at(sets.len(), x, z, salt, pick_set)];
                        let kind = &kinds[(pick_kind * kinds.len() as f64) as usize];
                        let scale = s0 + (s1 - s0) * size;
                        let reach = (fill.reach)(kind, x, z, scale);
                        if !buckets.clear(x, z, reach) || !(fill.allowed)(kind, x, z, scale) {
                            continue;
                        }
                        buckets.add(x, z, reach);
                        out.push(Planned {
                            kind: kind.clone(),
                            at: [x, z],
                            yaw: turn * std::f64::consts::TAU,
                            scale,
                        });
                    }
                }
            }
        }
    }
    out
}

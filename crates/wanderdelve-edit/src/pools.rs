//! Small pools scattered over a circle, for swamps and marshes: a port of the old browser editor's
//! `marsh.js` and `poolOps.js`. Each is an uneven round hollow dug a foot or few into the ground,
//! easing out to it at its edge, with water standing a foot under the lowest ground round it. They
//! keep off steep ground, water and each other.
//!
//! A 64 ft square holds one water at one level, so pools that share a square share the lowest of
//! their levels, and one beside other water takes its level where that's no higher than its own. A
//! pool by the sea or by higher water, or with no ground under its level, stays dry.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::f64::consts::TAU;

use wanderdelve_ground::CELL_FT;
use wanderdelve_source::edit::Square;

use crate::draft::{Draft, SEA, cell_at, square_of};
use crate::noise::Mulberry;
use crate::wetting::{Area, Point, Wetting};

pub const COUNT: u32 = 8;
pub const SIZE_FT: f64 = 48.0;
/// A pool under 4 cells across isn't dug deep enough to hold water.
pub const SIZES_FT: std::ops::RangeInclusive<f64> = 32.0..=240.0;
pub const MOST: u32 = 500;
pub const MOST_RADIUS_FT: f64 = 2000.0;

/// How many places are tried for each pool.
const TRIES: u32 = 6;
/// How far apart they keep, as a share of their sizes.
const APART: f64 = 0.3;
/// How steep the ground under one may be, rise over run.
const STEEPEST: f64 = 0.27;
/// How much deeper it's dug, for water standing under its rim.
const DEEPER_FT: f64 = 0.7;
const UNDER_RIM_FT: f64 = 1.0;
const RIM_POINTS: usize = 16;
const OUTLINE_POINTS: usize = 32;

#[derive(Clone, Copy, Debug)]
pub struct Scatter {
    pub at: Point,
    pub radius: f64,
    pub count: u32,
    pub size: f64,
    pub seed: u32,
    /// The kind of water's number, where none beside it says another.
    pub kind: u8,
}

struct Pool {
    at: Point,
    r: f64,
    /// Its edge's waves, each a phase and how far it goes, so it's round but uneven.
    waves: [(f64, f64); 3],
    /// The lowest ground round it, feet.
    low: f64,
    depth: f64,
}

impl Pool {
    /// How far out its edge is at `angle`.
    fn edge(&self, angle: f64) -> f64 {
        let sum: f64 = (2..)
            .zip(self.waves)
            .map(|(n, (phase, size))| size * (f64::from(n) * angle + phase).sin())
            .sum();
        self.r * (1.0 + sum)
    }

    /// Points round it, `out` times as far as its edge and `more` feet past.
    fn round(&self, points: usize, out: f64, more: f64) -> Vec<Point> {
        (0..points)
            .map(|k| {
                let angle = k as f64 / points as f64 * TAU;
                let d = self.edge(angle) * out + more;
                [self.at[0] + angle.cos() * d, self.at[1] + angle.sin() * d]
            })
            .collect()
    }

    /// The level its water stands at, quarter feet.
    fn level(&self) -> i32 {
        ((self.low - UNDER_RIM_FT) * 4.0).round() as i32
    }
}

fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Digs the pools on `draft` and fills them; how many it dug.
pub fn set(draft: &mut Draft, s: &Scatter) -> usize {
    let pools = lay(draft, s);
    let mut heights = Vec::new();
    for p in &pools {
        let reach = p.r * 1.5 + CELL_FT;
        let span = |v: f64| ((v - reach) / CELL_FT).floor() as i64..=((v + reach) / CELL_FT).ceil() as i64;
        for gz in span(p.at[1]) {
            for gx in span(p.at[0]) {
                let Some(ground) = draft.height((gx, gz)).map(|h| f64::from(h) / 4.0) else {
                    continue;
                };
                let (dx, dz) = (gx as f64 * CELL_FT - p.at[0], gz as f64 * CELL_FT - p.at[1]);
                let t = dx.hypot(dz) / p.edge(dz.atan2(dx));
                if t >= 1.0 {
                    continue;
                }
                let pit = p.low - p.depth * (1.0 - t * t);
                let out = smoothstep(0.55, 1.0, t);
                let to = ground.min(pit * (1.0 - out) + ground * out);
                heights.push(((gx, gz), (to * 4.0).round() as i32));
            }
        }
    }
    for (at, h) in heights {
        draft.set_height(at, h);
    }
    fill(draft, &pools, s.kind);
    pools.len()
}

/// Where the pools go, rolled from the seed.
fn lay(draft: &Draft, s: &Scatter) -> Vec<Pool> {
    let mut rand = Mulberry::new(s.seed);
    let mut pools: Vec<Pool> = Vec::new();
    for _ in 0..s.count * TRIES {
        if pools.len() >= s.count as usize {
            break;
        }
        let r = s.size / 2.0 * (0.5 + rand.draw());
        let angle = rand.draw() * TAU;
        let d = rand.draw().sqrt() * (s.radius - r).max(0.0);
        let at = [s.at[0] + angle.cos() * d, s.at[1] + angle.sin() * d];
        let near =
            |p: &Pool| (p.at[0] - at[0]).hypot(p.at[1] - at[1]) < (p.r * 1.2 + r) * (1.0 + APART) + CELL_FT;
        if pools.iter().any(near) {
            continue;
        }
        let waves = [1.0, 2.0, 3.0].map(|n| (rand.draw() * TAU, 0.18 / n * rand.draw()));
        let mut pool = Pool {
            at,
            r,
            waves,
            low: 0.0,
            depth: 0.0,
        };
        let around = pool.round(RIM_POINTS, 1.2, 0.0);
        if draft.wet(cell_at(at)).is_some() || around.iter().any(|&p| draft.wet(cell_at(p)).is_some()) {
            continue;
        }
        let heights = |points: &[Point]| -> Option<(f64, f64)> {
            points
                .iter()
                .try_fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &p| {
                    let h = draft.height_at(p)?;
                    Some((lo.min(h), hi.max(h)))
                })
        };
        let (Some(round), Some(rim)) = (heights(&around), heights(&pool.round(RIM_POINTS, 1.0, 0.0))) else {
            continue;
        };
        if (round.1 - round.0) / (2.4 * r) > STEEPEST {
            continue;
        }
        pool.low = rim.0;
        // Shallow when small.
        pool.depth = (0.6 + 0.12 * r).min(3.0) * (0.8 + 0.4 * rand.draw()) + DEEPER_FT;
        pools.push(pool);
    }
    pools
}

fn fill(draft: &mut Draft, pools: &[Pool], kind: u8) {
    struct Filling {
        outline: Vec<Point>,
        squares: BTreeSet<Square>,
        level: i32,
        kind: Option<u8>,
    }
    let wetting = |outline: &[Point], level: i32, kind: u8, draft: &mut Draft| {
        let w = Wetting {
            area: Area::Ring(outline),
            level: Some(level),
            kind,
            at: None,
            arrows: &[],
            speed: 0.0,
            keep: true,
            yields: false,
        };
        w.set(draft)
    };
    let mut filling: Vec<Filling> = Vec::new();
    'pools: for p in pools {
        let outline = p.round(OUTLINE_POINTS, 1.0, CELL_FT);
        let (mut level, mut kind) = (p.level(), None);
        let under = |c: &(i64, i64)| draft.lowest(*c).is_some_and(|h| h < level);
        let squares: BTreeSet<Square> = Area::Ring(&outline)
            .cells()
            .cells()
            .filter(under)
            .map(|c| square_of(c).0)
            .collect();
        for &square in &squares {
            let had = draft.water(square);
            if had.wet == 0 {
                continue;
            }
            if had.kind == SEA || had.level > level {
                continue 'pools;
            }
            (level, kind) = (had.level, Some(had.kind));
        }
        if !squares.is_empty() {
            filling.push(Filling {
                outline,
                squares,
                level,
                kind,
            });
        }
    }
    // Those sharing a square, joined in groups.
    let mut group: Vec<usize> = (0..filling.len()).collect();
    let mut owner: HashMap<Square, usize> = HashMap::new();
    for (n, f) in filling.iter().enumerate() {
        for &square in &f.squares {
            let first = *owner.entry(square).or_insert(n);
            let (from, to) = (group[n], group[first]);
            for g in &mut group {
                if *g == from {
                    *g = to;
                }
            }
        }
    }
    let mut groups: BTreeMap<usize, Vec<&Filling>> = BTreeMap::new();
    for (f, g) in filling.iter().zip(&group) {
        groups.entry(*g).or_default().push(f);
    }
    for members in groups.values() {
        let level = members.iter().map(|f| f.level).min().expect("a group has a pool");
        let kind = members.iter().find_map(|f| f.kind).unwrap_or(kind);
        for f in members {
            // One it can't fill stays dry.
            let _ = wetting(&f.outline, level, kind, draft);
        }
    }
}

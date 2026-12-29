//! Water and lava in caves. A pool is a Land record naming its cave network, a spot in its air, a
//! level and a liquid. It floods all the air joined to that spot below the level, column by
//! column, and the rock holds it in: a low level makes a pool, a high one a lake, and one over a
//! passage's ceiling fills it, a sump to swim through with no air. Air open to the sky, at a mouth,
//! never floods, so cave water stops there. A pool can carry a flow, a way and a speed, and is
//! drawn moving; an underground river is a chain of pools, each a little lower than the last.

use std::collections::{HashMap, VecDeque};

use serde::Deserialize;

use crate::baking::{AirSpan, Network};

/// The Land records pools are.
pub const KIND: &str = "cave-pools";
const VOXEL_FT: f64 = 4.0;

/// What a pool holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Liquid {
    #[default]
    Water,
    Lava,
}

impl Liquid {
    pub fn name(self) -> &'static str {
        match self {
            Liquid::Water => "water",
            Liquid::Lava => "lava",
        }
    }
}

/// Which way a pool flows, degrees round from +z toward +x, and how fast, feet a second.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
pub struct Flow {
    pub way: f64,
    pub speed: f64,
}

impl Flow {
    /// Its velocity across, x and z, feet a second.
    pub fn velocity(&self) -> [f64; 2] {
        let a = self.way.to_radians();
        [a.sin() * self.speed, a.cos() * self.speed]
    }
}

/// How a glowing pool lights the cave round it: whether it does, its reach and strength scaled
/// from what its size gives, and whether it holds steady rather than shifting.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PoolLight {
    pub on: bool,
    pub reach: f64,
    pub strength: f64,
    pub steady: bool,
}

impl Default for PoolLight {
    fn default() -> PoolLight {
        PoolLight {
            on: true,
            reach: 1.0,
            strength: 1.0,
            steady: false,
        }
    }
}

/// A pool, as its record holds it: its network, a spot in its air it floods from, continent feet,
/// the level it floods to, what it holds, its flow, if it has one, and how it lights the cave, if
/// it glows.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Pool {
    #[serde(default)]
    pub id: String,
    pub net: String,
    pub at: [f64; 3],
    pub level: f64,
    #[serde(default)]
    pub liquid: Liquid,
    #[serde(default)]
    pub flow: Option<Flow>,
    #[serde(default)]
    pub light: PoolLight,
}

/// A flooded span of a column: the air's floor and ceiling, the level its liquid stands at (over
/// the ceiling in a sump), what it is, how it flows, and how it lights the cave. `pool` is its
/// pool's place in the list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wet {
    pub bottom: f64,
    pub ceiling: f64,
    pub level: f64,
    pub liquid: Liquid,
    pub flow: Option<Flow>,
    pub pool: usize,
    pub light: PoolLight,
}

impl Wet {
    /// The liquid's top in this span: its level, or the ceiling it's over.
    pub fn top(&self) -> f64 {
        self.level.min(self.ceiling)
    }

    /// Whether feet at `feet` are in it: between its bottom, a little under to take in the smoothed
    /// floor, and its top.
    pub fn holds(&self, feet: f64) -> bool {
        feet >= self.bottom - VOXEL_FT && feet <= self.top()
    }

    /// Whether it's filled to the ceiling, with no air over it.
    pub fn sump(&self) -> bool {
        self.level >= self.ceiling
    }
}

/// A small waterfall where a moving pool spills into a lower one: a sheet standing on the line
/// between two columns, `width` across, centred on `at`, continent feet, running along `across`, a
/// unit [x, z], from the upper pool's top down to the lower's. `liquid` and `flow` are the upper
/// pool's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fall {
    pub at: [f64; 2],
    pub across: [f64; 2],
    pub width: f64,
    pub top: f64,
    pub bottom: f64,
    pub liquid: Liquid,
    pub flow: Flow,
}

/// How far down the flow a moving pool looks for a lower one to fall into, columns, and the least
/// drop that's a fall.
const FALL_REACH: i64 = 3;
const FALL_FT: f64 = 1.0;

/// A network's flooded air, by its columns, counted from its box's northwest corner, and the falls
/// between its pools.
#[derive(Debug, Clone, Default)]
pub struct Flooded {
    x0: f64,
    z0: f64,
    columns: HashMap<(i64, i64), Vec<Wet>>,
    pub falls: Vec<Fall>,
}

impl Flooded {
    /// The flooded spans at continent feet (x, z), lowest first.
    pub fn at(&self, x: f64, z: f64) -> &[Wet] {
        let ci = ((x - self.x0) / VOXEL_FT).floor() as i64;
        let ck = ((z - self.z0) / VOXEL_FT).floor() as i64;
        self.columns.get(&(ci, ck)).map_or(&[], Vec::as_slice)
    }

    pub fn is_empty(&self) -> bool {
        self.columns.is_empty()
    }

    /// Every flooded column, its northwest corner in continent feet and its spans.
    pub fn columns(&self) -> impl Iterator<Item = ([f64; 2], &[Wet])> {
        self.columns.iter().map(|(&(ci, ck), w)| {
            (
                [self.x0 + ci as f64 * VOXEL_FT, self.z0 + ck as f64 * VOXEL_FT],
                w.as_slice(),
            )
        })
    }
}

/// The span of `spans` a spot at height `y` floods from: the one it's in, or else the nearest
/// whose floor is under it.
fn seed(spans: &[AirSpan], y: f64) -> Option<usize> {
    if let Some(k) = spans
        .iter()
        .position(|s| s.floor as f64 <= y && y <= s.ceiling as f64)
    {
        return Some(k);
    }
    spans
        .iter()
        .enumerate()
        .filter(|(_, s)| s.floor as f64 <= y)
        .max_by_key(|(_, s)| s.floor)
        .map(|(k, _)| k)
}

/// Why `pool` floods nothing of `net`, or None when it floods some.
pub fn refusal(net: &Network, pool: &Pool) -> Option<String> {
    let (ci, ck) = column_of(net, pool.at);
    let spans = net.column(ci, ck);
    let Some(k) = seed(spans, pool.at[1]) else {
        return Some(format!("{} isn't over the cave's air there", pool.id));
    };
    let s = spans[k];
    if s.open {
        return Some(format!("{} is at the cave's mouth, open to the sky", pool.id));
    }
    if pool.level <= s.floor as f64 {
        return Some(format!(
            "{}'s level, {}, is under the floor there, {}",
            pool.id, pool.level, s.floor
        ));
    }
    None
}

fn column_of(net: &Network, at: [f64; 3]) -> (i64, i64) {
    (
        ((at[0] - net.bounds[0] as f64) / VOXEL_FT).floor() as i64,
        ((at[2] - net.bounds[2] as f64) / VOXEL_FT).floor() as i64,
    )
}

/// The air of `net` that `pools` flood. Each floods the spans joined to its spot that have floors
/// under its level, never one open to the sky; a span two pools reach takes the higher level, and
/// the first listed where they're level.
pub fn flood(net: &Network, pools: &[Pool]) -> Flooded {
    let mut out = Flooded {
        x0: net.bounds[0] as f64,
        z0: net.bounds[2] as f64,
        columns: HashMap::new(),
        falls: Vec::new(),
    };
    // The level each flooded span has, and whose: by column and span.
    let mut wet: HashMap<(i64, i64, usize), (f64, usize)> = HashMap::new();
    for (p, pool) in pools.iter().enumerate() {
        if refusal(net, pool).is_some() {
            continue;
        }
        let (ci, ck) = column_of(net, pool.at);
        let first = seed(net.column(ci, ck), pool.at[1]).expect("refusal checked it");
        let level = pool.level;
        let mut queue = VecDeque::from([(ci, ck, first)]);
        let mut seen = std::collections::HashSet::from([(ci, ck, first)]);
        while let Some((i, k, n)) = queue.pop_front() {
            let s = net.column(i, k)[n];
            if wet.get(&(i, k, n)).is_some_and(|&(l, _)| l >= level) {
                continue;
            }
            wet.insert((i, k, n), (level, p));
            let top = (level).min(s.ceiling as f64);
            for (di, dk) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (ni, nk) = (i + di, k + dk);
                for (m, o) in net.column(ni, nk).iter().enumerate() {
                    // Joined below the level: their wet heights overlap.
                    let their_top = level.min(o.ceiling as f64);
                    if o.open
                        || (o.floor as f64) >= level
                        || (o.floor as f64) >= top
                        || (s.floor as f64) >= their_top
                    {
                        continue;
                    }
                    if seen.insert((ni, nk, m)) {
                        queue.push_back((ni, nk, m));
                    }
                }
            }
        }
    }
    for ((i, k, n), (level, p)) in wet {
        let s = net.column(i, k)[n];
        let pool = &pools[p];
        out.columns.entry((i, k)).or_default().push(Wet {
            bottom: s.floor as f64,
            ceiling: s.ceiling as f64,
            level,
            liquid: pool.liquid,
            flow: pool.flow,
            pool: p,
            light: pool.light,
        });
    }
    for spans in out.columns.values_mut() {
        spans.sort_by(|a, b| a.bottom.total_cmp(&b.bottom));
    }
    out.falls = falls(&out);
    out
}

/// The falls of `flooded`: each moving pool's, down its flow along whichever of x and z it runs
/// more along, over the line before the first column of a pool at least FALL_FT lower within
/// FALL_REACH columns.
fn falls(flooded: &Flooded) -> Vec<Fall> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut keys: Vec<_> = flooded.columns.keys().copied().collect();
    keys.sort_unstable();
    for (i, k) in keys {
        for w in &flooded.columns[&(i, k)] {
            let Some(flow) = w.flow else { continue };
            let [vx, vz] = flow.velocity();
            let (si, sk) = if vx.abs() >= vz.abs() {
                (vx.signum() as i64, 0)
            } else {
                (0, vz.signum() as i64)
            };
            for step in 1..=FALL_REACH {
                let (ni, nk) = (i + si * step, k + sk * step);
                let there = flooded.columns.get(&(ni, nk)).map_or(&[][..], Vec::as_slice);
                if there.iter().any(|o| o.pool == w.pool) {
                    continue;
                }
                let lower = there
                    .iter()
                    .filter(|o| {
                        o.top() <= w.top() - FALL_FT
                            && o.top() >= w.bottom - 4.0 * VOXEL_FT * FALL_REACH as f64
                    })
                    .map(|o| o.top())
                    .fold(f64::NEG_INFINITY, f64::max);
                if !lower.is_finite() {
                    continue;
                }
                // On the line between (ni, nk) and the column before it.
                let edge = (ni * 2 - si, nk * 2 - sk);
                if seen.insert((edge, w.pool)) {
                    let (cx, cz) = (
                        flooded.x0 + (ni as f64 + 0.5 - si as f64 * 0.5) * VOXEL_FT,
                        flooded.z0 + (nk as f64 + 0.5 - sk as f64 * 0.5) * VOXEL_FT,
                    );
                    out.push(Fall {
                        at: [cx, cz],
                        across: [sk.abs() as f64, si.abs() as f64],
                        width: VOXEL_FT,
                        top: w.top(),
                        bottom: lower,
                        liquid: w.liquid,
                        flow,
                    });
                }
                break;
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "cave_pools_tests.rs"]
mod tests;

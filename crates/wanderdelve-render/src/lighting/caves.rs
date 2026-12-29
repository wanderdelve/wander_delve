//! Caves as the lights see them, as the old client's `lighting/lighting.js` has them: each 4 ft
//! column's cave air, its ground's height, and whether it opens through the ground; which grid
//! points are air for light to spread through (cave_field.rs); the mouths, where the day
//! shines in, reaching further the wider each is; and the glowing pools, lava, lighting the air
//! over them the same way.

use std::collections::{BTreeSet, HashMap};

use wanderdelve_ground::TILE_FT;

use super::cave_field::{Air, Seed, VOXEL_FT};
use super::channels::CHANNELS;
use super::ground::STORED_SCALE;
use super::records::falloff;
use crate::ground::TileSource;

/// Columns across a tile.
const TILE_COLUMNS: i64 = (TILE_FT / VOXEL_FT) as i64;
/// The day's light into caves at their mouths.
pub const DAYLIGHT_COLOR: &str = "#e6ebf2";
pub const DAYLIGHT_STRENGTH: f64 = 1.0;
/// How far the day reaches into a cave, by how wide its mouth is: MOUTH_REACH times the square
/// root of its area, within these.
const MOUTH_REACH: f64 = 3.0;
const MOUTH_MIN_FT: f64 = 15.0;
const MOUTH_MAX_FT: f64 = 120.0;
/// A lava pool's light: its colour, a lamp's strength, and how far it reaches by its size, as a
/// mouth's does, within these.
pub const LAVA_LIGHT_COLOR: &str = "#ff6a1e";
pub const LAVA_LIGHT_STRENGTH: f64 = 1.0;
const GLOW_MIN_FT: f64 = 10.0;
const GLOW_MAX_FT: f64 = 60.0;

/// A lava column: its column, its surface's height, its pool, and how its pool lights.
type Glowing = ((i64, i64), f64, usize, wanderdelve_ground::cave_pools::PoolLight);

/// A column's cave air, its ground's height, and whether its air opens through the ground.
#[derive(Debug, Clone)]
struct Column {
    spans: Vec<[f64; 2]>,
    ground: f64,
    open: bool,
}

/// Where the day shines into a cave, or a lava pool lights the air over it: from its middle, as far as `radius`, its middle's light
/// reaching as far as its edge's does (`reach`), and spreading from `seeds`, the air at the ground
/// over each of its columns. `first` and `columns` name it.
#[derive(Debug, Clone, PartialEq)]
pub struct Mouth {
    pub at: [f64; 3],
    pub radius: f64,
    pub reach: f64,
    pub seeds: Vec<Seed>,
    pub first: (i64, i64),
    pub columns: usize,
}

/// The caves' columns as they're asked for, kept while the caves stay as they are.
#[derive(Debug, Default)]
pub struct CaveAir {
    /// The source's version of the caves these are of.
    version: u64,
    columns: HashMap<(i64, i64), Column>,
    /// Each tile's open columns.
    mouth_tiles: HashMap<(i64, i64), Vec<(i64, i64)>>,
    /// Each tile's lava columns.
    glow_tiles: HashMap<(i64, i64), Vec<Glowing>>,
    /// The lava lakes out in the open.
    pub lakes: super::lava_lakes::LavaLakes,
}

impl CaveAir {
    /// Forgets the caves as they were once `source`'s have changed.
    fn keep_up(&mut self, source: &dyn TileSource) {
        let version = source.caves_version();
        if self.version != version {
            *self = CaveAir {
                version,
                ..CaveAir::default()
            };
        }
    }

    fn column(&mut self, source: &dyn TileSource, ci: i64, cj: i64) -> &Column {
        self.columns.entry((ci, cj)).or_insert_with(|| {
            let (x, z) = ((ci as f64 + 0.5) * VOXEL_FT, (cj as f64 + 0.5) * VOXEL_FT);
            let spans = source.cave_air(x, z);
            let ground = if spans.is_empty() {
                f64::NEG_INFINITY
            } else {
                source.ground_height(x, z).unwrap_or(f64::NEG_INFINITY)
            };
            let open = spans.iter().any(|s| s[0] < ground && ground < s[1]);
            Column { spans, ground, open }
        })
    }

    /// Whether continent feet (x, y, z) is in a cave's air, under the ground.
    pub fn in_cave(&mut self, source: &dyn TileSource, [x, y, z]: [f64; 3]) -> bool {
        self.keep_up(source);
        if !source.near_caves(x, z) {
            return false;
        }
        let c = self.column(
            source,
            (x / VOXEL_FT).floor() as i64,
            (z / VOXEL_FT).floor() as i64,
        );
        y < c.ground && c.spans.iter().any(|s| s[0] <= y && y <= s[1])
    }

    /// Grid point (ci, cj, c)'s air: cave air under the ground, or at it where the ground opens.
    pub fn air(&mut self, source: &dyn TileSource, ci: i64, cj: i64, c: i64) -> Air {
        let col = self.column(source, ci, cj);
        let y = c as f64 * VOXEL_FT;
        if !col.spans.iter().any(|s| s[0] <= y && y <= s[1]) {
            return Air::Rock;
        }
        if col.open {
            if y > col.ground + VOXEL_FT {
                Air::Rock
            } else if y >= col.ground - VOXEL_FT {
                Air::Open
            } else {
                Air::Cave
            }
        } else if y < col.ground {
            Air::Cave
        } else {
            Air::Rock
        }
    }

    /// The caves' mouths whose middles are within `reach` of (x, z): the open columns touching
    /// each other, corners too, each mouth one.
    pub fn mouths(&mut self, source: &dyn TileSource, x: f64, z: f64, reach: f64) -> Vec<Mouth> {
        self.keep_up(source);
        let side = TILE_COLUMNS as f64 * VOXEL_FT;
        let tile = |v: f64| (v / side).floor() as i64;
        let mut open: BTreeSet<(i64, i64)> = BTreeSet::new();
        for tz in tile(z - reach - side)..=tile(z + reach + side) {
            for tx in tile(x - reach - side)..=tile(x + reach + side) {
                let (cx, cz) = ((tx as f64 + 0.5) * side, (tz as f64 + 0.5) * side);
                if (cx - x).hypot(cz - z) > reach + side || !source.near_caves(cx, cz) {
                    continue;
                }
                if !self.mouth_tiles.contains_key(&(tx, tz)) {
                    let mut found = Vec::new();
                    for n in 0..TILE_COLUMNS * TILE_COLUMNS {
                        let (ci, cj) = (
                            tx * TILE_COLUMNS + n % TILE_COLUMNS,
                            tz * TILE_COLUMNS + n / TILE_COLUMNS,
                        );
                        if self.column(source, ci, cj).open {
                            found.push((ci, cj));
                        }
                    }
                    self.mouth_tiles.insert((tx, tz), found);
                }
                for &c in &self.mouth_tiles[&(tx, tz)] {
                    open.insert(c);
                }
            }
        }
        let mut mouths = Vec::new();
        while let Some(start) = open.pop_first() {
            let mut columns = vec![start];
            let mut n = 0;
            while n < columns.len() {
                let (ci, cj) = columns[n];
                for dj in -1..=1 {
                    for di in -1..=1 {
                        if open.remove(&(ci + di, cj + dj)) {
                            columns.push((ci + di, cj + dj));
                        }
                    }
                }
                n += 1;
            }
            let mut seeds = Vec::new();
            let mut sum = [0.0; 3];
            for &(ci, cj) in &columns {
                let g = self.column(source, ci, cj).ground;
                let c = (g / VOXEL_FT).floor() as i64;
                for k in [c, c - 1] {
                    seeds.push(Seed {
                        at: [ci, cj, k],
                        d: 0.0,
                        dir: [0.0, 1.0, 0.0],
                    });
                }
                sum[0] += (ci as f64 + 0.5) * VOXEL_FT;
                sum[1] += g;
                sum[2] += (cj as f64 + 0.5) * VOXEL_FT;
            }
            let count = columns.len() as f64;
            let middle = sum.map(|v| v / count);
            if (middle[0] - x).hypot(middle[2] - z) >= reach {
                continue;
            }
            let radius =
                (MOUTH_REACH * (count * VOXEL_FT * VOXEL_FT).sqrt()).clamp(MOUTH_MIN_FT, MOUTH_MAX_FT);
            let spread = columns
                .iter()
                .map(|&(ci, cj)| {
                    ((ci as f64 + 0.5) * VOXEL_FT - middle[0]).hypot((cj as f64 + 0.5) * VOXEL_FT - middle[2])
                })
                .fold(f64::NEG_INFINITY, f64::max);
            mouths.push(Mouth {
                at: middle,
                radius,
                reach: radius + spread,
                seeds,
                first: start,
                columns: columns.len(),
            });
        }
        mouths
    }
}

impl CaveAir {
    /// The caves' lava pools whose middles are within `reach` of (x, z), as mouths are found:
    /// the columns of a pool touching each other, corners too, each one glow, spreading from the
    /// air just over its surface; with how each lights. Those switched off give none.
    pub fn glows(
        &mut self,
        source: &dyn TileSource,
        x: f64,
        z: f64,
        reach: f64,
    ) -> Vec<(Mouth, wanderdelve_ground::cave_pools::PoolLight)> {
        use wanderdelve_ground::cave_pools::Liquid;
        self.keep_up(source);
        let side = TILE_COLUMNS as f64 * VOXEL_FT;
        let tile = |v: f64| (v / side).floor() as i64;
        let mut hot: std::collections::BTreeMap<(i64, i64, usize), f64> = Default::default();
        let mut lights = HashMap::new();
        for tz in tile(z - reach - side)..=tile(z + reach + side) {
            for tx in tile(x - reach - side)..=tile(x + reach + side) {
                let (cx, cz) = ((tx as f64 + 0.5) * side, (tz as f64 + 0.5) * side);
                if (cx - x).hypot(cz - z) > reach + side || !source.near_caves(cx, cz) {
                    continue;
                }
                let found = self.glow_tiles.entry((tx, tz)).or_insert_with(|| {
                    let column = |v: f64| (v / VOXEL_FT).floor() as i64;
                    let wet = source.cave_water((tx, tz));
                    wet.into_iter()
                        .filter(|(_, w)| w.liquid == Liquid::Lava && !w.sump() && w.light.on)
                        .map(|(at, w)| ((column(at[0]), column(at[1])), w.top(), w.pool, w.light))
                        .collect()
                });
                for &((ci, cj), top, pool, light) in found.iter() {
                    hot.insert((ci, cj, pool), top);
                    lights.insert(pool, light);
                }
            }
        }
        let mut glows = Vec::new();
        while let Some(((ci, cj, pool), top)) = hot.pop_first() {
            let mut columns = vec![((ci, cj), top)];
            let mut n = 0;
            while n < columns.len() {
                let ((ci, cj), _) = columns[n];
                for dj in -1..=1 {
                    for di in -1..=1 {
                        if let Some(top) = hot.remove(&(ci + di, cj + dj, pool)) {
                            columns.push(((ci + di, cj + dj), top));
                        }
                    }
                }
                n += 1;
            }
            let mut seeds = Vec::new();
            let mut sum = [0.0; 3];
            for &((ci, cj), top) in &columns {
                let c = (top / VOXEL_FT).ceil() as i64;
                for k in [c, c + 1] {
                    seeds.push(Seed {
                        at: [ci, cj, k],
                        d: 0.0,
                        dir: [0.0, -1.0, 0.0],
                    });
                }
                sum[0] += (ci as f64 + 0.5) * VOXEL_FT;
                sum[1] += top;
                sum[2] += (cj as f64 + 0.5) * VOXEL_FT;
            }
            let count = columns.len() as f64;
            let middle = sum.map(|v| v / count);
            if (middle[0] - x).hypot(middle[2] - z) >= reach {
                continue;
            }
            let light = lights[&pool];
            let radius = (MOUTH_REACH * (count * VOXEL_FT * VOXEL_FT).sqrt()).clamp(GLOW_MIN_FT, GLOW_MAX_FT)
                * light.reach;
            let spread = columns
                .iter()
                .map(|&((ci, cj), _)| {
                    ((ci as f64 + 0.5) * VOXEL_FT - middle[0]).hypot((cj as f64 + 0.5) * VOXEL_FT - middle[2])
                })
                .fold(f64::NEG_INFINITY, f64::max);
            let glow = Mouth {
                at: middle,
                radius,
                reach: radius + spread,
                seeds,
                first: (ci, cj),
                columns: columns.len(),
            };
            glows.push((glow, light));
        }
        glows
    }
}

/// The light on cave rock at each of `points` (where it is, and the way it faces), from `shine`,
/// by channel, as the shaders take it: each light as much as reaches it through the air, more where
/// the rock faces the way it came, as the old client's dressCave lights it.
pub fn rock_light(
    points: &[([f32; 3], [f32; 3])],
    shine: &[super::window::CaveShine],
) -> Vec<[f32; CHANNELS]> {
    let mut out = vec![[0.0; CHANNELS]; points.len()];
    if shine.is_empty() {
        return out;
    }
    for (value, (at, normal)) in out.iter_mut().zip(points) {
        let at = at.map(f64::from);
        for s in shine {
            let Some((d, dir)) = s.field.at(at) else {
                continue;
            };
            let amount = falloff(d, s.radius);
            if amount <= 0.0 {
                continue;
            }
            let n = normal.map(f64::from);
            let facing = 0.35 + 0.65 * (n[0] * dir[0] + n[1] * dir[1] + n[2] * dir[2]).max(0.0);
            value[s.channel] += (amount * s.strength * facing / STORED_SCALE) as f32;
        }
    }
    out
}

/// What a thing in a cave is lit by, as an instance carries it to the shaders: the light through
/// the cave's air by channel, and the way it comes from with `w` (a thing out of caves has w 0).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable, PartialEq)]
pub struct CaveLit {
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub way: [f32; 4],
}

impl CaveLit {
    /// The light through the caves' air at `at` from `shine`, its way's w `w`.
    pub fn at(at: [f64; 3], shine: &[super::window::CaveShine], w: f32) -> CaveLit {
        let (value, way) = point_light(at, shine);
        let mut lit = CaveLit {
            way: [way[0], way[1], way[2], w],
            ..CaveLit::default()
        };
        lit.a.copy_from_slice(&value[..4]);
        lit.b.copy_from_slice(&value[4..]);
        lit
    }
}

/// The light in a cave's air at `at` from `shine`, by channel, as the shaders take it, and the
/// way it comes from, each light's way by as much of it as reaches there: what the old client gave
/// an object in a cave.
pub fn point_light(at: [f64; 3], shine: &[super::window::CaveShine]) -> ([f32; CHANNELS], [f32; 3]) {
    let mut value = [0.0; CHANNELS];
    let mut way = [0.0; 3];
    for s in shine {
        let Some((d, dir)) = s.field.at(at) else {
            continue;
        };
        let amount = falloff(d, s.radius) * s.strength / STORED_SCALE;
        if amount <= 0.0 {
            continue;
        }
        value[s.channel] += amount as f32;
        for a in 0..3 {
            way[a] += (amount * dir[a]) as f32;
        }
    }
    (value, way)
}

//! Where clutter grows: by each biome's rules (`schema/biomes.schema.json`). Each rule puts `per`
//! of a kind in each 4 ft square of dry ground, or of the place by the water it names, gathered
//! into patches covering about `patches` of it where it says. Nothing grows on ground too steep to
//! walk.

use std::collections::HashMap;
use std::sync::Arc;

use serde::Deserialize;
use wanderdelve_ground::cave_themes::CaveClutter;
use wanderdelve_ground::{Biomes, CELL_FT, CaveBake, TILE_FT};

use crate::ground::cliffs::{hash2, value_noise};

/// Cells this steep or steeper, in degrees, grow nothing.
pub const STEEP_DEG: f64 = 50.0;
const PATCH_FT: f64 = 60.0;
const SEED: i32 = 0x636c_7574;
/// The sea's water type.
const SEA: u8 = 0;

/// One instance: its kind of object, where it stands, its turn about up, its size, and which way
/// is up for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Clutter {
    pub kind: Arc<str>,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub scale: f64,
    pub normal: [f64; 3],
}

/// What a rule's kind grows as: the kinds of object it's one of, a variant set's or its own, the
/// least and most its size is, and whether it lies along the ground's slope.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub variants: Vec<Arc<str>>,
    pub size: [f64; 2],
    pub lie: bool,
}

/// A cell's water, or the water near a dry cell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Water {
    /// It's in the water.
    pub wet: bool,
    /// The water's level, or the near water's.
    pub level: f64,
    /// The water's type (`WATER_TYPES`), for wet cells.
    pub kind: Option<u8>,
    pub running: bool,
    /// The only water near is the sea, for dry cells.
    pub sea: bool,
}

/// What a cell is, as the rules read it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    /// Its corners' mean height.
    pub height: f64,
    /// In degrees.
    pub slope: f64,
    /// Its terrain, an index into the biomes' terrain names.
    pub biome: usize,
    /// Its water, or the water near, or None.
    pub water: Option<Water>,
}

/// Which side of the waterline a rule grows on: in the water, on its bed; on it, floating; or out
/// of it, on dry ground by it.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Side {
    In,
    On,
    Out,
}

/// The water a rule grows by: which sides of it, still or running or either, the sea or not or
/// either, and how far from the waterline, [least, most] with both ends in, over it positive and
/// under it negative, either end open where it's null.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct WaterDef {
    side: Vec<Side>,
    #[serde(default)]
    running: Option<bool>,
    #[serde(default)]
    sea: Option<bool>,
    #[serde(default)]
    edge: Option<[Option<f64>; 2]>,
}

impl WaterDef {
    /// Whether it grows on `cell`, which has `water`.
    fn takes(&self, cell: &Cell, water: &Water) -> bool {
        let side = if water.wet {
            self.side.iter().any(|s| matches!(s, Side::In | Side::On))
        } else {
            self.side.contains(&Side::Out)
        };
        let sea = if water.wet {
            water.kind == Some(SEA)
        } else {
            water.sea
        };
        let edge = cell.height - water.level;
        side && self.running.is_none_or(|r| r == water.running)
            && self.sea.is_none_or(|s| s == sea)
            && self
                .edge
                .is_none_or(|[least, most]| least.is_none_or(|l| edge >= l) && most.is_none_or(|m| edge <= m))
    }
}

#[derive(Deserialize, Default)]
struct BiomeDef {
    #[serde(default)]
    clutter: Vec<RuleDef>,
    #[serde(rename = "subBiomes", default)]
    sub_biomes: Vec<SubDef>,
}

#[derive(Deserialize)]
struct SubDef {
    clutter: Option<Vec<RuleDef>>,
    #[serde(rename = "clutterAs")]
    clutter_as: Option<usize>,
}

#[derive(Deserialize, Clone)]
struct RuleDef {
    kind: String,
    per: f64,
    #[serde(default)]
    patches: f64,
    #[serde(default)]
    water: Option<WaterDef>,
}

/// A rule: a kind, how many to a 4 ft square, how much of the ground its patches cover (0 for
/// none), the water it grows by (None for dry ground), and the number its rolls are picked by.
#[derive(Debug, Clone, PartialEq)]
struct Rule {
    kind: String,
    per: f64,
    patches: f64,
    water: Option<WaterDef>,
    r: i32,
}

impl Rule {
    /// Whether it grows on `cell`.
    fn takes(&self, cell: &Cell) -> bool {
        match (&self.water, &cell.water) {
            (None, water) => !water.is_some_and(|w| w.wet),
            (Some(_), None) => false,
            (Some(def), Some(water)) => def.takes(cell, water),
        }
    }

    /// Whether it floats on `cell`'s water.
    fn floats(&self, cell: &Cell) -> bool {
        cell.water.is_some_and(|w| w.wet) && self.water.as_ref().is_some_and(|w| w.side.contains(&Side::On))
    }
}

/// The rules each terrain grows, by terrain index.
struct Table {
    rules: Vec<Vec<Rule>>,
}

/// The rules of `biomes`' terrains.
fn table(biomes: &Biomes) -> Arc<Table> {
    biomes.derived("clutter rules", make_table)
}

/// A rule's number, from what it grows and where, so the same rule in two biomes grows the same
/// across where they meet, and another's coming or going leaves it as it was. `n` tells apart
/// rules alike in one list.
fn rule_number(def: &RuleDef, n: usize) -> i32 {
    let key = format!("{}|{:?}|{n}", def.kind, def.water);
    // FNV-1a, kept small, as the rolls multiply it.
    let hash = key.bytes().fold(0x811c_9dc5_u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    });
    (hash % (1 << 20)) as i32
}

fn rules(defs: &[RuleDef]) -> Vec<Rule> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    defs.iter()
        .map(|d| {
            let n = seen.entry(format!("{}|{:?}", d.kind, d.water)).or_default();
            let r = rule_number(d, *n);
            *n += 1;
            Rule {
                kind: d.kind.clone(),
                per: d.per,
                patches: d.patches,
                water: d.water.clone(),
                r,
            }
        })
        .collect()
}

fn make_table(biomes: &Biomes) -> Table {
    let defs: Vec<BiomeDef> = biomes
        .biomes
        .iter()
        .map(|b| serde_json::from_value(b.definition.clone()).unwrap_or_default())
        .collect();
    let numbered = |n: usize| biomes.biomes.iter().position(|b| b.number == n);
    let mut table = Table { rules: Vec::new() };
    for def in &defs {
        for t in 0..=def.sub_biomes.len() {
            // Whose clutter it takes: its own, or its sub-biome's clutterAs biome's, or its biome's.
            let source = match t.checked_sub(1).map(|s| &def.sub_biomes[s]) {
                Some(SubDef {
                    clutter: Some(own), ..
                }) => own,
                Some(SubDef {
                    clutter_as: Some(other),
                    ..
                }) if numbered(*other).is_some() => &defs[numbered(*other).expect("just found")].clutter,
                _ => &def.clutter,
            };
            table.rules.push(rules(source));
        }
    }
    table
}

/// Fractal noise in about [-1, 1], as the old client's `fbm`: `wavelength` in feet, each octave
/// half the last.
pub fn fbm(x: f64, z: f64, seed: i32, wavelength: f64, octaves: u32) -> f64 {
    let (mut sum, mut amp, mut norm, mut scale) = (0.0, 1.0, 0.0, 1.0 / wavelength);
    for o in 0..octaves {
        let s = seed.wrapping_add((o as i32).wrapping_mul(0x9e37_79b9_u32 as i32));
        sum += value_noise(x * scale, z * scale, s) * amp;
        norm += amp;
        amp *= 0.5;
        scale *= 2.0;
    }
    sum / norm
}

/// Which way is up off the ground at (x, z), for what lies along it.
fn ground_normal(height_at: &impl Fn(f64, f64) -> f64, x: f64, z: f64) -> [f64; 3] {
    let dx = height_at(x + 1.0, z) - height_at(x - 1.0, z);
    let dz = height_at(x, z + 1.0) - height_at(x, z - 1.0);
    let length = (dx * dx + 4.0 + dz * dz).sqrt();
    [-dx / length, 2.0 / length, -dz / length]
}

/// Tile (tx, tz)'s clutter. `looks(kind)` gives what a rule's kind grows as, None for one there's
/// nothing of, `cell_at(i, j)` gives cell (i, j), and `height_at(x, z)` the ground's height.
pub fn tile_clutter(
    tx: i64,
    tz: i64,
    biomes: &Biomes,
    looks: &dyn Fn(&str) -> Option<Arc<Look>>,
    cell_at: impl Fn(usize, usize) -> Cell,
    height_at: impl Fn(f64, f64) -> f64,
) -> Vec<Clutter> {
    let table = table(biomes);
    let n = (TILE_FT / CELL_FT) as usize;
    // The rules' counts are for a 4 ft square of ground.
    let per_cell = (CELL_FT / 4.0).powi(2);
    let mut out = Vec::new();
    for j in 0..n {
        for i in 0..n {
            let cell = cell_at(i, j);
            let (gi, gj) = (
                (tx * n as i64 + i as i64) as i32,
                (tz * n as i64 + j as i64) as i32,
            );
            let mut add = |kind: &str, per: f64, patches: f64, r: i32, floats: bool| {
                let Some(look) = looks(kind).filter(|l| !l.variants.is_empty()) else {
                    return;
                };
                let mut per = per * per_cell;
                if patches > 0.0 {
                    let seed = SEED ^ (r + 1).wrapping_mul(0x632b_e5ab);
                    let p = fbm(
                        f64::from(gi) * CELL_FT,
                        f64::from(gj) * CELL_FT,
                        seed,
                        PATCH_FT,
                        2,
                    );
                    per *= ((p - (0.5 - patches)) * 8.0).clamp(0.0, 1.0);
                }
                let roll = |m: i32, q: i32| {
                    hash2(
                        gi,
                        gj,
                        SEED ^ (r * 1024 + m * 32 + q + 1).wrapping_mul(0x2545_f491),
                    )
                };
                let count = per.floor() as i32 + i32::from(roll(0, 0) < per % 1.0);
                for m in 0..count {
                    let x = (f64::from(gi) + roll(m, 1)) * CELL_FT;
                    let z = (f64::from(gj) + roll(m, 2)) * CELL_FT;
                    let variant = (roll(m, 5) * look.variants.len() as f64) as usize;
                    out.push(Clutter {
                        kind: look.variants[variant.min(look.variants.len() - 1)].clone(),
                        x,
                        y: match cell.water {
                            Some(w) if floats => w.level,
                            _ => height_at(x, z),
                        },
                        z,
                        yaw: roll(m, 3) * std::f64::consts::TAU,
                        scale: look.size[0] + (look.size[1] - look.size[0]) * roll(m, 4),
                        normal: if look.lie {
                            ground_normal(&height_at, x, z)
                        } else {
                            [0.0, 1.0, 0.0]
                        },
                    });
                }
            };
            if cell.slope >= STEEP_DEG {
                continue;
            }
            for rule in table.rules.get(cell.biome).into_iter().flatten() {
                if rule.takes(&cell) {
                    add(&rule.kind, rule.per, rule.patches, rule.r, rule.floats(&cell));
                }
            }
        }
    }
    out
}

/// Cave clutter's own seed, so it doesn't grow as the ground's does over it.
const CAVE_SEED: i32 = 0x6361_7665;

/// The floor of `bake` at (x, z) nearest `near` feet up, within 4 ft of it: its height and slope.
fn floor_near(bake: &CaveBake, x: f64, z: f64, near: f64) -> Option<(f64, f64)> {
    bake.floors_at(x, z)
        .into_iter()
        .map(|c| (c.height, c.slope))
        .filter(|(h, _)| (h - near).abs() <= 4.0)
        .min_by(|a, b| (a.0 - near).abs().total_cmp(&(b.0 - near).abs()))
}

/// Tile (tx, tz)'s clutter on the floors of the cave `bake` is, by its theme's `rules`, on every
/// level of it. `looks(kind)` gives what a rule's kind grows as, None for one there's nothing of.
/// Each rule counts as a biome's does, its rolls by where each cell is and which floor of it.
pub fn cave_clutter(
    tx: i64,
    tz: i64,
    rules: &[CaveClutter],
    bake: &CaveBake,
    looks: &dyn Fn(&str) -> Option<Arc<Look>>,
) -> Vec<Clutter> {
    let n = (TILE_FT / CELL_FT) as usize;
    let per_cell = (CELL_FT / 4.0).powi(2);
    let walk = STEEP_DEG.to_radians().tan();
    let mut out = Vec::new();
    let numbered: Vec<(i32, &CaveClutter, Arc<Look>)> = rules
        .iter()
        .enumerate()
        .filter_map(|(k, r)| {
            let look = looks(&r.kind).filter(|l| !l.variants.is_empty())?;
            let key = format!("{}|{k}", r.kind);
            let hash = key.bytes().fold(0x811c_9dc5_u32, |h, b| {
                (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
            });
            Some(((hash % (1 << 20)) as i32, r, look))
        })
        .collect();
    if numbered.is_empty() {
        return out;
    }
    for j in 0..n {
        for i in 0..n {
            let (gi, gj) = (
                (tx * n as i64 + i as i64) as i32,
                (tz * n as i64 + j as i64) as i32,
            );
            let (cx, cz) = ((f64::from(gi) + 0.5) * CELL_FT, (f64::from(gj) + 0.5) * CELL_FT);
            for floor in bake.floors_at(cx, cz) {
                if floor.slope >= walk {
                    continue;
                }
                // Which floor of the column, by its height, so each level rolls its own.
                let level = (floor.height / 8.0).floor() as i32;
                for (r, rule, look) in &numbered {
                    let mut per = rule.per * per_cell;
                    let seed =
                        CAVE_SEED ^ (r + 1).wrapping_mul(0x632b_e5ab) ^ level.wrapping_mul(0x27d4_eb2d);
                    if rule.patches > 0.0 {
                        let p = fbm(cx, cz, seed, PATCH_FT / 2.0, 2);
                        per *= ((p - (0.5 - rule.patches)) * 8.0).clamp(0.0, 1.0);
                    }
                    let roll =
                        |m: i32, q: i32| hash2(gi, gj, seed ^ (m * 32 + q + 1).wrapping_mul(0x2545_f491));
                    let count = per.floor() as i32 + i32::from(roll(0, 0) < per % 1.0);
                    for m in 0..count {
                        let x = (f64::from(gi) + roll(m, 1)) * CELL_FT;
                        let z = (f64::from(gj) + roll(m, 2)) * CELL_FT;
                        let Some((y, slope)) = floor_near(bake, x, z, floor.height) else {
                            continue;
                        };
                        if slope >= walk {
                            continue;
                        }
                        let height = |x: f64, z: f64| floor_near(bake, x, z, y).map_or(y, |f| f.0);
                        let variant = (roll(m, 5) * look.variants.len() as f64) as usize;
                        out.push(Clutter {
                            kind: look.variants[variant.min(look.variants.len() - 1)].clone(),
                            x,
                            y,
                            z,
                            yaw: roll(m, 3) * std::f64::consts::TAU,
                            scale: look.size[0] + (look.size[1] - look.size[0]) * roll(m, 4),
                            normal: if look.lie {
                                ground_normal(&height, x, z)
                            } else {
                                [0.0, 1.0, 0.0]
                            },
                        });
                    }
                }
            }
        }
    }
    out
}

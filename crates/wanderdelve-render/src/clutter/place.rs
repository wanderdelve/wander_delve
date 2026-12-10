//! Where clutter grows, as the old client's `v2/clutter.js` places it: by the water (reeds,
//! pebbles, stones, lilies and water weed) and on dry ground by biome, from each biome's
//! definition (`schema/biomes.schema.json`). Each rule puts `per` of a kind in each 4 ft square of a
//! kind of place, gathered into patches covering about `patches` of it where it says.

use std::collections::HashSet;
use std::sync::Arc;

use serde::Deserialize;
use wanderdelve_ground::{Biomes, CELL_FT, TILE_FT};

use super::{ColorRange, KINDS};
use crate::ground::cliffs::{hash2, value_noise};

/// Cells this steep or steeper, in degrees, grow nothing.
pub const STEEP_DEG: f64 = 50.0;
/// How far over the water, or under it, its edge reaches.
const EDGE_FT: f64 = 1.0;
/// How deep running water's shallows are.
const SHALLOW_FT: f64 = 2.0;
/// How deep water lilies float on.
const LILY_FT: [f64; 2] = [0.5, 6.0];
/// How deep water weed starts.
const WEED_FT: f64 = 1.5;
const PATCH_FT: f64 = 60.0;
const SEED: i32 = 0x636c_7574;
const SEA: u8 = 0;

/// One instance: its kind, where it stands, its turn about up, its size, which way is up for it,
/// and each part's colour (linear RGB 0 to 1 as HSL makes it), None where it's left out.
#[derive(Debug, Clone, PartialEq)]
pub struct Clutter {
    pub kind: &'static str,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub scale: f64,
    pub normal: [f64; 3],
    pub colors: Vec<Option<[f64; 3]>>,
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

/// A rule: a kind, how many to a 4 ft square, how much of the ground its patches cover (0 for
/// none), and the number its rolls are picked by.
#[derive(Debug, Clone, PartialEq)]
struct Rule {
    kind: String,
    per: f64,
    patches: f64,
    r: i32,
}

/// A rule by the water: its kind, place, per, patches, tags and whether it grows.
type WaterRule = (
    &'static str,
    &'static str,
    f64,
    f64,
    &'static [&'static str],
    bool,
);

/// The rules by the water, each its place, the biome tags it's limited to, and whether it's a
/// growing thing, which the barren biomes don't have.
const WATER_RULES: [WaterRule; 10] = [
    ("reeds", "stillEdge", 1.4, 0.6, &[], true),
    ("reeds", "runningEdge", 0.5, 0.35, &[], true),
    ("pebble", "bank", 1.5, 0.0, &[], false),
    ("stone", "bank", 0.35, 0.0, &[], false),
    ("pebble", "shore", 0.4, 0.0, &[], false),
    ("pebble", "runningShallows", 1.0, 0.0, &[], false),
    ("stone", "runningShallows", 0.3, 0.0, &[], false),
    ("lily", "stillSurface", 0.3, 0.45, &[], true),
    ("lily", "stillSurface", 0.5, 0.5, &["swamp"], false),
    ("waterweed", "stillBed", 0.5, 0.4, &[], true),
];

#[derive(Deserialize, Default)]
struct BiomeDef {
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    clutter: BiomeClutter,
    #[serde(rename = "subBiomes", default)]
    sub_biomes: Vec<SubDef>,
}

#[derive(Deserialize)]
struct SubDef {
    clutter: Option<BiomeClutter>,
    #[serde(rename = "clutterAs")]
    clutter_as: Option<usize>,
}

#[derive(Deserialize, Default)]
struct BiomeClutter {
    #[serde(default)]
    ground: Vec<RuleDef>,
    #[serde(default)]
    shore: Vec<RuleDef>,
    #[serde(default)]
    barren: bool,
}

#[derive(Deserialize)]
struct RuleDef {
    kind: String,
    per: f64,
    #[serde(default)]
    patches: f64,
}

/// Each terrain's rules on dry ground and on shores and banks, its biome's tags, and whether its
/// biome's barren; by terrain index.
struct Table {
    ground: Vec<Vec<Rule>>,
    shore: Vec<Vec<Rule>>,
    tags: Vec<Vec<String>>,
    barren: Vec<bool>,
}

/// The rules of `biomes`' terrains.
fn table(biomes: &Biomes) -> Arc<Table> {
    biomes.derived("clutter rules", make_table)
}

fn make_table(biomes: &Biomes) -> Table {
    let defs: Vec<BiomeDef> = biomes
        .biomes
        .iter()
        .map(|b| serde_json::from_value(b.definition.clone()).unwrap_or_default())
        .collect();
    let defs = &defs;
    let count = biomes.biomes.len() as i32;
    let numbered = |n: usize| biomes.biomes.iter().position(|b| b.number == n);
    // A rule's `r` stays as others come and go: from its biome's place, and its terrain's in
    // its biome, which never change.
    let stable = |b: usize, t: usize| {
        if t > 0 {
            count + b as i32 * 16 + t as i32
        } else {
            b as i32
        }
    };
    let rules = |defs: &[RuleDef], offset: i32, b: usize, t: usize| -> Vec<Rule> {
        defs.iter()
            .enumerate()
            .map(|(k, d)| Rule {
                kind: d.kind.clone(),
                per: d.per,
                patches: d.patches,
                r: offset + stable(b, t) * 16 + k as i32,
            })
            .collect()
    };
    let mut table = Table {
        ground: Vec::new(),
        shore: Vec::new(),
        tags: Vec::new(),
        barren: Vec::new(),
    };
    for (b, def) in defs.iter().enumerate() {
        for t in 0..=def.sub_biomes.len() {
            // Whose clutter it takes: its own, or its sub-biome's clutterAs biome's, or its biome's.
            let (source, sb, st) = match t.checked_sub(1).map(|s| &def.sub_biomes[s]) {
                Some(sub) if sub.clutter.is_some() => (sub.clutter.as_ref().unwrap(), b, t),
                Some(SubDef {
                    clutter_as: Some(other),
                    ..
                }) if numbered(*other).is_some() => {
                    let other = numbered(*other).expect("just found");
                    (&defs[other].clutter, other, 0)
                }
                _ => (&def.clutter, b, 0),
            };
            table.ground.push(rules(&source.ground, 64, sb, st));
            table.shore.push(rules(&source.shore, 1024, sb, st));
            table.tags.push(def.tags.clone());
            // The barren biomes' own ground, by name, as the old client checks it.
            table.barren.push(t == 0 && def.clutter.barren);
        }
    }
    table
}

/// The kinds of place a cell is, for rules' places, from its height, slope in degrees and water.
pub fn place_of(height: f64, slope: f64, water: Option<Water>) -> HashSet<&'static str> {
    let mut places = HashSet::new();
    let Some(water) = water else {
        return places;
    };
    if slope >= STEEP_DEG || water.kind == Some(SEA) {
        return places;
    }
    if water.wet {
        let depth = water.level - height;
        if water.running {
            if depth < SHALLOW_FT {
                places.insert("runningShallows");
            }
            if depth < EDGE_FT {
                places.insert("runningEdge");
            }
        } else {
            if depth < EDGE_FT {
                places.insert("stillEdge");
            }
            if depth > LILY_FT[0] && depth < LILY_FT[1] {
                places.insert("stillSurface");
            }
            if depth > WEED_FT {
                places.insert("stillBed");
            }
        }
        return places;
    }
    let over = height - water.level;
    if over > 3.0 {
        return places;
    }
    places.insert(if water.running { "bank" } else { "shore" });
    if over < EDGE_FT && !water.sea {
        places.insert(if water.running { "runningEdge" } else { "stillEdge" });
    }
    places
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

/// A colour picked from `choices` by `roll(0)`, then its hue, saturation and lightness by
/// `roll(1)` to `roll(3)`.
pub(crate) fn color_in(choices: &[ColorRange], roll: impl Fn(i32) -> f64) -> [f64; 3] {
    let pick = ((roll(0) * choices.len() as f64).floor() as usize).min(choices.len() - 1);
    let [hue, sat, light] = choices[pick];
    let lerp = |[a, b]: [f64; 2], t: f64| a + (b - a) * t;
    let (h, s, l) = (lerp(hue, roll(1)), lerp(sat, roll(2)), lerp(light, roll(3)));
    let f = |m: f64| {
        let k = (m + h * 12.0) % 12.0;
        l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    [f(0.0), f(8.0), f(4.0)]
}

/// Which way is up off the ground at (x, z), for what lies along it.
fn ground_normal(height_at: &impl Fn(f64, f64) -> f64, x: f64, z: f64) -> [f64; 3] {
    let dx = height_at(x + 1.0, z) - height_at(x - 1.0, z);
    let dz = height_at(x, z + 1.0) - height_at(x, z - 1.0);
    let length = (dx * dx + 4.0 + dz * dz).sqrt();
    [-dx / length, 2.0 / length, -dz / length]
}

/// Tile (tx, tz)'s clutter. `cell_at(i, j)` gives cell (i, j), and `height_at(x, z)` the ground's
/// height.
pub fn tile_clutter(
    tx: i64,
    tz: i64,
    biomes: &Biomes,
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
            let mut add = |kind: &str, per: f64, patches: f64, r: i32| {
                let Some((name, spec)) = KINDS.get_key_value(kind) else {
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
                    let floats = name == "lily";
                    out.push(Clutter {
                        kind: name.as_str(),
                        x,
                        y: match cell.water {
                            Some(w) if floats => w.level,
                            _ => height_at(x, z),
                        },
                        z,
                        yaw: roll(m, 3) * std::f64::consts::TAU,
                        scale: spec.size[0] + (spec.size[1] - spec.size[0]) * roll(m, 4),
                        normal: if spec.lie {
                            ground_normal(&height_at, x, z)
                        } else {
                            [0.0, 1.0, 0.0]
                        },
                        colors: spec
                            .parts
                            .iter()
                            .enumerate()
                            .map(|(p, part)| {
                                let p = p as i32;
                                let left_out = part.chance.is_some_and(|c| roll(m, 5 + p * 4) >= c);
                                (!left_out).then(|| color_in(&part.colors, |s| roll(m, 6 + p * 4 + s)))
                            })
                            .collect(),
                    });
                }
            };
            let wet = cell.water.is_some_and(|w| w.wet);
            if !wet && cell.slope < STEEP_DEG {
                for rule in table.ground.get(cell.biome).into_iter().flatten() {
                    add(&rule.kind, rule.per, rule.patches, rule.r);
                }
            }
            if cell.water.is_none() {
                continue;
            }
            let places = place_of(cell.height, cell.slope, cell.water);
            for (r, (kind, at, per, patches, tags, grows)) in WATER_RULES.iter().enumerate() {
                let tagged = tags.is_empty()
                    || tags.iter().any(|t| {
                        table
                            .tags
                            .get(cell.biome)
                            .is_some_and(|own| own.contains(&t.to_string()))
                    });
                if !places.contains(at) || !tagged || (*grows && table.barren.get(cell.biome) == Some(&true))
                {
                    continue;
                }
                add(kind, *per, *patches, r as i32);
            }
            if places.contains("shore") || places.contains("bank") {
                for rule in table.shore.get(cell.biome).into_iter().flatten() {
                    add(&rule.kind, rule.per, rule.patches, rule.r);
                }
            }
        }
    }
    out
}

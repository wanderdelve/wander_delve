//! Paint from a tile's features, for ground no one has painted, as the old client works it out
//! where it draws it (`client/src/v2/paintFeatures.js`, `v2/look.js`): each cell takes the look
//! its biome gives ground of its class, by its slope and the water on or near it, with the class's
//! patches. Ground is one of these classes:
//! - bed: under running water, or other water SHORE_FT deep or more, its look by the water's type;
//! - steep: steeper than STEEP_DEG, too steep to walk;
//! - bank: near running water, lower than SHORE_FT over it;
//! - shore: near other water, lower than SHORE_FT over it, and under it where it's shallower
//!   than SHORE_FT, so the shore goes on into the water;
//! - slope: steeper than SLOPE_DEG;
//! - flat: the rest.

use std::collections::HashMap;
use std::sync::Arc;

use serde::Deserialize;
use wanderdelve_ground::paint::{Chunk, LAYERS, POINTS, Paint, WEIGHT_STEPS};
use wanderdelve_ground::{Biomes, CELL_CORNERS, CELL_FT, CHUNK_CELLS, DrawnTile, TILE_CELLS, WATER_TYPES};

use crate::clutter::cells::{near_water, slope_of};
use crate::looks::LOOKS;

const STEEP_DEG: f64 = 50.0;
const SLOPE_DEG: f64 = 22.0;
const SHORE_FT: f64 = 3.0;
/// How patchy a look is, in these steps.
const PATCH_STEPS: f64 = 63.0;

/// A class's looks: its look, its patches' look, and how much of it is patches.
type ClassLooks = (String, String, f64);

#[derive(Deserialize, Default)]
struct BiomeDef {
    #[serde(default)]
    ground: HashMap<String, ClassDef>,
    #[serde(rename = "subBiomes", default)]
    sub_biomes: Vec<SubDef>,
}

#[derive(Deserialize)]
struct SubDef {
    ground: Option<HashMap<String, ClassDef>>,
    #[serde(rename = "groundAs")]
    ground_as: Option<usize>,
}

#[derive(Deserialize, Clone)]
struct ClassDef {
    look: String,
    patch: Option<String>,
    #[serde(default)]
    share: f64,
}

/// Each terrain's classes' looks, by its place among `biomes`' terrains: its own where its
/// sub-biome has some, else those of the biome its groundAs names, else its biome's.
fn terrain_classes(biomes: &Biomes) -> Arc<Vec<HashMap<String, ClassLooks>>> {
    biomes.derived("ground classes", |biomes| {
        let defs: Vec<BiomeDef> = biomes
            .biomes
            .iter()
            .map(|b| serde_json::from_value(b.definition.clone()).unwrap_or_default())
            .collect();
        let classes = |ground: &HashMap<String, ClassDef>| -> HashMap<String, ClassLooks> {
            ground
                .iter()
                .map(|(kind, d)| {
                    let patch = d.patch.clone().unwrap_or_else(|| d.look.clone());
                    (kind.clone(), (d.look.clone(), patch, d.share))
                })
                .collect()
        };
        let numbered = |n: usize| biomes.biomes.iter().position(|b| b.number == n).map(|k| &defs[k]);
        let mut out = Vec::new();
        for def in &defs {
            out.push(classes(&def.ground));
            for sub in &def.sub_biomes {
                out.push(match (&sub.ground, sub.ground_as.and_then(numbered)) {
                    (Some(own), _) => classes(own),
                    (None, Some(other)) => classes(&other.ground),
                    (None, None) => classes(&def.ground),
                });
            }
        }
        out
    })
}

/// The bed under each of WATER_TYPES, as biomes' classes are.
fn bed(kind: u8) -> (&'static str, &'static str, f64) {
    match WATER_TYPES.get(usize::from(kind)).copied() {
        Some("sea") => ("sand", "sand", 0.0),
        Some("pond") => ("silt", "mud", 0.3),
        Some("swamp") => ("mud", "mud", 0.0),
        Some("river") => ("gravel", "sand", 0.3),
        _ => ("silt", "mud", 0.25),
    }
}

/// The water on or near a cell, as the classes read it.
struct Near {
    wet: bool,
    level: f64,
    kind: u8,
    running: bool,
}

/// A cell's class by its slope in degrees, its height, and the water on or near it.
fn class(slope: f64, height: f64, water: Option<&Near>) -> &'static str {
    match water {
        Some(w) if w.wet && !w.running && height > w.level - SHORE_FT => "shore",
        Some(w) if w.wet => "bed",
        _ if slope >= STEEP_DEG => "steep",
        Some(w) if height < w.level + SHORE_FT => {
            if w.running {
                "bank"
            } else {
                "shore"
            }
        }
        _ if slope >= SLOPE_DEG => "slope",
        _ => "flat",
    }
}

/// Each cell's looks, a value a cell in row order: the look its class gives it, its class's
/// patches' look, and how much of it is patches in PATCH_STEPS, 0 where they're the same look.
#[derive(Debug, Clone, PartialEq)]
pub struct CellLooks {
    pub looks: Vec<u16>,
    pub patches: Vec<u16>,
    pub shares: Vec<u8>,
}

/// Each of a tile's cells' looks, from its heights, terrains and water, and the levels of the
/// water near each cell, `near`, and of running water, `runs`, NaN where there's none (as
/// `clutter::cells::near_water` finds them).
pub fn cell_looks(tile: &DrawnTile, near: &[f32], runs: &[f32]) -> CellLooks {
    let terrains = terrain_classes(&tile.biomes);
    let n = TILE_CELLS;
    let mut out = CellLooks {
        looks: vec![0; n * n],
        patches: vec![0; n * n],
        shares: vec![0; n * n],
    };
    for j in 0..n {
        for i in 0..n {
            let k = j * n + i;
            let c = j * CELL_CORNERS + i;
            let h = |c: usize| f64::from(tile.heights[c]);
            let (nw, ne, sw, se) = (h(c), h(c + 1), h(c + CELL_CORNERS), h(c + CELL_CORNERS + 1));
            let own = tile.level.as_ref().map_or(f32::NAN, |l| l[k]);
            let water = if !own.is_nan() {
                let kind = tile.kind.get(k).copied().unwrap_or(0);
                Some(Near {
                    wet: true,
                    level: f64::from(own),
                    kind,
                    running: WATER_TYPES.get(usize::from(kind)) == Some(&"river"),
                })
            } else if !near[k].is_nan() {
                Some(Near {
                    wet: false,
                    level: f64::from(near[k]),
                    kind: 0,
                    running: !runs[k].is_nan(),
                })
            } else {
                None
            };
            let slope = slope_of(nw, ne, sw, se, CELL_FT);
            let kind = class(slope, (nw + ne + sw + se) / 4.0, water.as_ref());
            let (look, patch, share) = if kind == "bed" {
                let (l, p, s) = bed(water.as_ref().map_or(0, |w| w.kind));
                (l.to_string(), p.to_string(), s)
            } else {
                terrains
                    .get(usize::from(tile.terrain[k]))
                    .or(terrains.first())
                    .and_then(|classes| classes.get(kind))
                    .cloned()
                    .unwrap_or_else(|| (String::new(), String::new(), 0.0))
            };
            let first = LOOKS.id(&look).unwrap_or(0);
            let second = LOOKS.id(&patch).unwrap_or(first);
            out.looks[k] = first;
            out.patches[k] = second;
            out.shares[k] = if second == first {
                0
            } else {
                (share * PATCH_STEPS + 0.5).floor() as u8
            };
        }
    }
    out
}

/// A chunk painted from its tile's cells' looks: each point weighs the layers of the cells round
/// it, a layer being a look a cell's class gives it or the patches of one, and the chunk keeps its
/// LAYERS commonest, the commonest look its base and patches over the rest.
pub(super) fn chunk_from_cells(cells: &CellLooks, c: usize) -> Chunk {
    let n = TILE_CELLS;
    let chunks = n / CHUNK_CELLS;
    let (ci, cj) = ((c % chunks) * CHUNK_CELLS, (c / chunks) * CHUNK_CELLS);
    // Each layer by its key, as the old client keys them: `s<look>` or `p<look>:<share>`.
    let mut layers: HashMap<String, (u16, u8)> = HashMap::new();
    let mut shares: Vec<Vec<(String, f64)>> = Vec::with_capacity(POINTS * POINTS);
    let mut totals: Vec<(String, f64)> = Vec::new();
    for j in 0..POINTS {
        for i in 0..POINTS {
            let mut counts: Vec<(String, f64)> = Vec::new();
            let mut add = |key: String, layer: (u16, u8)| {
                layers.insert(key.clone(), layer);
                match counts.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, v)) => *v += 1.0,
                    None => counts.push((key, 1.0)),
                }
            };
            let mut seen = 0.0;
            for b in (cj + j) as i64 - 1..=(cj + j) as i64 {
                for a in (ci + i) as i64 - 1..=(ci + i) as i64 {
                    if a < 0 || b < 0 || a >= n as i64 || b >= n as i64 {
                        continue;
                    }
                    let k = b as usize * n + a as usize;
                    add(format!("s{}", cells.looks[k]), (cells.looks[k], 0));
                    if cells.shares[k] > 0 {
                        add(
                            format!("p{}:{}", cells.patches[k], cells.shares[k]),
                            (cells.patches[k], cells.shares[k]),
                        );
                    }
                    seen += 1.0;
                }
            }
            for (key, v) in &mut counts {
                *v /= seen;
                match totals.iter_mut().find(|(k, _)| k == key) {
                    Some((_, t)) => *t += *v,
                    None => totals.push((key.clone(), *v)),
                }
            }
            shares.push(counts);
        }
    }
    totals.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let ranked: Vec<&String> = totals.iter().map(|(k, _)| k).collect();
    let base = ranked
        .iter()
        .find(|k| k.starts_with('s'))
        .copied()
        .expect("a cell's own look");
    let over: Vec<&String> = ranked
        .iter()
        .filter(|k| **k != base)
        .take(LAYERS - 1)
        .copied()
        .collect();
    let solids: Vec<&String> = std::iter::once(base)
        .chain(over.iter().filter(|k| k.starts_with('s')).copied())
        .collect();
    let kept: Vec<&String> = solids
        .iter()
        .copied()
        .chain(over.iter().filter(|k| k.starts_with('p')).copied())
        .collect();
    if kept.len() == 1 {
        return Chunk {
            looks: vec![layers[base].0],
            weights: None,
            patches: [0; 3],
        };
    }
    let count =
        |counts: &[(String, f64)], key: &str| counts.iter().find(|(k, _)| k == key).map_or(0.0, |(_, v)| *v);
    let step = |v: f64| (v * f64::from(WEIGHT_STEPS) + 0.5).floor() as u8;
    let mut weights = vec![0u8; POINTS * POINTS * 3];
    for (p, counts) in shares.iter().enumerate() {
        // Looks stacked from the top down: each shows its share of what's left under the ones
        // over it.
        let sum: f64 = solids.iter().map(|k| count(counts, k)).sum();
        let mut left = 1.0;
        for l in (1..solids.len()).rev() {
            let f = count(counts, solids[l]) / if sum == 0.0 { 1.0 } else { sum };
            let a = if left > 1e-6 { (f / left).min(1.0) } else { 0.0 };
            weights[p * 3 + l - 1] = step(a);
            left *= 1.0 - a;
        }
        // Patches over them, where the cells round have them.
        for l in solids.len()..kept.len() {
            weights[p * 3 + l - 1] = step(count(counts, kept[l]));
        }
    }
    let looks: Vec<u16> = kept.iter().map(|k| layers[*k].0).collect();
    let mut patches = [0u8; 3];
    for (n, k) in kept.iter().skip(1).take(3).enumerate() {
        patches[n] = layers[*k].1;
    }
    tidy(looks, &weights, patches)
}

/// A chunk with its looks that never show taken out: a look over the base whose weights are all
/// 0.
fn tidy(looks: Vec<u16>, weights: &[u8], patches: [u8; 3]) -> Chunk {
    let keep: Vec<usize> = (1..looks.len().min(4))
        .filter(|&l| weights.iter().skip(l - 1).step_by(3).any(|&w| w > 0))
        .collect();
    if keep.is_empty() {
        return Chunk {
            looks: vec![looks[0]],
            weights: None,
            patches: [0; 3],
        };
    }
    let mut out = vec![0u8; POINTS * POINTS * 3];
    for k in 0..POINTS * POINTS {
        for (n, &l) in keep.iter().enumerate() {
            out[k * 3 + n] = weights[k * 3 + l - 1];
        }
    }
    let mut kept_patches = [0u8; 3];
    for (n, &l) in keep.iter().enumerate() {
        kept_patches[n] = patches[l - 1];
    }
    Chunk {
        looks: std::iter::once(looks[0])
            .chain(keep.iter().map(|&l| looks[l]))
            .collect(),
        weights: Some(out),
        patches: kept_patches,
    }
}

/// A tile's paint from its features, its cells' looks as `cell_looks` gives them.
pub fn feature_paint(tile: &DrawnTile, near: &[f32], runs: &[f32]) -> Paint {
    let cells = cell_looks(tile, near, runs);
    let chunks = (TILE_CELLS / CHUNK_CELLS).pow(2);
    Paint {
        chunks: (0..chunks).map(|c| chunk_from_cells(&cells, c)).collect(),
        maps: HashMap::new(),
    }
}

/// A tile's paint from its features, with the water near its cells read from its neighbours too,
/// `around(di, dj)` giving the tile that far over, or None where there's none: off the tiles is
/// the sea, as clutter has it.
pub fn paint_of<'a>(own: &DrawnTile, around: impl Fn(i64, i64) -> Option<&'a DrawnTile>) -> Paint {
    let n = TILE_CELLS as i64;
    let [near, runs, _] = near_water(own, |i, j| {
        let (di, dj) = (i.div_euclid(n), j.div_euclid(n));
        let k = (j.rem_euclid(n) * n + i.rem_euclid(n)) as usize;
        let level_of = |t: &DrawnTile| {
            let level = t.level.as_ref()?[k];
            (!level.is_nan()).then(|| (level, t.kind.get(k).copied().unwrap_or(0)))
        };
        if (di, dj) == (0, 0) {
            return level_of(own);
        }
        match around(di, dj) {
            Some(t) => level_of(t),
            None => Some((0.0, 0)),
        }
    });
    feature_paint(own, &near, &runs)
}

/// A tile's paint with its chunks no one painted, and their cells' blend maps, its features'.
pub fn with_features(own: &Paint, features: Paint) -> Paint {
    let mut paint = own.clone();
    for (chunk, feature) in paint.chunks.iter_mut().zip(features.chunks) {
        if chunk.looks.is_empty() {
            *chunk = feature;
        }
    }
    paint
}

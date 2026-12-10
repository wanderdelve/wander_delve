//! Paint from a tile's features, for ground no one has painted, as the old client works it out
//! where it draws it (`client/src/v2/paintFeatures.js`, `v2/look.js`): each cell takes the look
//! its biome gives ground of its class, by its slope and the water on or near it, with the class's
//! patches. Ground is one of these classes:
//! - bed: under water, its look by the water's type;
//! - steep: steeper than STEEP_DEG, too steep to walk;
//! - bank: near running water, lower than SHORE_FT over it;
//! - shore: near other water, lower than SHORE_FT over it;
//! - slope: steeper than SLOPE_DEG;
//! - flat: the rest.

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;
use wanderdelve_ground::{CELL_CORNERS, CELL_FT, DrawnTile, TILE_CELLS, WATER_TYPES};

use crate::clutter::cells::slope_of;
use crate::looks::LOOKS;

const STEEP_DEG: f64 = 50.0;
const SLOPE_DEG: f64 = 22.0;
const SHORE_FT: f64 = 3.0;
/// How patchy a look is, in these steps.
const PATCH_STEPS: f64 = 63.0;

/// A class's looks: its look, its patches' look, and how much of it is patches.
type ClassLooks = (String, String, f64);

#[derive(Deserialize)]
struct BiomeFile {
    biomes: Vec<BiomeDef>,
}

#[derive(Deserialize)]
struct BiomeDef {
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

/// Each terrain's classes' looks, by terrain index: its own where its sub-biome has some, else
/// those of the biome its groundAs names, else its biome's.
static TERRAINS: LazyLock<Vec<HashMap<String, ClassLooks>>> = LazyLock::new(|| {
    let file: BiomeFile =
        serde_json::from_str(include_str!("../../../../data/stock/biomes.json")).expect("the stock biomes");
    let classes = |ground: &HashMap<String, ClassDef>| -> HashMap<String, ClassLooks> {
        ground
            .iter()
            .map(|(kind, d)| {
                let patch = d.patch.clone().unwrap_or_else(|| d.look.clone());
                (kind.clone(), (d.look.clone(), patch, d.share))
            })
            .collect()
    };
    let mut out = Vec::new();
    for def in &file.biomes {
        out.push(classes(&def.ground));
        for sub in &def.sub_biomes {
            out.push(match (&sub.ground, sub.ground_as) {
                (Some(own), _) => classes(own),
                (None, Some(other)) => classes(&file.biomes[other].ground),
                (None, None) => classes(&def.ground),
            });
        }
    }
    out
});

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
                let classes = TERRAINS.get(usize::from(tile.terrain[k])).unwrap_or(&TERRAINS[0]);
                classes
                    .get(kind)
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

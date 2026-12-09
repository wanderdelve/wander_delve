//! Compares a converted package with the world it came from, as the game server's own plate reader
//! (`wanderdelve_ground::plate`) reads it, apart from the dump: each tile's own corners, cells'
//! terrain and water, and its trees and objects.

use std::collections::HashMap;
use std::f64::consts::TAU;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde_json::Value;
use wanderdelve_ground::biome_name;
use wanderdelve_ground::plate::{CELL_CORNERS, TILE_CELLS, Tile, read_plate};
use wanderdelve_source::grid::{CELLS, SMALL};
use wanderdelve_source::{Land, Package, Placement};

/// The most differences told of a kind; past it they're only counted.
const TOLD: usize = 5;

/// What the check found for a Land.
#[derive(Debug, Default)]
pub struct Found {
    pub tiles: usize,
    pub corners: usize,
    pub cells: usize,
    pub placements: usize,
    /// Each kind of difference: how many, and the first few.
    pub differences: Vec<(String, usize, Vec<String>)>,
}

impl Found {
    fn differ(&mut self, kind: &str, what: impl FnOnce() -> String) {
        let at = match self.differences.iter().position(|(k, _, _)| k == kind) {
            Some(at) => at,
            None => {
                self.differences.push((kind.to_string(), 0, Vec::new()));
                self.differences.len() - 1
            }
        };
        let (_, count, told) = &mut self.differences[at];
        *count += 1;
        if told.len() < TOLD {
            told.push(what());
        }
    }
}

/// Each terrain's name, as the biomes list names it, by its id times 16 plus sub-biome.
fn terrain_names() -> Result<HashMap<String, u16>> {
    let file: Value = serde_json::from_str(include_str!("../../../data/stock/biomes.json"))?;
    let mut names = HashMap::new();
    let Some(biomes) = file["biomes"].as_array() else {
        bail!("the stock biomes have no list")
    };
    for b in biomes {
        let (Some(id), Some(name)) = (b["id"].as_u64(), b["name"].as_str()) else {
            bail!("a stock biome has no id or name")
        };
        let id = u16::try_from(id)? * 16;
        names.insert(name.to_string(), id);
        for s in b["subBiomes"].as_array().into_iter().flatten() {
            let (Some(sub), Some(sub_name)) = (s["id"].as_u64(), s["name"].as_str()) else {
                bail!("a sub-biome has no id or name")
            };
            names.insert(format!("{name}/{sub_name}"), id + u16::try_from(sub)?);
        }
    }
    Ok(names)
}

/// Checks the package in folder `package` against the world in folder `world`, a Land at a time.
pub fn check(world: &Path, package: &Path) -> Result<Vec<(String, Found)>> {
    let package = Package::read(package)?;
    let names = terrain_names()?;
    let mut out = Vec::new();
    for (key, land) in &package.lands {
        let dir = world.join("places/continents").join(key).join("plates");
        let mut found = Found::default();
        if dir.exists() {
            let mut entries: Vec<_> = fs::read_dir(&dir)?.collect::<std::io::Result<_>>()?;
            entries.sort_by_key(|e| e.file_name());
            for entry in entries {
                let name = entry.file_name().to_string_lossy().to_string();
                let Some((cx, cz)) = name.strip_suffix(".plate").and_then(|n| n.split_once('_')) else {
                    continue;
                };
                let (cx, cz): (i32, i32) = (cx.parse()?, cz.parse()?);
                let tiles = read_plate(&fs::read(entry.path())?, i64::from(cx), i64::from(cz))
                    .map_err(|e| anyhow::anyhow!("{e}"))
                    .with_context(|| format!("{key}/plates/{name}"))?;
                let mut indexes: Vec<_> = tiles.keys().copied().collect();
                indexes.sort_unstable();
                for index in indexes {
                    check_tile(land, &names, (cx, cz), index, &tiles[&index], &mut found);
                }
            }
        }
        let (had, has) = (found.placements, land.placements.len());
        if had != has {
            found.differ("placements", || {
                format!("the plates have {had} trees and objects, the Land {has}")
            });
        }
        out.push((key.clone(), found));
    }
    Ok(out)
}

fn check_tile(
    land: &Land,
    names: &HashMap<String, u16>,
    (cx, cz): (i32, i32),
    index: usize,
    tile: &Tile,
    found: &mut Found,
) {
    found.tiles += 1;
    let Some(chunk) = land.ground.chunk(cx, cz) else {
        found.differ("chunks", || format!("chunk {cx}_{cz} is missing"));
        return;
    };
    let (ti, tj) = (index % 8, index / 8);
    let (gx, gz) = (i64::from(cx) * CELLS as i64, i64::from(cz) * CELLS as i64);
    for j in 0..TILE_CELLS {
        for i in 0..TILE_CELLS {
            let (x, z) = (ti * TILE_CELLS + i, tj * TILE_CELLS + j);
            // Its own corner.
            found.corners += 1;
            let old = (f64::from(tile.heights[j * CELL_CORNERS + i]) * 4.0).round() as i32;
            let new = land.ground.height(gx + x as i64, gz + z as i64);
            if new != Some(old) {
                found.differ("heights", || {
                    format!(
                        "corner {}, {} is {new:?} quarter feet, was {old}",
                        gx + x as i64,
                        gz + z as i64
                    )
                });
            }
            // Its cell.
            found.cells += 1;
            let k = j * TILE_CELLS + i;
            let name = biome_name(tile.biome[k]);
            let terrain = *chunk.terrain.get(z * CELLS + x);
            if names.get(name) != Some(&terrain) {
                found.differ("terrain", || {
                    format!("cell {x}, {z} of {cx}_{cz} is {terrain}, was {name}")
                });
            }
            let water = chunk.water.get((z / 8) * SMALL + x / 8);
            let wet = water.wet >> ((z % 8) * 8 + x % 8) & 1 == 1;
            let level = tile.level.as_ref().map(|l| l[k]).filter(|l| !l.is_nan());
            let same = match level {
                None => !wet,
                Some(l) => {
                    wet && water.kind == tile.kind[k] + 1
                        && water.level == (f64::from(l) * 4.0).round() as i32
                }
            };
            if !same {
                found.differ("water", || {
                    format!(
                        "cell {x}, {z} of {cx}_{cz} is {water:?}, was {level:?} of type {}",
                        tile.kind[k]
                    )
                });
            }
        }
    }
    // Its trees and objects, each as the plate keeps it.
    let x0 = f64::from(cx) * 4096.0 + ti as f64 * 512.0;
    let z0 = f64::from(cz) * 4096.0 + tj as f64 * 512.0;
    let mut new: Vec<&Placement> = land
        .placements
        .chunk(cx, cz)
        .iter()
        .filter(|p| p.x() >= x0 && p.x() < x0 + 512.0 && p.z() >= z0 && p.z() < z0 + 512.0)
        .collect();
    found.placements += tile.placed.len();
    let mut old: Vec<String> = tile.placed.iter().map(old_line).collect();
    let mut new_lines: Vec<String> = new.drain(..).map(new_line).collect();
    old.sort();
    new_lines.sort();
    if old != new_lines {
        let first = old
            .iter()
            .zip(&new_lines)
            .find(|(a, b)| a != b)
            .map(|(a, b)| format!("was {a}, is {b}"));
        found.differ("placements", || {
            format!(
                "tile {index} of {cx}_{cz} had {} placements, has {}: {}",
                old.len(),
                new_lines.len(),
                first.unwrap_or_default()
            )
        });
    }
}

fn old_line(p: &wanderdelve_ground::plate::Placement) -> String {
    let turn = ((p.yaw / TAU * 64.0).round() as i64).rem_euclid(64);
    let settings: Option<Value> = p
        .settings
        .as_deref()
        .map(|s| serde_json::from_str(s).unwrap_or(Value::Null));
    let blocking = p.blocking.map(|b| format!("{b:?}").to_lowercase());
    let height = if p.absolute {
        format!("y{}", p.y)
    } else {
        format!("lift{}", p.y)
    };
    let id = (!p.id.is_empty()).then(|| p.id.clone());
    format!(
        "{} {} {} {turn} {:.6} {} {height} {blocking:?} {id:?} {settings:?}",
        p.kind, p.x, p.z, p.scale, p.hand
    )
}

fn new_line(p: &Placement) -> String {
    let turn = (p.turn / wanderdelve_source::placements::TURN_STEP).round() as i64;
    let settings = p.settings.clone().map(Value::Object);
    let blocking = p.blocking.map(|b| format!("{b:?}").to_lowercase());
    let height = match p.y() {
        Some(y) => format!("y{y}"),
        None => format!("lift{}", p.lift),
    };
    format!(
        "{} {} {} {turn} {:.6} {} {height} {blocking:?} {:?} {settings:?}",
        p.kind,
        p.x(),
        p.z(),
        p.scale,
        p.by_hand,
        p.id
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_the_first_few_differences_and_counts_the_rest() {
        let mut found = Found::default();
        for n in 0..TOLD + 3 {
            found.differ("heights", || format!("corner {n}"));
        }
        found.differ("water", || "cell".to_string());
        assert_eq!(found.differences[0].1, TOLD + 3);
        assert_eq!(found.differences[0].2.len(), TOLD);
        assert_eq!(found.differences[1].0, "water");
    }

    #[test]
    fn names_terrains_by_their_ids() {
        let names = terrain_names().unwrap();
        assert_eq!(names.get(biome_name(0)), Some(&0));
        assert!(names.keys().any(|n| n.contains('/')));
    }

    #[test]
    fn placements_read_the_same_as_the_plates_kept_them() {
        let old = wanderdelve_ground::plate::Placement {
            kind: "oak".into(),
            x: 12.25,
            z: 30.0,
            yaw: TAU / 4.0,
            scale: 1.0,
            hand: true,
            absolute: true,
            y: 40.5,
            id: "objx0001".into(),
            settings: Some(r#"{"label":"x"}"#.into()),
            ..Default::default()
        };
        let mut new = Placement::new("oak", 12.25, 30.0);
        new.at = vec![12.25, 40.5, 30.0];
        new.turn = 90.0;
        new.by_hand = true;
        new.id = Some("objx0001".into());
        new.settings = serde_json::json!({"label":"x"}).as_object().cloned();
        assert_eq!(old_line(&old), new_line(&new));
        new.turn = 95.625;
        assert_ne!(old_line(&old), new_line(&new));
    }
}

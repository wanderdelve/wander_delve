//! A continent's trees and objects, cave networks and mouths, from its dump.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde_json::{Map, Value};
use wanderdelve_source::caves::VOXEL_FT;
use wanderdelve_source::placements::TURN_STEP;
use wanderdelve_source::{Cave, Land, Placement, Span, Voxels};

use crate::ground::Plate;

/// A placement as the dump has it: feet, its turn in 64ths, and its lift or height.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dumped {
    pub kind: String,
    pub x: f64,
    pub z: f64,
    pub turn: u8,
    pub scale: f64,
    pub hand: bool,
    #[serde(default)]
    pub y: Option<f64>,
    #[serde(default)]
    pub lift: Option<f64>,
    #[serde(default)]
    pub blocking: Option<String>,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub settings: Option<Map<String, Value>>,
}

/// A cave network as the dump has it, in feet in the continent: its origin, box, each column's
/// spans as [floor, ceiling, open], and its objects from its origin.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DumpedCave {
    pub origin: [i32; 3],
    #[serde(rename = "box")]
    pub bounds: [i32; 6],
    pub columns: Vec<Vec<[i32; 3]>>,
    pub objects: Vec<Map<String, Value>>,
}

pub fn placement(map: &Map<String, Value>) -> Result<Placement> {
    let d: Dumped = serde_json::from_value(Value::Object(map.clone()))?;
    let at = match d.y {
        Some(y) => vec![d.x, y, d.z],
        None => vec![d.x, d.z],
    };
    let blocking = match d.blocking.as_deref() {
        None => None,
        Some(b) => Some(serde_json::from_value(Value::from(b)).with_context(|| format!("its blocking {b}"))?),
    };
    let p = Placement {
        kind: d.kind,
        at,
        lift: d.lift.unwrap_or(0.0),
        turn: f64::from(d.turn) * TURN_STEP,
        scale: d.scale,
        by_hand: d.hand,
        blocking,
        id: d.id,
        settings: d.settings,
    };
    p.check().map_err(anyhow::Error::msg)?;
    Ok(p)
}

/// Puts the plates' trees and objects in the Land, and each locked mouth's lock on its entrance.
pub fn put_plates(land: &mut Land, plates: &BTreeMap<(i32, i32), Plate>) -> Result<()> {
    for ((cx, cz), plate) in plates {
        for map in &plate.placements {
            let p =
                placement(map).with_context(|| format!("plate {cx}_{cz}: {}", Value::Object(map.clone())))?;
            if p.chunk() != (*cx, *cz) {
                bail!("plate {cx}_{cz} has a placement in chunk {:?}", p.chunk());
            }
            land.placements.add(p).map_err(anyhow::Error::msg)?;
        }
        for m in &plate.mouths {
            let Some(entrance) = land.records.get_mut("cave-entrances", &m.entrance) else {
                bail!(
                    "plate {cx}_{cz} has a mouth of entrance {}, which isn't one",
                    m.entrance
                );
            };
            if entrance.get("net") != Some(&Value::from(m.net.as_str())) {
                bail!(
                    "entrance {}'s mouth is network {}'s, not its own",
                    m.entrance,
                    m.net
                );
            }
            if m.locked {
                entrance.insert("locked".into(), true.into());
            }
        }
    }
    Ok(())
}

/// Puts the continent's dumped cave networks in the Land, each as its record names it.
pub fn put_caves(land: &mut Land, dump: &Path) -> Result<()> {
    let dir = dump.join(&land.key).join("caves");
    let mut found = Vec::new();
    if dir.exists() {
        for entry in fs::read_dir(&dir)? {
            let path = entry?.path();
            let name = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
            let d: DumpedCave = serde_json::from_slice(&fs::read(&path)?)
                .with_context(|| format!("reading {}", path.display()))?;
            let cave = cave(&d).with_context(|| format!("cave network {name}"))?;
            land.caves.insert(&name, cave)?;
            found.push(name);
        }
    }
    let named: Vec<String> = land
        .records
        .of("cave-networks")
        .map(|(id, _)| id.to_string())
        .collect();
    found.sort();
    if found != named {
        bail!("the cave networks with air, {found:?}, aren't the layout's, {named:?}");
    }
    Ok(())
}

fn cave(d: &DumpedCave) -> Result<Cave> {
    let o = d.origin;
    let low = [d.bounds[0] - o[0], d.bounds[1] - o[1], d.bounds[2] - o[2]];
    let high = [d.bounds[3] - o[0], d.bounds[4] - o[1], d.bounds[5] - o[2]];
    let mut voxels = Voxels::empty(o, low, high);
    if voxels.columns.len() != d.columns.len() {
        bail!(
            "its box has {} columns, its dump {}",
            voxels.columns.len(),
            d.columns.len()
        );
    }
    let bottom = d.bounds[1];
    let voxel = |ft: i32| -> Result<u16> {
        if ft % VOXEL_FT != 0 {
            bail!("{ft} ft isn't on the voxel grid");
        }
        Ok(u16::try_from(ft / VOXEL_FT)?)
    };
    for (to, from) in voxels.columns.iter_mut().zip(&d.columns) {
        for &[floor, ceiling, open] in from {
            to.push(Span {
                floor: voxel(floor - bottom)?,
                height: voxel(ceiling - floor)?,
                open: open != 0,
            });
        }
    }
    voxels.check().map_err(anyhow::Error::msg)?;
    let objects = d.objects.iter().map(placement).collect::<Result<_>>()?;
    Ok(Cave { voxels, objects })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn map(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    #[test]
    fn reads_placements_as_they_were_kept() {
        let p = placement(&map(
            json!({"kind":"built:b1","x":10.25,"z":20.0,"turn":16,"scale":1.0,"hand":true,"lift":0.5}),
        ))
        .unwrap();
        assert_eq!(
            (p.at.clone(), p.turn, p.lift, p.by_hand),
            (vec![10.25, 20.0], 90.0, 0.5, true)
        );
        let p = placement(&map(json!({"kind":"oak","x":1.0,"z":2.0,"turn":0,"scale":0.25,"hand":false,"y":30.5,"blocking":"low","id":"objx0001","settings":{"label":"x"}}))).unwrap();
        assert_eq!(p.at, vec![1.0, 30.5, 2.0]);
        assert_eq!(p.id.as_deref(), Some("objx0001"));
        assert!(
            placement(&map(
                json!({"kind":"oak","x":1.1,"z":2.0,"turn":0,"scale":1.0,"hand":false})
            ))
            .is_err()
        );
        assert!(
            placement(&map(
                json!({"kind":"oak","x":1.0,"z":2.0,"turn":0,"scale":1.0,"hand":false,"blocking":"some"})
            ))
            .is_err()
        );
    }

    #[test]
    fn a_cave_keeps_its_air_from_its_origin() {
        let d = DumpedCave {
            origin: [800, 40, 1600],
            bounds: [800, 20, 1600, 808, 60, 1604],
            columns: vec![vec![[20, 32, 0], [40, 60, 1]], vec![]],
            objects: vec![map(
                json!({"kind":"chair","x":2.0,"z":1.0,"turn":0,"scale":1.0,"hand":true,"y":-20.0}),
            )],
        };
        let c = cave(&d).unwrap();
        assert_eq!((c.voxels.low, c.voxels.high), ([0, -20, 0], [8, 20, 4]));
        assert_eq!(
            c.voxels.columns[0],
            vec![
                Span {
                    floor: 0,
                    height: 3,
                    open: false
                },
                Span {
                    floor: 5,
                    height: 5,
                    open: true
                }
            ]
        );
        assert_eq!(c.objects[0].at, vec![2.0, -20.0, 1.0]);
        let mut bad = d;
        bad.columns[0][0][1] = 22;
        assert!(cave(&bad).is_err());
    }
}

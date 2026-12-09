//! A continent's ground from the dump of its plates, a plate a 4,096 ft chunk.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde_json::{Map, Value};
use wanderdelve_source::grid::{Blend, CELLS, CORNERS, Flows, POINTS, Paint, SMALL, Water};
use wanderdelve_source::land::Cells;
use wanderdelve_source::{Chunk, Ground};

/// The sea floor's height where a plate has no tile, quarter feet: -100 ft, as the old game drew it.
pub const SEA_FLOOR: i32 = -400;
/// A plate's tiles a side, and a tile's 64 ft chunks a side.
const TILES: usize = 8;

/// A plate's dump, as `tools/convert-54/dump.mjs` writes it.
#[derive(Debug, Deserialize)]
pub struct Plate {
    pub coords: [i32; 2],
    pub seams: u32,
    pub tiles: Vec<usize>,
    pub heights: Vec<Option<i32>>,
    pub terrain: Vec<u16>,
    pub seeds: Vec<u16>,
    pub paint: Vec<Option<DumpPaint>>,
    pub maps: Vec<(u32, Vec<u16>)>,
    pub water: Vec<Option<(u8, i32, Vec<u8>)>>,
    pub flows: Vec<(u32, Vec<u16>)>,
    pub placements: Vec<Map<String, Value>>,
    pub mouths: Vec<Mouth>,
}

#[derive(Debug, Deserialize)]
pub struct DumpPaint {
    pub looks: Vec<u16>,
    pub patches: Vec<u8>,
    pub weights: Vec<Vec<u8>>,
}

#[derive(Debug, Deserialize)]
pub struct Mouth {
    pub net: String,
    pub entrance: String,
    pub locked: bool,
}

/// What came of a continent's ground: how many corners the plates' tiles and plates disagreed on,
/// the far edge giving way to the tile or plate past it.
#[derive(Debug, Default, PartialEq)]
pub struct Seams {
    pub in_plates: u32,
    pub between_plates: u32,
}

/// The plates of continent `land` in `dump`, by chunk.
pub fn read_plates(dump: &Path, land: &str) -> Result<BTreeMap<(i32, i32), Plate>> {
    let dir = dump.join(land).join("plates");
    let mut plates = BTreeMap::new();
    if !dir.exists() {
        return Ok(plates);
    }
    for entry in fs::read_dir(&dir)? {
        let path = entry?.path();
        let bytes = fs::read(&path)?;
        let plate: Plate =
            serde_json::from_slice(&bytes).with_context(|| format!("reading {}", path.display()))?;
        check(&plate).with_context(|| format!("{}", path.display()))?;
        plates.insert((plate.coords[0], plate.coords[1]), plate);
    }
    Ok(plates)
}

fn check(p: &Plate) -> Result<()> {
    let sizes = [
        ("heights", p.heights.len(), CORNERS * CORNERS),
        ("terrain", p.terrain.len(), CELLS * CELLS),
        ("seeds", p.seeds.len(), SMALL * SMALL),
        ("paint", p.paint.len(), SMALL * SMALL),
        ("water", p.water.len(), SMALL * SMALL),
    ];
    for (name, has, wants) in sizes {
        if has != wants {
            bail!("its {name} has {has}, not {wants}");
        }
    }
    Ok(())
}

/// The ground the plates make: the corners plates share given to the plate past the edge where it
/// has a tile there, missing tiles as sea floor under the sea, and each chunk put in whole.
pub fn ground(plates: &mut BTreeMap<(i32, i32), Plate>) -> Result<(Ground, Seams)> {
    let mut seams = Seams {
        in_plates: plates.values().map(|p| p.seams).sum(),
        between_plates: 0,
    };
    let keys: Vec<(i32, i32)> = plates.keys().copied().collect();
    let last = CELLS;
    for &(cx, cz) in &keys {
        for (dx, dz) in [(1, 0), (0, 1), (1, 1)] {
            let Some(next) = plates.get(&(cx + dx, cz + dz)) else {
                continue;
            };
            // This plate's corners on the edge, and the next one's same corners.
            let pairs: Vec<(usize, usize)> = match (dx, dz) {
                (1, 0) => (0..=last).map(|j| (j * CORNERS + last, j * CORNERS)).collect(),
                (0, 1) => (0..=last).map(|i| (last * CORNERS + i, i)).collect(),
                _ => vec![(last * CORNERS + last, 0)],
            };
            let theirs: Vec<Option<i32>> = pairs.iter().map(|&(_, n)| next.heights[n]).collect();
            let plate = plates.get_mut(&(cx, cz)).expect("a plate that's there");
            let mut chosen = Vec::with_capacity(pairs.len());
            for (&(ours, _), their) in pairs.iter().zip(theirs) {
                let had = plate.heights[ours];
                if let (Some(a), Some(b)) = (had, their)
                    && a != b
                {
                    seams.between_plates += 1;
                }
                let value = their.or(had);
                plate.heights[ours] = value;
                chosen.push(value);
            }
            let next = plates.get_mut(&(cx + dx, cz + dz)).expect("a plate that's there");
            for (&(_, n), value) in pairs.iter().zip(chosen) {
                next.heights[n] = value;
            }
        }
    }
    let mut ground = Ground::default();
    for (&(cx, cz), plate) in plates.iter() {
        ground.insert(cx, cz, chunk(plate).with_context(|| format!("plate {cx}_{cz}"))?);
    }
    Ok((ground, seams))
}

/// A plate's chunk.
fn chunk(p: &Plate) -> Result<Chunk> {
    let has_tile = |small: usize| {
        let (i, j) = (small % SMALL, small / SMALL);
        p.tiles.contains(&((j / TILES) * TILES + i / TILES))
    };
    let heights = p.heights.iter().map(|h| h.unwrap_or(SEA_FLOOR)).collect();
    let mut paint = Vec::with_capacity(SMALL * SMALL);
    for (n, d) in p.paint.iter().enumerate() {
        paint.push(match d {
            None => Paint::none(),
            Some(d) => paint_of(d).with_context(|| format!("paint chunk {n}"))?,
        });
    }
    let water = (0..SMALL * SMALL)
        .map(|n| match &p.water[n] {
            Some((kind, level, wet)) => Water {
                kind: *kind,
                level: *level,
                wet: wet
                    .iter()
                    .enumerate()
                    .fold(0, |w, (k, &b)| w | (u64::from(b & 1) << k)),
            },
            None if has_tile(n) => Water::default(),
            None => Water {
                kind: 1,
                level: 0,
                wet: u64::MAX,
            },
        })
        .collect();
    let mut blends = BTreeMap::new();
    for (cell, spots) in &p.maps {
        let spots: Blend = spots
            .as_slice()
            .try_into()
            .context("a blend map hasn't 16 spots")?;
        blends.insert(*cell, spots);
    }
    let mut flows = BTreeMap::new();
    for (at, codes) in &p.flows {
        let codes: Flows = codes.as_slice().try_into().context("a flow hasn't 64 cells")?;
        flows.insert(*at, codes);
    }
    Ok(Chunk {
        heights: Cells::Many(heights),
        terrain: Cells::Many(p.terrain.clone()),
        paint: Cells::Many(paint),
        blends,
        seeds: Cells::Many(p.seeds.clone()),
        water: Cells::Many(water),
        flows,
    })
}

fn paint_of(d: &DumpPaint) -> Result<Paint> {
    if d.looks.is_empty() || d.looks.len() > 4 || d.patches.len() != 3 || d.weights.len() != 3 {
        bail!(
            "{} looks, {} patches and {} weights",
            d.looks.len(),
            d.patches.len(),
            d.weights.len()
        );
    }
    let mut paint = Paint::none();
    paint.looks[..d.looks.len()].copy_from_slice(&d.looks);
    paint.patches.copy_from_slice(&d.patches);
    for (to, from) in paint.weights.iter_mut().zip(&d.weights) {
        if from.len() != POINTS * POINTS {
            bail!("a look has {} weights", from.len());
        }
        to.copy_from_slice(from);
    }
    Ok(paint)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plate(cx: i32, cz: i32, height: i32, tiles: Vec<usize>) -> Plate {
        Plate {
            coords: [cx, cz],
            seams: 0,
            heights: vec![Some(height); CORNERS * CORNERS],
            tiles,
            terrain: vec![0; CELLS * CELLS],
            seeds: vec![0; SMALL * SMALL],
            paint: (0..SMALL * SMALL).map(|_| None).collect(),
            maps: Vec::new(),
            water: vec![None; SMALL * SMALL],
            flows: Vec::new(),
            placements: Vec::new(),
            mouths: Vec::new(),
        }
    }

    #[test]
    fn the_plate_past_an_edge_keeps_its_corners() {
        let mut plates = BTreeMap::new();
        plates.insert((0, 0), plate(0, 0, 40, (0..64).collect()));
        plates.insert((1, 0), plate(1, 0, 44, (0..64).collect()));
        let (ground, seams) = ground(&mut plates).unwrap();
        assert_eq!(seams.between_plates, CORNERS as u32);
        assert_eq!(ground.height(512, 7), Some(44));
        assert_eq!(ground.height(511, 7), Some(40));
    }

    #[test]
    fn a_missing_tile_is_sea_floor_under_the_sea() {
        let mut plates = BTreeMap::new();
        let mut p = plate(0, 0, 40, vec![0]);
        for (k, h) in p.heights.iter_mut().enumerate() {
            if k % CORNERS > 64 || k / CORNERS > 64 {
                *h = None;
            }
        }
        p.water[0] = Some((3, 8, vec![1; 64]));
        p.paint[0] = Some(DumpPaint {
            looks: vec![7, 9],
            patches: vec![5, 0, 0],
            weights: vec![vec![15; 81], vec![0; 81], vec![0; 81]],
        });
        p.maps.push((3, vec![1; 16]));
        p.flows.push((0, vec![65; 64]));
        plates.insert((0, 0), p);
        let (ground, _) = ground(&mut plates).unwrap();
        assert_eq!(ground.height(64, 64), Some(40));
        assert_eq!(ground.height(65, 64), Some(SEA_FLOOR));
        let c = ground.chunk(0, 0).unwrap();
        assert_eq!(
            *c.water.get(0),
            Water {
                kind: 3,
                level: 8,
                wet: u64::MAX
            }
        );
        assert_eq!(*c.water.get(1), Water::default());
        assert_eq!(
            *c.water.get(8),
            Water {
                kind: 1,
                level: 0,
                wet: u64::MAX
            }
        );
        assert_eq!(c.paint.get(0).looks, [7, 9, Paint::NONE, Paint::NONE]);
        assert_eq!(c.paint.get(0).weights[0][80], 15);
        assert_eq!(*c.paint.get(1), Paint::none());
        assert_eq!(c.blends[&3], [1; 16]);
        assert_eq!(c.flows[&0], [65; 64]);
    }

    #[test]
    fn refuses_a_plate_of_the_wrong_size() {
        let mut p = plate(0, 0, 0, vec![]);
        p.terrain.pop();
        assert!(format!("{:#}", check(&p).unwrap_err()).contains("terrain"));
        let bad = DumpPaint {
            looks: vec![],
            patches: vec![0; 3],
            weights: vec![vec![0; 81]; 3],
        };
        assert!(paint_of(&bad).is_err());
    }
}

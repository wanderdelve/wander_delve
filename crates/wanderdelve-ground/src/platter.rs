//! Platter files: the renditions of the tiles and plates in one platter, 64 × 64 tiles and 8 × 8
//! plates, 32,768 ft a side, so a continent's ground can be drawn from afar in a few reads.
//!
//!   places/continents/<continent>/platters/<px>_<pz>.platter
//!
//! A rendition is a thing's ground an eighth of its size across: heights at the 9 × 9 corners of
//! its 8 × 8 parts (a tile's chunks, a plate's tiles), and each part's highest point. A tile's
//! rendition keeps its parts' water and steepness too, for the map. Its parts' looks are skipped
//! till drawing needs them. A port of the old client's `v2/platter.js` reader.
//!
//! A World package keeps no platters: its renditions are made from its tiles as the ground loads
//! (tile_rendition and plate_rendition), as the old builder made them.

use std::collections::HashMap;
use std::sync::Arc;

use crate::bail;
use crate::digits::read_digits;
use crate::error::{Error, Result};
use crate::faces::{face_slope, splits_down};
use crate::plate::{CELL_CORNERS, CELL_FT, PLATE_TILES, TILE_CELLS, Tile, heights_line};

/// Plates and tiles a platter's side.
pub const PLATTER_PLATES: i64 = 8;
pub const PLATTER_TILES: i64 = PLATTER_PLATES * PLATE_TILES;
/// A rendition's corners a side, and its parts.
pub const RENDITION_CORNERS: usize = 9;
pub const PARTS: usize = 64;
/// The versions read.
const READS: [u32; 4] = [5, 6, 7, 8];
/// A water level's offset, in quarter feet, and the mark of a dry part.
const WATER_OFFSET: i64 = 32_768;
const DRY: &[u8] = b"~~~";
/// A part's steep share is in 63rds.
pub const STEEP_STEPS: u8 = 63;

/// A tile's or plate's ground from afar.
#[derive(Clone, Debug, PartialEq)]
pub struct Rendition {
    /// The 9 × 9 corners' heights, feet, row by row.
    pub heights: Vec<f32>,
    /// Each of its 64 parts' highest point, feet, row by row; None in platters from before parts
    /// kept them.
    pub peak: Option<Vec<f32>>,
    /// A tile's 64 parts' water levels, feet, None where a part's dry; None for a tile with no
    /// water line.
    pub water: Option<Vec<Option<f32>>>,
    /// A tile's 64 parts' shares of cells too steep to climb, in 63rds; None for a tile with no
    /// steep line.
    pub steep: Option<Vec<u8>>,
}

/// A platter's renditions, by their index in it, row by row.
#[derive(Clone, Debug, Default)]
pub struct Platter {
    pub tiles: HashMap<usize, Rendition>,
    pub plates: HashMap<usize, Rendition>,
}

/// A continent's platters, each by where it is.
pub type Platters = Vec<((i64, i64), Arc<Platter>)>;

/// The platter tile (tx, tz) is in, and its index there.
pub fn platter_of(tx: i64, tz: i64) -> ((i64, i64), usize) {
    let (px, pz) = (tx.div_euclid(PLATTER_TILES), tz.div_euclid(PLATTER_TILES));
    let index = tz.rem_euclid(PLATTER_TILES) * PLATTER_TILES + tx.rem_euclid(PLATTER_TILES);
    ((px, pz), index as usize)
}

/// The platter plate (px, pz) is in, and its index there.
pub fn platter_of_plate(px: i64, pz: i64) -> ((i64, i64), usize) {
    let (qx, qz) = (px.div_euclid(PLATTER_PLATES), pz.div_euclid(PLATTER_PLATES));
    let index = pz.rem_euclid(PLATTER_PLATES) * PLATTER_PLATES + px.rem_euclid(PLATTER_PLATES);
    ((qx, qz), index as usize)
}

/// Reads a platter file.
pub fn read_platter(data: &[u8]) -> Result<Platter> {
    let text = std::str::from_utf8(data).map_err(|e| Error::new(e.to_string()))?;
    let mut lines = text.lines();
    let head: Vec<&str> = lines.next().unwrap_or("").split(' ').collect();
    if head.first() != Some(&"platter") {
        bail!("not a platter file");
    }
    let version: u32 = head.get(1).and_then(|v| v.parse().ok()).unwrap_or(0);
    if !READS.contains(&version) {
        bail!("unsupported platter version {version}");
    }
    let mut platter = Platter::default();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let mut words = line.splitn(3, ' ');
        let tag = words.next().unwrap_or("");
        let index: usize = match words.next().map(str::parse) {
            Some(Ok(index)) => index,
            _ => bail!("a platter line with no index: {:?}", &line[..line.len().min(20)]),
        };
        let at = tag.len() + 1 + index.to_string().len() + 1;
        let bytes = line.as_bytes();
        match tag {
            "t" | "p" => {
                // Its hash, 16 hex digits, then its corners.
                let q = heights_line(bytes, at + 17, RENDITION_CORNERS * RENDITION_CORNERS)?;
                let rendition = Rendition {
                    heights: q.iter().map(|&v| v as f32 / 4.0).collect(),
                    peak: None,
                    water: None,
                    steep: None,
                };
                let into = if tag == "t" {
                    &mut platter.tiles
                } else {
                    &mut platter.plates
                };
                into.insert(index, rendition);
            }
            "tk" | "pk" => {
                let q = heights_line(bytes, at, PARTS)?;
                let into = if tag == "tk" {
                    &mut platter.tiles
                } else {
                    &mut platter.plates
                };
                match into.get_mut(&index) {
                    Some(rendition) => rendition.peak = Some(q.iter().map(|&v| v as f32 / 4.0).collect()),
                    None => bail!("a {tag} line before its rendition, {index}"),
                }
            }
            "tw" => {
                let mut levels = Vec::with_capacity(PARTS);
                for k in 0..PARTS {
                    let p = at + k * 3;
                    if bytes.get(p..p + 3) == Some(DRY) {
                        levels.push(None);
                    } else {
                        let q = read_digits(bytes, p, 3)?;
                        levels.push(Some((q - WATER_OFFSET) as f32 / 4.0));
                    }
                }
                match platter.tiles.get_mut(&index) {
                    Some(rendition) => rendition.water = Some(levels),
                    None => bail!("a tw line before its rendition, {index}"),
                }
            }
            "ts" => {
                let shares = (0..PARTS)
                    .map(|k| read_digits(bytes, at + k, 1).map(|v| v as u8))
                    .collect::<Result<Vec<u8>>>()?;
                match platter.tiles.get_mut(&index) {
                    Some(rendition) => rendition.steep = Some(shares),
                    None => bail!("a ts line before its rendition, {index}"),
                }
            }
            "tl" | "tb" | "pl" | "pb" => {}
            _ => bail!("unknown platter line {tag:?}"),
        }
    }
    Ok(platter)
}

/// A height in quarter feet, as a platter keeps it.
fn quarters(feet: f64) -> f32 {
    ((feet * 4.0 + 0.5).floor().clamp(-32768.0, 32767.0) / 4.0) as f32
}

/// How steep a cell's triangles are, rise over run, past which it can't be climbed.
fn steep_slope() -> f64 {
    50f64.to_radians().tan()
}

/// A tile's rendition, as the old builder made it (v2/regrid.js and v2/rendition.js): its corners
/// every 8 cells, each of its 64 parts' highest point, water level and steep share.
pub fn tile_rendition(tile: &Tile) -> Rendition {
    let step = TILE_CELLS / (RENDITION_CORNERS - 1);
    let side = CELL_CORNERS;
    let mut heights = Vec::with_capacity(RENDITION_CORNERS * RENDITION_CORNERS);
    for j in 0..RENDITION_CORNERS {
        for i in 0..RENDITION_CORNERS {
            heights.push(quarters(f64::from(tile.heights[j * step * side + i * step])));
        }
    }
    // A corner on a part's edge is in the parts either side.
    let mut peak = vec![f32::NEG_INFINITY; PARTS];
    let parts = RENDITION_CORNERS - 1;
    for j in 0..side {
        for i in 0..side {
            let h = tile.heights[j * side + i];
            let rows = [(j / step).min(parts - 1), j.div_ceil(step).max(1) - 1];
            let columns = [(i / step).min(parts - 1), i.div_ceil(step).max(1) - 1];
            for b in rows {
                for a in columns {
                    let k = b * parts + a;
                    peak[k] = peak[k].max(h);
                }
            }
        }
    }
    let peak = peak.into_iter().map(|h| quarters(f64::from(h))).collect();
    let water = tile.level.as_ref().and_then(|level| {
        let mut out: Option<Vec<Option<f32>>> = None;
        for k in 0..PARTS {
            let (a, b) = (k % parts, k / parts);
            let (mut sum, mut wet) = (0.0f64, 0usize);
            for j in b * step..(b + 1) * step {
                for i in a * step..(a + 1) * step {
                    let l = level[j * TILE_CELLS + i];
                    if !l.is_nan() {
                        sum += f64::from(l);
                        wet += 1;
                    }
                }
            }
            // A part is wet where a quarter of its cells are.
            if wet * 4 < step * step {
                continue;
            }
            let q = ((sum / wet as f64 * 4.0 + 0.5).floor()).clamp(-32768.0, 32767.0);
            out.get_or_insert_with(|| vec![None; PARTS])[k] = Some((q / 4.0) as f32);
        }
        out
    });
    let (slope, mut counts, mut any) = (steep_slope(), vec![0u32; PARTS], false);
    for j in 0..TILE_CELLS {
        for i in 0..TILE_CELLS {
            let c = j * side + i;
            let [nw, ne, sw, se] = [
                tile.heights[c],
                tile.heights[c + 1],
                tile.heights[c + side],
                tile.heights[c + side + 1],
            ]
            .map(f64::from);
            let down = splits_down(i as i64, j as i64);
            let (f0, f1) = if down {
                ((0.75, 0.25), (0.25, 0.75))
            } else {
                ((0.25, 0.25), (0.75, 0.75))
            };
            let steep = [f0, f1]
                .iter()
                .all(|&(u, v)| face_slope(nw, ne, sw, se, u, v, CELL_FT, down) >= slope);
            if steep {
                counts[(j / step) * parts + i / step] += 1;
                any = true;
            }
        }
    }
    let cells = (step * step) as f64;
    let steep = any.then(|| {
        counts
            .iter()
            .map(|&n| ((n as f64 * f64::from(STEEP_STEPS) / cells) + 0.5).floor() as u8)
            .collect()
    });
    Rendition {
        heights,
        peak: Some(peak),
        water,
        steep,
    }
}

/// A plate's rendition from its tiles' (v2/rendition.js plateRendition): `tile_at(i, j)` gives
/// that of its tile i east and j south, or None. A corner's height is the mean of the tiles' that
/// meet there, or the sea floor where none do; a part's highest point is its tile's highest. None
/// for a plate with no tiles.
pub fn plate_rendition<'a>(tile_at: impl Fn(usize, usize) -> Option<&'a Rendition>) -> Option<Rendition> {
    let side = PLATE_TILES as usize;
    let tiles: Vec<Option<&Rendition>> = (0..side * side).map(|k| tile_at(k % side, k / side)).collect();
    if tiles.iter().all(Option::is_none) {
        return None;
    }
    let tile_parts = RENDITION_CORNERS - 1;
    let mut heights = Vec::with_capacity(RENDITION_CORNERS * RENDITION_CORNERS);
    for j in 0..RENDITION_CORNERS as i64 {
        for i in 0..RENDITION_CORNERS as i64 {
            let (mut sum, mut n) = (0.0f64, 0);
            for (a, b) in [(i - 1, j - 1), (i, j - 1), (i - 1, j), (i, j)] {
                if a < 0 || b < 0 || a >= side as i64 || b >= side as i64 {
                    continue;
                }
                let Some(tile) = tiles[b as usize * side + a as usize] else {
                    continue;
                };
                let (u, v) = ((i - a) as usize * tile_parts, (j - b) as usize * tile_parts);
                sum += f64::from(tile.heights[v * RENDITION_CORNERS + u]);
                n += 1;
            }
            heights.push(quarters(if n > 0 { sum / n as f64 } else { SEA_FLOOR_FT }));
        }
    }
    let peak = tiles
        .iter()
        .map(|t| {
            t.and_then(|t| t.peak.as_ref()).map_or(SEA_FLOOR_FT as f32, |p| {
                p.iter().copied().fold(f32::NEG_INFINITY, f32::max)
            })
        })
        .map(|h| quarters(f64::from(h)))
        .collect();
    Some(Rendition {
        heights,
        peak: Some(peak),
        water: None,
        steep: None,
    })
}

/// The sea floor, where a plate has no tile.
const SEA_FLOOR_FT: f64 = -100.0;

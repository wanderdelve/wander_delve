//! Platter files: the renditions of the tiles and plates in one platter, 64 × 64 tiles and 8 × 8
//! plates, 32,768 ft a side, so a continent's ground can be drawn from afar in a few reads.
//!
//!   places/continents/<continent>/platters/<px>_<pz>.platter
//!
//! A rendition is a thing's ground an eighth of its size across: heights at the 9 × 9 corners of
//! its 8 × 8 parts (a tile's chunks, a plate's tiles), and each part's highest point. Drawing reads
//! those; a platter's other lines (each part's looks, water and steepness) are skipped till it
//! needs them. A port of the old client's `v2/platter.js` reader.

use std::collections::HashMap;
use std::sync::Arc;

use crate::bail;
use crate::error::{Error, Result};
use crate::plate::{PLATE_TILES, heights_line};

/// Plates and tiles a platter's side.
pub const PLATTER_PLATES: i64 = 8;
pub const PLATTER_TILES: i64 = PLATTER_PLATES * PLATE_TILES;
/// A rendition's corners a side, and its parts.
pub const RENDITION_CORNERS: usize = 9;
pub const PARTS: usize = 64;
/// The versions read.
const READS: [u32; 4] = [5, 6, 7, 8];

/// A tile's or plate's ground from afar.
#[derive(Clone, Debug, PartialEq)]
pub struct Rendition {
    /// The 9 × 9 corners' heights, feet, row by row.
    pub heights: Vec<f32>,
    /// Each of its 64 parts' highest point, feet, row by row; None in platters from before parts
    /// kept them.
    pub peak: Option<Vec<f32>>,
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
            "tw" | "tl" | "ts" | "tb" | "pl" | "pb" => {}
            _ => bail!("unknown platter line {tag:?}"),
        }
    }
    Ok(platter)
}

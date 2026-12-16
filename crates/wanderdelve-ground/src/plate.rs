//! Plate files (.agents/formats.md, client/src/v2/plate.js): each tile's corner heights, cells'
//! biomes, water, roads, placements (placements.rs) and cave mouths. Cuts and how water runs (`v` lines) aren't
//! read: nothing here needs them.

use crate::mouths::Mouth;
pub use crate::placements::Placement;
use std::collections::{HashMap, HashSet};

pub const CELL_FT: f64 = 8.0;
pub const TILE_CELLS: usize = 64;
pub const CELL_CORNERS: usize = TILE_CELLS + 1;
pub const CHUNK_CELLS: usize = 8;
pub const TILE_FT: f64 = TILE_CELLS as f64 * CELL_FT; // 512
pub const PLATE_TILES: i64 = 8;
pub const PLATE_FT: f64 = TILE_FT * PLATE_TILES as f64; // 4,096

// a water line's wet cells, 6 a digit

/// One tile of a plate.
#[derive(Debug, Default)]
pub struct Tile {
    /// CELL_CORNERS × CELL_CORNERS corners, row by row, feet.
    pub heights: Vec<f32>,
    /// TILE_CELLS × TILE_CELLS cells' terrains, as their codes: the biome's number times
    /// BIOME_TERRAINS plus its sub-biome.
    pub biome: Vec<u16>,
    /// The water's surface over each cell, NaN where it's dry; None for no water.
    pub level: Option<Vec<f32>>,
    /// Each cell's water type, an index into WATER_TYPES.
    pub kind: Vec<u8>,
    /// How each cell's water runs, (x, z) ft/s, two to a cell; None where all of it's still.
    pub flow: Option<Vec<f32>>,
    /// Each cell's road kind, 0 for none; None for no roads.
    pub road: Option<Vec<u8>>,
    /// The cave mouths reaching it.
    pub mouths: Vec<Mouth>,
    /// Its pieces inside them, (4 ft square's index)*2 + half.
    pub holes: HashSet<i64>,
    /// Its cells they reach, drawn in pieces, j*TILE_CELLS + i.
    pub cut: HashSet<i64>,
    /// The heights their points put pieces' corners at, by 4 ft point, (TILE_PIECES+1) a side.
    pub rim: HashMap<i64, f64>,
    /// The trees and objects placed in it.
    pub placed: Vec<Placement>,
    /// Its paint, None for none.
    pub paint: Option<crate::paint::Paint>,
}

impl Tile {
    /// The height at cell corner (i, j).
    pub fn corner(&self, i: usize, j: usize) -> f64 {
        self.heights[j * CELL_CORNERS + i] as f64
    }
}

/// How many ways round a flow's kept, and its speed's steps, ft/s (`v2/water.js`).
const FLOW_WAYS: i64 = 64;
const FLOW_STEP: f32 = 0.25;

/// The fastest water's kept running, ft/s.
pub const MAX_FLOW: f64 = 15.75;

/// The code for a flow of (x, z) ft/s, 0 for still: its way times 64 plus its speed
/// (`v2/water.js`'s `flowCode`).
pub fn flow_code(x: f64, z: f64) -> u16 {
    let speed = (x.hypot(z) / f64::from(FLOW_STEP)).round().min(63.0) as i64;
    if speed == 0 {
        return 0;
    }
    let way = (z.atan2(x) / std::f64::consts::TAU * FLOW_WAYS as f64).round() as i64;
    (way.rem_euclid(FLOW_WAYS) * 64 + speed) as u16
}

/// The flow a code stands for, (x, z) ft/s: its way round from east toward south, and its speed
/// (`v2/water.js`'s `codeFlow`).
pub fn code_flow(code: i64) -> (f32, f32) {
    let (way, speed) = (code >> 6, (code & 63) as f32 * FLOW_STEP);
    if speed == 0.0 {
        return (0.0, 0.0);
    }
    let angle = way as f32 / FLOW_WAYS as f32 * std::f32::consts::TAU;
    (speed * angle.cos(), speed * angle.sin())
}

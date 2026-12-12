//! How a tile's ground is painted (client/src/v2/paint.js): stacked layers of looks, as texture
//! splatting does. Each 64 ft chunk has up to `LAYERS` looks, the first its base under everything
//! and the rest stacked over it in turn. Each chunk keeps its own `POINTS` × `POINTS` points, its
//! edges included, each with a weight from 0 to `WEIGHT_STEPS` for each look over the base. A look
//! over the base can be patchy, showing only in noise patches covering `patches` 63rds of where
//! it's painted. A cell can carry a blend map of its own, `SPOTS` × `SPOTS` spots 2 ft apart, for
//! detail finer than a cell. The game doesn't read paint; only drawing does.

use std::collections::HashMap;

use crate::plate::{CHUNK_CELLS, TILE_CELLS};

pub const POINTS: usize = CHUNK_CELLS + 1;
pub const LAYERS: usize = 4;
pub const WEIGHT_STEPS: u8 = 15;
pub const PATCH_STEPS: u8 = 63;
pub const SPOTS: usize = 4;
const CHUNKS: usize = (TILE_CELLS / CHUNK_CELLS) * (TILE_CELLS / CHUNK_CELLS);
const SPOT_COUNT: usize = SPOTS * SPOTS;

/// One chunk's paint.
#[derive(Clone, Debug, PartialEq)]
pub struct Chunk {
    /// Its looks' ids, 1 to `LAYERS`, the base first; none where it's to be drawn from its
    /// features, as only a tile some of whose chunks are painted keeps.
    pub looks: Vec<u16>,
    /// Each point's weights for the looks over the base, 3 a point in row order, or None where
    /// every one is 0.
    pub weights: Option<Vec<u8>>,
    /// How patchy each look over the base is, in 63rds, 0 for not at all.
    pub patches: [u8; 3],
}

/// A tile's paint.
#[derive(Clone, Debug, PartialEq)]
pub struct Paint {
    /// Its 64 chunks, in row order.
    pub chunks: Vec<Chunk>,
    /// Cells' blend maps by the cell's index in the tile: 3 weights a spot, in row order.
    pub maps: HashMap<usize, [u8; SPOT_COUNT * 3]>,
}

impl Chunk {
    fn plain(id: u16) -> Chunk {
        Chunk {
            looks: vec![id],
            weights: None,
            patches: [0; 3],
        }
    }

    /// The weight of look `layer` (1 to 3) over the base at point (i, j).
    pub fn weight(&self, i: usize, j: usize, layer: usize) -> u8 {
        self.weights
            .as_ref()
            .map_or(0, |w| w[(j * POINTS + i) * 3 + layer - 1])
    }
}

impl Paint {
    /// A tile's paint all of look `id`.
    pub fn plain(id: u16) -> Paint {
        Paint {
            chunks: vec![Chunk::plain(id); CHUNKS],
            maps: HashMap::new(),
        }
    }
}

//! How a tile's ground is painted (client/src/v2/paint.js): stacked layers of looks, as texture
//! splatting does. Each 64 ft chunk has up to `LAYERS` looks, the first its base under everything
//! and the rest stacked over it in turn. Each chunk keeps its own `POINTS` × `POINTS` points, its
//! edges included, each with a weight from 0 to `WEIGHT_STEPS` for each look over the base. A look
//! over the base can be patchy, showing only in noise patches covering `patches` 63rds of where
//! it's painted. A cell can carry a blend map of its own, `SPOTS` × `SPOTS` spots 2 ft apart, for
//! detail finer than a cell. The game doesn't read paint; only drawing does.

use std::collections::HashMap;

use crate::digits::read_digits;
use crate::plate::{CHUNK_CELLS, TILE_CELLS};
use crate::{Result, bail};

pub const POINTS: usize = CHUNK_CELLS + 1;
pub const LAYERS: usize = 4;
pub const WEIGHT_STEPS: u8 = 15;
pub const PATCH_STEPS: u8 = 63;
pub const SPOTS: usize = 4;
const CHUNKS: usize = (TILE_CELLS / CHUNK_CELLS) * (TILE_CELLS / CHUNK_CELLS);
const POINT_COUNT: usize = POINTS * POINTS;
const SPOT_COUNT: usize = SPOTS * SPOTS;
/// Runs up to this long take one digit.
const SHORT_RUN: usize = 3;

/// One chunk's paint.
#[derive(Clone, Debug, PartialEq)]
pub struct Chunk {
    /// Its looks' ids, 1 to `LAYERS`, the base first.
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

    /// Reads a tile's paint from its `g` line, its `p` lines and its `m` lines.
    pub fn read<S: AsRef<str>>(palette: &str, chunks: &[S], maps: &[S]) -> Result<Paint> {
        let line = palette.as_bytes();
        let Some(space) = palette[2..].find(' ').map(|s| s + 2) else {
            bail!("a g line with no chunk");
        };
        let ids = (0..(space - 2) / 2)
            .map(|n| read_digits(line, 2 + 2 * n, 2).map(|v| v as u16))
            .collect::<Result<Vec<_>>>()?;
        let common = read_chunk(line, space + 1, &ids)?;
        let mut paint = Paint {
            chunks: vec![common; CHUNKS],
            maps: HashMap::new(),
        };
        for chunk in chunks {
            let chunk = chunk.as_ref();
            let at = read_digits(chunk.as_bytes(), 2, 2)? as usize;
            if at >= CHUNKS {
                bail!("a p line for chunk {at}");
            }
            paint.chunks[at] = read_chunk(chunk.as_bytes(), 4, &ids)?;
        }
        for map in maps {
            let line = map.as_ref().as_bytes();
            if line.len() != 4 + 2 * SPOT_COUNT {
                bail!("an m line is {} long", line.len());
            }
            let mut spots = [0u8; SPOT_COUNT * 3];
            for s in 0..SPOT_COUNT {
                let v = read_digits(line, 4 + 2 * s, 2)?;
                spots[s * 3] = (v & 15) as u8;
                spots[s * 3 + 1] = ((v >> 4) & 15) as u8;
                spots[s * 3 + 2] = (v >> 8) as u8;
            }
            paint.maps.insert(read_digits(line, 2, 2)? as usize, spots);
        }
        Ok(paint)
    }
}

/// A chunk from `p` in `line` to its end, its looks' places in the palette `ids`.
fn read_chunk(line: &[u8], p: usize, ids: &[u16]) -> Result<Chunk> {
    let n = read_digits(line, p, 1)? as usize;
    if !(1..=LAYERS).contains(&n) {
        bail!("a chunk has {n} looks");
    }
    let mut looks = Vec::with_capacity(n);
    for k in 0..n {
        let slot = read_digits(line, p + 1 + k, 1)? as usize;
        let Some(&id) = ids.get(slot) else {
            bail!("a chunk names a look past its tile's palette");
        };
        looks.push(id);
    }
    let mut chunk = Chunk::plain(looks[0]);
    chunk.looks = looks;
    if n == 1 {
        return Ok(chunk);
    }
    let mut weights = vec![0u8; POINT_COUNT * 3];
    let mut p = p + 1 + n;
    for layer in 0..n - 1 {
        chunk.patches[layer] = read_digits(line, p, 1)? as u8;
        p += 1;
        let mut k = 0;
        while k < POINT_COUNT {
            if p >= line.len() {
                bail!("a p line's weights end early");
            }
            let d = read_digits(line, p, 1)? as usize;
            p += 1;
            let run = if d >> 4 == SHORT_RUN {
                let more = read_digits(line, p, 1)? as usize;
                p += 1;
                more + SHORT_RUN + 1
            } else {
                (d >> 4) + 1
            };
            if k + run > POINT_COUNT {
                bail!("a p line's weights run past its points");
            }
            for point in k..k + run {
                weights[point * 3 + layer] = (d & 15) as u8;
            }
            k += run;
        }
    }
    if p != line.len() {
        bail!("a chunk runs on past its weights");
    }
    chunk.weights = Some(weights);
    Ok(chunk)
}

//! A tile's cells' colours from afar, as the old client draws ground that shows no textures
//! (`client/src/v2/paintColors.js`): each chunk's looks' colours stacked by the cell's weights, its
//! blend map's or its corners', a patchy look by its share, mixed as light is.

use std::sync::LazyLock;

use wanderdelve_ground::paint::{PATCH_STEPS, POINTS, Paint, WEIGHT_STEPS};
use wanderdelve_ground::{Biomes, CHUNK_CELLS, TILE_CELLS};

use crate::looks::LOOKS;

const CHUNKS: usize = TILE_CELLS / CHUNK_CELLS;

/// sRGB bytes as linear light.
static LINEAR: LazyLock<[f32; 256]> = LazyLock::new(|| {
    std::array::from_fn(|v| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    })
});

/// An sRGB byte as linear light.
pub fn linear(v: u8) -> f32 {
    LINEAR[usize::from(v)]
}

/// Linear light as an sRGB byte.
pub fn to_byte(v: f32) -> u8 {
    let s = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (255.0 * s).round().clamp(0.0, 255.0) as u8
}

/// A painted tile's cells' colours, `TILE_CELLS` × `TILE_CELLS` sRGB bytes in row order.
pub fn painted(paint: &Paint) -> Vec<[u8; 3]> {
    painted_over(paint, vec![[0u8; 3]; TILE_CELLS * TILE_CELLS])
}

/// As `painted`, over `under`, the colours the cells of chunks no one painted keep.
pub fn painted_over(paint: &Paint, mut out: Vec<[u8; 3]>) -> Vec<[u8; 3]> {
    for (c, chunk) in paint.chunks.iter().enumerate() {
        if chunk.looks.is_empty() {
            continue;
        }
        let (ci, cj) = ((c % CHUNKS) * CHUNK_CELLS, (c / CHUNKS) * CHUNK_CELLS);
        for j in 0..CHUNK_CELLS {
            for i in 0..CHUNK_CELLS {
                let cell = (cj + j) * TILE_CELLS + ci + i;
                let base = LOOKS.rgb(chunk.looks[0]);
                let mut mixed = base.map(|v| LINEAR[usize::from(v)]);
                let map = paint.maps.get(&cell);
                for layer in 1..chunk.looks.len() {
                    let mut t = match map {
                        Some(spots) => {
                            let sum: u32 = spots
                                .iter()
                                .skip(layer - 1)
                                .step_by(3)
                                .map(|&w| u32::from(w))
                                .sum();
                            sum as f32 / (16.0 * f32::from(WEIGHT_STEPS))
                        }
                        None => {
                            let at = |p: usize, q: usize| f32::from(chunk.weight(i + p, j + q, layer));
                            (at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1)) / (4.0 * f32::from(WEIGHT_STEPS))
                        }
                    };
                    let patches = chunk.patches[layer - 1];
                    if patches > 0 {
                        t *= f32::from(patches) / f32::from(PATCH_STEPS);
                    }
                    let rgb = LOOKS.rgb(chunk.looks[layer]);
                    for m in 0..3 {
                        mixed[m] += (LINEAR[usize::from(rgb[m])] - mixed[m]) * t;
                    }
                }
                out[cell] = mixed.map(to_byte);
            }
        }
    }
    debug_assert_eq!(POINTS, CHUNK_CELLS + 1);
    out
}

/// An unpainted tile's cells' colours: each its biome's look for flat ground. Plates from before
/// paint, as the fixture world's are, draw this way.
pub fn unpainted(terrain: &[u16], biomes: &Biomes) -> Vec<[u8; 3]> {
    terrain
        .iter()
        .map(|&t| {
            let look = biomes
                .biome(t)
                .and_then(|b| b.definition["ground"]["flat"]["look"].as_str())
                .and_then(|look| LOOKS.id(look));
            LOOKS.rgb(look.unwrap_or(0))
        })
        .collect()
}

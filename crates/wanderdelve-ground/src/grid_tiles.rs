//! A package's ground as tiles: a 4,096 ft grid chunk (`wanderdelve_source::Chunk`) is a plate's
//! 8 x 8 tiles, each taking its 64 x 64 cells of the chunk, and the trees and objects standing in
//! it. Every tile of a chunk is a tile: where a plate had none, the converter wrote the sea floor
//! under the sea, so it's open sea. Roads, cave mouths and what they cut come later.

use std::collections::HashMap;
use std::f64::consts::TAU;

use wanderdelve_source::Chunk;
use wanderdelve_source::grid::{CELLS, CORNERS, POINTS, SMALL};
use wanderdelve_source::placements::{Blocking as SourceBlocking, TURN_STEP};

use crate::paint::{self, Paint};
use crate::placements::Placement;
use crate::plate::{CELL_CORNERS, CHUNK_CELLS, PLATE_TILES, TILE_CELLS, Tile, code_flow};
use crate::things::Blocking;

/// A tile's 64 ft chunks a side.
const TILE_CHUNKS: usize = TILE_CELLS / CHUNK_CELLS;

/// The tiles of chunk (cx, cz), by their index in it, with `placed`, the chunk's trees and objects.
pub fn tiles_of(
    chunk: &Chunk,
    placed: &[wanderdelve_source::Placement],
    cx: i64,
    cz: i64,
) -> HashMap<usize, Tile> {
    let mut out = HashMap::new();
    for index in 0..(PLATE_TILES * PLATE_TILES) as usize {
        let (ti, tj) = (index % PLATE_TILES as usize, index / PLATE_TILES as usize);
        let mut tile = tile_of(chunk, ti, tj);
        tile.placed = placed_in(placed, cx, cz, index);
        out.insert(index, tile);
    }
    out
}

/// The tiles of chunk (cx, cz) `placed` stands in, with no ground.
pub(crate) fn bare_tiles(placed: &[wanderdelve_source::Placement], cx: i64, cz: i64) -> HashMap<usize, Tile> {
    let tiles = (0..(PLATE_TILES * PLATE_TILES) as usize).map(|index| {
        let placed = placed_in(placed, cx, cz, index);
        (
            index,
            Tile {
                placed,
                ..Default::default()
            },
        )
    });
    tiles.filter(|(_, tile)| !tile.placed.is_empty()).collect()
}

/// Those of `placed` in tile `index` of chunk (cx, cz).
fn placed_in(placed: &[wanderdelve_source::Placement], cx: i64, cz: i64, index: usize) -> Vec<Placement> {
    let x0 = (cx * PLATE_TILES + index as i64 % PLATE_TILES) as f64 * 512.0;
    let z0 = (cz * PLATE_TILES + index as i64 / PLATE_TILES) as f64 * 512.0;
    placed
        .iter()
        .filter(|p| p.x() >= x0 && p.x() < x0 + 512.0 && p.z() >= z0 && p.z() < z0 + 512.0)
        .map(placement_of)
        .collect()
}

/// Tile (ti, tj)'s 64 ft chunks: each one's index in the grid's chunk and in the tile.
fn small_chunks(ti: usize, tj: usize) -> impl Iterator<Item = (usize, usize)> {
    (0..TILE_CHUNKS * TILE_CHUNKS).map(move |c| {
        let (ci, cj) = (c % TILE_CHUNKS, c / TILE_CHUNKS);
        ((tj * TILE_CHUNKS + cj) * SMALL + ti * TILE_CHUNKS + ci, c)
    })
}

fn tile_of(chunk: &Chunk, ti: usize, tj: usize) -> Tile {
    let (gi, gj) = (ti * TILE_CELLS, tj * TILE_CELLS);
    let mut heights = Vec::with_capacity(CELL_CORNERS * CELL_CORNERS);
    for j in 0..CELL_CORNERS {
        for i in 0..CELL_CORNERS {
            heights.push(*chunk.heights.get((gj + j) * CORNERS + gi + i) as f32 / 4.0);
        }
    }
    let mut biome = Vec::with_capacity(TILE_CELLS * TILE_CELLS);
    for j in 0..TILE_CELLS {
        for i in 0..TILE_CELLS {
            biome.push(*chunk.terrain.get((gj + j) * CELLS + gi + i));
        }
    }
    let mut tile = Tile {
        heights,
        biome,
        ..Default::default()
    };
    water(chunk, ti, tj, &mut tile);
    tile.paint = painted(chunk, ti, tj);
    tile
}

/// The tile's water: each wet cell's level and type, and how it runs.
fn water(chunk: &Chunk, ti: usize, tj: usize, tile: &mut Tile) {
    let cells = TILE_CELLS * TILE_CELLS;
    let (mut level, mut kind) = (vec![f32::NAN; cells], vec![0u8; cells]);
    let (mut any, mut flow) = (false, None::<Vec<f32>>);
    for (n, c) in small_chunks(ti, tj) {
        let (ci, cj) = (c % TILE_CHUNKS * CHUNK_CELLS, c / TILE_CHUNKS * CHUNK_CELLS);
        let w = chunk.water.get(n);
        if w.kind > 0 {
            any = true;
            for k in 0..CHUNK_CELLS * CHUNK_CELLS {
                if w.wet >> k & 1 == 1 {
                    let cell = (cj + k / CHUNK_CELLS) * TILE_CELLS + ci + k % CHUNK_CELLS;
                    level[cell] = w.level as f32 / 4.0;
                    kind[cell] = w.kind - 1;
                }
            }
        }
        if let Some(codes) = chunk.flows.get(&(n as u32)) {
            let flow = flow.get_or_insert_with(|| vec![0.0; cells * 2]);
            for (k, &code) in codes.iter().enumerate() {
                let cell = (cj + k / CHUNK_CELLS) * TILE_CELLS + ci + k % CHUNK_CELLS;
                (flow[2 * cell], flow[2 * cell + 1]) = code_flow(i64::from(code));
            }
        }
    }
    if any {
        (tile.level, tile.kind) = (Some(level), kind);
    }
    tile.flow = flow;
}

/// The tile's paint, or None where none of its chunks is painted. A chunk no one painted has no
/// looks.
fn painted(chunk: &Chunk, ti: usize, tj: usize) -> Option<Paint> {
    let mut chunks = Vec::with_capacity(TILE_CHUNKS * TILE_CHUNKS);
    let mut any = false;
    for (n, _) in small_chunks(ti, tj) {
        let p = chunk.paint.get(n);
        let looks: Vec<u16> = p
            .looks
            .iter()
            .copied()
            .take_while(|&l| l != wanderdelve_source::grid::Paint::NONE)
            .collect();
        any |= !looks.is_empty();
        let over = looks.len().saturating_sub(1);
        let weights = (over > 0).then(|| {
            let mut w = vec![0u8; POINTS * POINTS * 3];
            for layer in 0..over {
                for point in 0..POINTS * POINTS {
                    w[point * 3 + layer] = p.weights[layer][point];
                }
            }
            w
        });
        chunks.push(paint::Chunk {
            looks,
            weights,
            patches: p.patches,
        });
    }
    if !any {
        return None;
    }
    let (gi, gj) = ((ti * TILE_CELLS) as u32, (tj * TILE_CELLS) as u32);
    let maps = chunk
        .blends
        .iter()
        .filter_map(|(&cell, spots)| {
            let (x, z) = (cell % CELLS as u32, cell / CELLS as u32);
            if !(gi..gi + TILE_CELLS as u32).contains(&x) || !(gj..gj + TILE_CELLS as u32).contains(&z) {
                return None;
            }
            let mut out = [0u8; paint::SPOTS * paint::SPOTS * 3];
            for (s, &v) in spots.iter().enumerate() {
                out[s * 3] = (v & 15) as u8;
                out[s * 3 + 1] = ((v >> 4) & 15) as u8;
                out[s * 3 + 2] = (v >> 8) as u8;
            }
            Some((((z - gj) * TILE_CELLS as u32 + x - gi) as usize, out))
        })
        .collect();
    Some(Paint { chunks, maps })
}

/// A tree or object as the ground keeps it.
pub(crate) fn placement_of(p: &wanderdelve_source::Placement) -> Placement {
    let (absolute, y) = match p.y() {
        Some(y) => (true, y),
        None => (false, p.lift),
    };
    let turns = (p.turn / TURN_STEP).round();
    Placement {
        kind: p.kind.clone(),
        x: p.x(),
        z: p.z(),
        yaw: turns / 64.0 * TAU,
        tilt: p.tilt.to_radians(),
        spin: p.spin.to_radians(),
        scale: p.scale,
        segments: p.segments,
        spots: p.spots,
        hand: p.by_hand,
        absolute,
        y,
        id: p.id.clone().unwrap_or_default(),
        settings: p
            .settings
            .as_ref()
            .map(|s| serde_json::Value::Object(s.clone()).to_string()),
        blocking: p.blocking.map(|b| match b {
            SourceBlocking::None => Blocking::None,
            SourceBlocking::Low => Blocking::Low,
            SourceBlocking::Full => Blocking::Full,
        }),
    }
}

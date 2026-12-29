//! Lava out in the open lighting what's round it: a lava lake's light shines from a few points
//! just over its surface, about every SPACING_FT and at most MOST_POINTS, spaced wider on big lakes.
//! Each point shines a share of the lake's light, so that together they light it about evenly and
//! fall off past its shore, reaching as far as its size gives, as a cave's lava does.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use wanderdelve_ground::{CELL_CORNERS, CELL_FT, TILE_CELLS};

use super::caves::{LAVA_LIGHT_COLOR, LAVA_LIGHT_STRENGTH};
use super::sources::{Motion, Source};
use crate::ground::TileSource;
use crate::ground::water::look_of;

/// How far apart a lake's points are, at least, and how many it has at most.
const SPACING_FT: f64 = 32.0;
const MOST_POINTS: usize = 16;
/// How far over the surface they shine from.
const OVER_FT: f64 = 3.0;
/// How far a lake's light reaches by its area: REACH times its root, within these.
const REACH: f64 = 3.0;
const REACH_FT: [f64; 2] = [10.0, 60.0];

/// A cell of lava: its cell across the continent, and its surface's height.
type Cell = ((i64, i64), f64);

/// Each tile's lava cells, kept as they're asked for.
#[derive(Debug, Default)]
pub struct LavaLakes {
    tiles: HashMap<(i64, i64), Arc<Vec<Cell>>>,
}

impl LavaLakes {
    /// Forgets what it knew of `tiles`, since they've changed.
    pub fn forget(&mut self, tiles: &[(i64, i64)]) {
        for t in tiles {
            self.tiles.remove(t);
        }
    }

    fn cells(&mut self, source: &dyn TileSource, (tx, tz): (i64, i64)) -> Arc<Vec<Cell>> {
        self.tiles
            .entry((tx, tz))
            .or_insert_with(|| Arc::new(lava_cells(source, tx, tz)))
            .clone()
    }

    /// The lights of the lava lakes with cells within `reach` of (x, z).
    pub fn lights(&mut self, source: &dyn TileSource, x: f64, z: f64, reach: f64) -> Vec<Source> {
        let mut hot: BTreeMap<(i64, i64), f64> = BTreeMap::new();
        for tile in crate::ground::tiles::within(x as f32, z as f32, reach as f32) {
            for &(cell, level) in self.cells(source, tile).iter() {
                hot.insert(cell, level);
            }
        }
        let mut out = Vec::new();
        while let Some((first, level)) = hot.pop_first() {
            let mut lake = vec![(first, level)];
            let mut n = 0;
            while n < lake.len() {
                let ((i, j), _) = lake[n];
                for dj in -1..=1 {
                    for di in -1..=1 {
                        if let Some(l) = hot.remove(&(i + di, j + dj)) {
                            lake.push(((i + di, j + dj), l));
                        }
                    }
                }
                n += 1;
            }
            let near = lake.iter().any(|&((i, j), _)| {
                let (cx, cz) = ((i as f64 + 0.5) * CELL_FT, (j as f64 + 0.5) * CELL_FT);
                (cx - x).hypot(cz - z) < reach
            });
            if near {
                out.extend(lake_lights(&lake));
            }
        }
        out
    }
}

/// Tile (tx, tz)'s cells under lava, each with its surface's height.
fn lava_cells(source: &dyn TileSource, tx: i64, tz: i64) -> Vec<Cell> {
    let Some(tile) = source.tile(tx, tz) else {
        return Vec::new();
    };
    let Some(level) = &tile.level else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for j in 0..TILE_CELLS {
        for i in 0..TILE_CELLS {
            let k = j * TILE_CELLS + i;
            let l = level[k];
            if l.is_nan() {
                continue;
            }
            let kind = tile.kind.get(k).copied().unwrap_or(0);
            if !look_of(kind, tile.terrain.get(k).copied().unwrap_or(0), &tile.biomes).lava {
                continue;
            }
            let corner = |ci: usize, cj: usize| tile.heights[cj * CELL_CORNERS + ci];
            let low = corner(i, j)
                .min(corner(i + 1, j))
                .min(corner(i, j + 1))
                .min(corner(i + 1, j + 1));
            if l > low {
                let cells = TILE_CELLS as i64;
                out.push(((tx * cells + i as i64, tz * cells + j as i64), f64::from(l)));
            }
        }
    }
    out
}

/// A lake's lights, from its cells: one a block of them SPACING_FT or more across, at the middle
/// of its cells there, sharing the lake's light out.
fn lake_lights(lake: &[Cell]) -> Vec<Source> {
    let area = lake.len() as f64 * CELL_FT * CELL_FT;
    let reach = (REACH * area.sqrt()).clamp(REACH_FT[0], REACH_FT[1]);
    let mut spacing = SPACING_FT.max((area / MOST_POINTS as f64).sqrt());
    let blocks = loop {
        let mut blocks: BTreeMap<(i64, i64), (f64, [f64; 3])> = BTreeMap::new();
        for &((i, j), level) in lake {
            let (cx, cz) = ((i as f64 + 0.5) * CELL_FT, (j as f64 + 0.5) * CELL_FT);
            let b = blocks
                .entry(((cx / spacing).floor() as i64, (cz / spacing).floor() as i64))
                .or_default();
            b.0 += 1.0;
            b.1 = [b.1[0] + cx, b.1[1] + level, b.1[2] + cz];
        }
        if blocks.len() <= MOST_POINTS {
            break blocks;
        }
        spacing *= 1.25;
    };
    let radius = reach.max(1.5 * spacing).min(REACH_FT[1].max(1.5 * spacing));
    // Points this far apart, each this far, overlap about this much: share the light out by it.
    let share = if blocks.len() == 1 {
        1.0
    } else {
        (3.0 * spacing * spacing / (std::f64::consts::PI * radius * radius)).min(1.0)
    };
    blocks
        .values()
        .map(|&(n, [x, y, z])| Source {
            at: [x / n, y / n + OVER_FT, z / n],
            radius,
            strength: LAVA_LIGHT_STRENGTH * share,
            color: LAVA_LIGHT_COLOR.into(),
            motion: Motion::Shift,
            night: false,
            variant: 0,
        })
        .collect()
}

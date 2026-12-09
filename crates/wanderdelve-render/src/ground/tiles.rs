//! Which tiles are on the GPU: those within sight of the camera, each in a slot of the ground's
//! texture arrays.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use wanderdelve_ground::platter::Platter;
use wanderdelve_ground::{DrawnTile, Ground, TILE_FT};

/// Where the ground's tiles come from.
pub trait TileSource {
    /// Tile (tx, tz) as drawing needs it, or None where there's no tile.
    fn tile(&self, tx: i64, tz: i64) -> Option<DrawnTile>;

    /// Platter (px, pz), the ground from afar, or None where there's none.
    fn platter(&self, _px: i64, _pz: i64) -> Option<Arc<Platter>> {
        None
    }
}

impl TileSource for Ground {
    fn tile(&self, tx: i64, tz: i64) -> Option<DrawnTile> {
        self.drawn_tile(tx, tz).unwrap_or_else(|e| {
            eprintln!("couldn't read tile {tx}, {tz}: {e}");
            None
        })
    }

    fn platter(&self, px: i64, pz: i64) -> Option<Arc<Platter>> {
        Ground::platter(self, px, pz).unwrap_or_else(|e| {
            eprintln!("couldn't read platter {px}, {pz}: {e}");
            None
        })
    }
}

/// The tiles within `sight_ft` of (x, z): those any of whose ground is that near, nearest first.
pub fn within(x: f32, z: f32, sight_ft: f32) -> Vec<(i64, i64)> {
    let tile = TILE_FT as f32;
    let reach = (sight_ft / tile).ceil() as i64 + 1;
    let (cx, cz) = ((x / tile).floor() as i64, (z / tile).floor() as i64);
    let mut out = Vec::new();
    for tz in cz - reach..=cz + reach {
        for tx in cx - reach..=cx + reach {
            let near_x = x.clamp(tx as f32 * tile, (tx + 1) as f32 * tile);
            let near_z = z.clamp(tz as f32 * tile, (tz + 1) as f32 * tile);
            let ft = (near_x - x).hypot(near_z - z);
            if ft <= sight_ft {
                out.push((ft, (tx, tz)));
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter().map(|(_, tile)| tile).collect()
}

/// The slots tiles are kept in, and the tiles known to be missing.
pub struct Slots {
    capacity: u32,
    by_tile: HashMap<(i64, i64), u32>,
    free: Vec<u32>,
    absent: HashSet<(i64, i64)>,
}

impl Slots {
    pub fn new(capacity: u32) -> Slots {
        Slots {
            capacity,
            by_tile: HashMap::new(),
            free: (0..capacity).rev().collect(),
            absent: HashSet::new(),
        }
    }

    /// Lets go of every tile not in `wanted`, and gives those in it not yet kept or known missing,
    /// as many as there are free slots, in `wanted`'s order.
    pub fn update(&mut self, wanted: &[(i64, i64)]) -> Vec<(i64, i64)> {
        let keep: HashSet<_> = wanted.iter().copied().collect();
        let gone: Vec<_> = self
            .by_tile
            .keys()
            .filter(|tile| !keep.contains(tile))
            .copied()
            .collect();
        for tile in gone {
            if let Some(slot) = self.by_tile.remove(&tile) {
                self.free.push(slot);
            }
        }
        self.absent.retain(|tile| keep.contains(tile));
        wanted
            .iter()
            .filter(|tile| !self.by_tile.contains_key(tile) && !self.absent.contains(tile))
            .take(self.free.len())
            .copied()
            .collect()
    }

    /// Gives tile a slot, or none if every slot's taken.
    pub fn take(&mut self, tile: (i64, i64)) -> Option<u32> {
        let slot = self.free.pop()?;
        self.by_tile.insert(tile, slot);
        Some(slot)
    }

    /// Notes that tile has no ground, so it isn't asked for again while it's wanted.
    pub fn missing(&mut self, tile: (i64, i64)) {
        self.absent.insert(tile);
    }

    /// The tiles kept and their slots.
    pub fn kept(&self) -> impl Iterator<Item = ((i64, i64), u32)> + '_ {
        self.by_tile.iter().map(|(&tile, &slot)| (tile, slot))
    }

    pub fn capacity(&self) -> u32 {
        self.capacity
    }
}

//! A Land's ground as the editor holds it, drawn as terrain alone: its heights, with no paint,
//! water, objects or caves. Drawing reads it on its own thread while the editor changes it, and
//! hears which tiles changed (`TileSource::changed`).

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, RwLock};

use wanderdelve_ground::{Biomes, CELL_CORNERS, CELL_FT, DrawnTile, TILE_CELLS};
use wanderdelve_render::ground::TileSource;
use wanderdelve_source::edit::Corner;
use wanderdelve_source::grid::{CELLS, CORNERS};
use wanderdelve_source::land::Ground;

/// A Land's ground, shared between the editor and drawing.
pub struct Terrain {
    ground: RwLock<Ground>,
    changed: Mutex<BTreeSet<(i64, i64)>>,
    biomes: Arc<Biomes>,
}

impl Terrain {
    pub fn new(ground: Ground) -> Terrain {
        Terrain {
            ground: RwLock::new(ground),
            changed: Mutex::new(BTreeSet::new()),
            biomes: Arc::new(Biomes::default()),
        }
    }

    /// Changes the ground by `f`, which gives the corners it changed, so their tiles are drawn
    /// again.
    pub fn edit(&self, f: impl FnOnce(&mut Ground) -> Vec<Corner>) {
        let corners = f(&mut self.ground.write().expect("the editor's ground"));
        let mut changed = self.changed.lock().expect("the editor's changed tiles");
        let cells = TILE_CELLS as i64;
        changed.extend(
            corners
                .iter()
                .map(|&(gx, gz)| (gx.div_euclid(cells), gz.div_euclid(cells))),
        );
    }

    /// What `f` gives of the ground as it is.
    pub fn read<T>(&self, f: impl FnOnce(&Ground) -> T) -> T {
        f(&self.ground.read().expect("the editor's ground"))
    }

    /// What `f` gives of the ground, changing it but drawing nothing again: for saving, which
    /// changes what's to be written and not the heights.
    pub(crate) fn with_ground<T>(&self, f: impl FnOnce(&mut Ground) -> T) -> T {
        f(&mut self.ground.write().expect("the editor's ground"))
    }

    /// Where the ground is, in feet: its chunks' west, north, east and south edges, or None for
    /// ground with no chunks.
    pub fn bounds(&self) -> Option<[f64; 4]> {
        self.read(|g| {
            let chunks: Vec<_> = g.chunks().collect();
            let size = CELLS as f64 * CELL_FT;
            let west = chunks.iter().map(|c| c.0).min()?;
            let north = chunks.iter().map(|c| c.1).min()?;
            let east = chunks.iter().map(|c| c.0).max()? + 1;
            let south = chunks.iter().map(|c| c.1).max()? + 1;
            Some([west, north, east, south].map(|e| f64::from(e) * size))
        })
    }
}

impl TileSource for Terrain {
    fn tile(&self, tx: i64, tz: i64) -> Option<DrawnTile> {
        let per = (CELLS / TILE_CELLS) as i64;
        let (cx, cz) = (tx.div_euclid(per), tz.div_euclid(per));
        let (ti, tj) = (tx.rem_euclid(per) as usize, tz.rem_euclid(per) as usize);
        let ground = self.ground.read().expect("the editor's ground");
        let chunk = ground.chunk(i32::try_from(cx).ok()?, i32::try_from(cz).ok()?)?;
        let (gi, gj) = (ti * TILE_CELLS, tj * TILE_CELLS);
        let mut heights = Vec::with_capacity(CELL_CORNERS * CELL_CORNERS);
        for j in 0..CELL_CORNERS {
            for i in 0..CELL_CORNERS {
                heights.push(*chunk.heights.get((gj + j) * CORNERS + gi + i) as f32 / 4.0);
            }
        }
        Some(DrawnTile {
            biomes: self.biomes.clone(),
            heights,
            terrain: vec![0; TILE_CELLS * TILE_CELLS],
            level: None,
            kind: Vec::new(),
            flow: None,
            paint: None,
            mouth: None,
            road: None,
        })
    }

    fn changed(&self) -> Vec<(i64, i64)> {
        std::mem::take(&mut *self.changed.lock().expect("the editor's changed tiles"))
            .into_iter()
            .collect()
    }

    fn ground_height(&self, x: f64, z: f64) -> Option<f64> {
        let (gx, gz) = (x / CELL_FT, z / CELL_FT);
        let (i, j) = (gx.floor(), gz.floor());
        let (fx, fz) = (gx - i, gz - j);
        let (i, j) = (i as i64, j as i64);
        self.read(|g| {
            let h = |di: i64, dj: i64| g.height(i + di, j + dj).map(|h| f64::from(h) / 4.0);
            let (a, b, c, d) = (h(0, 0)?, h(1, 0)?, h(0, 1)?, h(1, 1)?);
            let north = a + (b - a) * fx;
            let south = c + (d - c) * fx;
            Some(north + (south - north) * fz)
        })
    }
}

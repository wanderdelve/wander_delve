//! The editor's terrain as the renderer draws it: heights alone, with no paint, water, objects or
//! caves, and the tiles it changed drawn again.

use std::sync::Arc;

use wanderdelve_edit::terrain::Terrain;
use wanderdelve_ground::{Biomes, DrawnTile, TILE_CELLS};
use wanderdelve_render::ground::TileSource;

/// The editor's terrain, as a source of tiles to draw.
pub struct Tiles {
    terrain: Arc<Terrain>,
    biomes: Arc<Biomes>,
}

impl Tiles {
    pub fn of(terrain: Arc<Terrain>) -> Tiles {
        Tiles {
            terrain,
            biomes: Arc::new(Biomes::default()),
        }
    }
}

impl TileSource for Tiles {
    fn tile(&self, tx: i64, tz: i64) -> Option<DrawnTile> {
        Some(DrawnTile {
            biomes: self.biomes.clone(),
            heights: self.terrain.tile_heights(tx, tz)?,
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
        self.terrain.take_changed()
    }

    fn ground_height(&self, x: f64, z: f64) -> Option<f64> {
        self.terrain.height_at(x, z)
    }
}

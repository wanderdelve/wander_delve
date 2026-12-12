//! The editor's terrain as the renderer draws it: heights, still water and each cell's biome, with
//! no paint, objects or caves, and the tiles it changed drawn again.

use std::sync::{Arc, Mutex};

use wanderdelve_edit::terrain::Terrain;
use wanderdelve_ground::{Biomes, DrawnTile};
use wanderdelve_render::ground::TileSource;

/// The editor's terrain, as a source of tiles to draw.
pub struct Tiles {
    terrain: Arc<Terrain>,
    /// The Land's biomes, which its cells' terrains name; none till they're read.
    biomes: Mutex<Arc<Biomes>>,
}

impl Tiles {
    pub fn of(terrain: Arc<Terrain>) -> Tiles {
        Tiles {
            terrain,
            biomes: Mutex::new(Arc::new(Biomes::default())),
        }
    }

    /// Draws the cells' terrains as the biomes `biomes` lists them, every tile again.
    pub fn set_biomes(&self, biomes: Biomes) {
        *self.biomes.lock().expect("the editor's biomes") = Arc::new(biomes);
        self.terrain.touch_all();
    }
}

impl TileSource for Tiles {
    fn tile(&self, tx: i64, tz: i64) -> Option<DrawnTile> {
        let heights = self.terrain.tile_heights(tx, tz)?;
        let (level, kind) = match self.terrain.tile_water(tx, tz) {
            Some((level, kind)) => (Some(level), kind),
            None => (None, Vec::new()),
        };
        let biomes = self.biomes.lock().expect("the editor's biomes").clone();
        let codes = self.terrain.tile_terrain(tx, tz)?;
        Some(DrawnTile {
            terrain: codes.iter().map(|&c| biomes.place(c)).collect(),
            biomes,
            heights,
            level,
            kind,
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

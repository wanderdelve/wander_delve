//! The editor's terrain as the renderer draws it: heights, still water, each cell's biome and the
//! paint on it, and the trees and objects placed on it, with no caves, and the tiles it changed
//! drawn again.

use std::sync::{Arc, Mutex};

use wanderdelve_edit::growing::Objects;
use wanderdelve_edit::terrain::Terrain;
use wanderdelve_ground::{Biomes, DrawnTile, Placement, Structure};
use wanderdelve_render::ground::TileSource;
use wanderdelve_render::ground::tiles::PlacedObject;
use wanderdelve_render::objects::Catalogue;
use wanderdelve_render::objects::images::Image;
use wanderdelve_render::objects::pictures::Picture;
use wanderdelve_render::objects::recipe::Recipe;

/// What the trees and objects are drawn from: their definitions, their kinds' heights, and the
/// package whose bare ids the placements use.
pub struct Drawn {
    pub catalogue: Arc<Catalogue>,
    pub objects: Arc<Objects>,
    pub slug: String,
}

/// The editor's terrain, as a source of tiles to draw.
pub struct Tiles {
    terrain: Arc<Terrain>,
    /// The Land's biomes, which its cells' terrains name; none till they're read.
    biomes: Mutex<Arc<Biomes>>,
    /// What draws the trees and objects; none till the packages are read.
    drawn: Mutex<Option<Arc<Drawn>>>,
}

impl Tiles {
    pub fn of(terrain: Arc<Terrain>) -> Tiles {
        Tiles {
            terrain,
            biomes: Mutex::new(Arc::new(Biomes::default())),
            drawn: Mutex::new(None),
        }
    }

    /// Draws the trees and objects placed from `drawn`, every tile again.
    pub fn set_objects(&self, drawn: Drawn) {
        *self.drawn.lock().expect("the editor's objects") = Some(Arc::new(drawn));
        self.terrain.touch_all();
    }

    fn drawn(&self) -> Option<Arc<Drawn>> {
        self.drawn.lock().expect("the editor's objects").clone()
    }

    /// Draws the cells' terrains as the biomes `biomes` lists them, every tile again.
    pub fn set_biomes(&self, biomes: Biomes) {
        *self.biomes.lock().expect("the editor's biomes") = Arc::new(biomes);
        self.terrain.touch_all();
    }
}

impl TileSource for Tiles {
    fn tile(&self, tx: i64, tz: i64) -> Option<DrawnTile> {
        let biomes = self.biomes.lock().expect("the editor's biomes").clone();
        self.terrain.drawn_tile(tx, tz, biomes)
    }

    fn changed(&self) -> Vec<(i64, i64)> {
        self.terrain.take_changed()
    }

    fn objects_changed(&self) -> Vec<(i64, i64)> {
        self.terrain.take_changed_objects()
    }

    fn plates_changed(&self) -> Vec<(i64, i64)> {
        self.terrain.take_changed_plates()
    }

    fn plate_structures(&self, px: i64, pz: i64) -> Vec<(Placement, Arc<Structure>)> {
        self.terrain.plate_structures(px, pz)
    }

    fn plate_slabs(&self, px: i64, pz: i64) -> Vec<wanderdelve_ground::Slab> {
        self.terrain.plate_slabs(px, pz)
    }

    fn ground_height(&self, x: f64, z: f64) -> Option<f64> {
        self.terrain.height_at(x, z)
    }

    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<PlacedObject> {
        let Some(drawn) = self.drawn() else {
            return Vec::new();
        };
        let placed = self.terrain.placed_in(tx, tz);
        placed
            .into_iter()
            .filter_map(|p| {
                let (slug, id) = wanderdelve_source::names::split(&drawn.slug, &p.kind);
                let kind = format!("{slug}:{id}");
                let y = match p.y() {
                    Some(y) => y,
                    None => self.terrain.height_at(p.x(), p.z())? + p.lift,
                };
                Some(PlacedObject {
                    height: drawn.objects.height(&kind),
                    kind,
                    at: [p.x(), y, p.z()],
                    yaw: p.turn.to_radians(),
                    scale: p.scale,
                    looks: None,
                    night: None,
                })
            })
            .collect()
    }

    fn object_recipe(&self, kind: &str) -> Option<Arc<Recipe>> {
        self.drawn()?.catalogue.recipes.get(kind).cloned()
    }

    fn object_set(&self, name: &str) -> Vec<String> {
        self.drawn()
            .and_then(|d| d.catalogue.sets.get(name).cloned())
            .unwrap_or_default()
    }

    fn object_image(&self, id: &str) -> Option<Arc<Image>> {
        self.drawn()?.catalogue.images.get(id).cloned()
    }

    fn object_picture(&self, key: &str) -> Option<Arc<Picture>> {
        self.drawn()?.catalogue.pictures.get(key).cloned()
    }
}

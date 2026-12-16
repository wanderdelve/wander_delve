//! A scene to picture apart from the Land: objects, structures and slabs standing on nothing, such as a
//! template being saved, turning in its window.

use std::sync::Arc;

use wanderdelve_ground::DrawnTile;
use wanderdelve_render::ground::TileSource;
use wanderdelve_render::ground::tiles::{GhostSlab, GhostStructure, PlacedObject};
use wanderdelve_render::objects::Catalogue;
use wanderdelve_render::objects::images::Image;
use wanderdelve_render::objects::pictures::Picture;
use wanderdelve_render::objects::recipe::Recipe;

/// Objects, structures and slabs, drawn from `catalogue`, with no ground under them.
#[derive(Default)]
pub struct Scene {
    pub catalogue: Arc<Catalogue>,
    pub objects: Vec<PlacedObject>,
    pub structures: Vec<GhostStructure>,
    pub slabs: Vec<GhostSlab>,
}

impl TileSource for Scene {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<DrawnTile> {
        None
    }

    fn ghost_objects(&self) -> Vec<PlacedObject> {
        self.objects.clone()
    }

    fn ghost_structures(&self) -> Vec<GhostStructure> {
        self.structures.clone()
    }

    fn ghost_slabs(&self) -> Vec<GhostSlab> {
        self.slabs.clone()
    }

    fn object_recipe(&self, kind: &str) -> Option<Arc<Recipe>> {
        self.catalogue.recipes.get(kind).cloned()
    }

    fn object_set(&self, name: &str) -> Vec<String> {
        self.catalogue.sets.get(name).cloned().unwrap_or_default()
    }

    fn object_image(&self, id: &str) -> Option<Arc<Image>> {
        self.catalogue.images.get(id).cloned()
    }

    fn object_picture(&self, key: &str) -> Option<Arc<Picture>> {
        self.catalogue.pictures.get(key).cloned()
    }
}

/// Where to aim at points `points`, [x, y, z] ft, and how much to fit to see them all, ft.
pub fn framing(points: &[[f64; 3]]) -> ([f32; 3], f32) {
    if points.is_empty() {
        return ([0.0; 3], 8.0);
    }
    let lo = points.iter().fold([f64::MAX; 3], |m, p| {
        [m[0].min(p[0]), m[1].min(p[1]), m[2].min(p[2])]
    });
    let hi = points.iter().fold([f64::MIN; 3], |m, p| {
        [m[0].max(p[0]), m[1].max(p[1]), m[2].max(p[2])]
    });
    let aim = [0, 1, 2].map(|k| ((lo[k] + hi[k]) / 2.0) as f32);
    let size = (hi[0] - lo[0]).hypot(hi[2] - lo[2]).max(hi[1] - lo[1]).max(8.0) as f32;
    (aim, size)
}

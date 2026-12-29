//! Built objects: their definitions, from assets packages such as stock-objects and stock-objects
//! (`recipe.rs`), the primitives they're made of (`primitives.rs`) and their meshes (`build.rs`).

pub mod build;
pub mod cards;
pub mod clouds;
pub mod csg;
pub mod decals;
pub mod flowing;
pub mod images;
pub mod leafsets;
pub mod lettering;
pub mod lofi;
pub mod pictures;
pub mod primitives;
pub mod recipe;
pub mod seen;
pub mod tiled;
pub mod tubes;
pub mod yours;

use std::collections::HashMap;
use std::sync::Arc;

use images::Image;
use pictures::Picture;
use recipe::Recipe;
use wanderdelve_ground::platter::Platters;
use wanderdelve_ground::{DrawnTile, Placement, Slab, Structure};
use wanderdelve_source::package::Package;
use wanderdelve_source::set::PackageSet;

use crate::ground::caves::CaveVertex;
use crate::ground::loader::Shared;
use crate::ground::tiles::{CaveNetwork, PlacedObject, TileSource};

/// The object definitions a package has, by id. One that doesn't read is
/// left out, and the rest are drawn.
pub(crate) fn recipes(package: &Package) -> HashMap<String, Recipe> {
    package
        .assets
        .of("objects")
        .filter_map(|(id, asset)| match Recipe::parse(&asset.bytes) {
            Ok(recipe) => Some((id.to_string(), recipe)),
            Err(e) => {
                tracing::warn!("{}: object {id} isn't drawn: {e}", package.manifest.slug);
                None
            }
        })
        .collect()
}

/// The kinds of built object there are to draw, by kind, `<slug>:<id>`, and the pictures they
/// wear, from the packages read, and Linkstones' holders.
#[derive(Debug, Default, Clone)]
pub struct Catalogue {
    pub recipes: HashMap<String, Arc<Recipe>>,
    /// The barks and sheets they wear, by key, `bark:<name>` or `sheet:<name>`.
    pub pictures: HashMap<String, Arc<Picture>>,
    /// The images they tile over their pieces and lay on their faces, by id.
    pub images: HashMap<String, Arc<Image>>,
    /// The kinds in each variant set, `<slug>:<collection>/<set>` as their metadata puts them, in
    /// order of id.
    pub sets: HashMap<String, Vec<String>>,
}

impl Catalogue {
    /// The kinds of asset it reads.
    pub const KINDS: [&str; 4] = ["objects", "images", "barks", "sheets"];

    /// The object definitions, pictures and images in set `set`'s packages, reading only those
    /// kinds of asset.
    pub fn read(set: &PackageSet) -> anyhow::Result<Catalogue> {
        let mut out = Catalogue::default();
        use wanderdelve_world::linkstones::{built_in, built_in_kinds};
        for kind in built_in_kinds() {
            let recipe = Recipe::parse(built_in(kind).unwrap_or_default().as_bytes())?;
            out.recipes.insert(kind.to_string(), Arc::new(recipe));
        }
        for member in set.members() {
            let package = Package {
                assets: set.assets(member.slug(), &Self::KINDS)?,
                ..Package::new(member.manifest.clone())
            };
            for (id, asset) in package.assets.of("objects") {
                if let Some(set) = wanderdelve_source::assets::set_name(&asset.meta) {
                    let kinds = out.sets.entry(format!("{}:{set}", member.slug())).or_default();
                    kinds.push(format!("{}:{id}", member.slug()));
                    kinds.sort();
                }
            }
            for (id, recipe) in recipes(&package) {
                let recipe = Arc::new(recipe);
                out.recipes.insert(format!("{}:{id}", member.slug()), recipe);
            }
            for (key, picture) in pictures::pictures(&package)? {
                out.pictures.insert(key, Arc::new(picture));
            }
            for (id, image) in images::images(&package)? {
                out.images.insert(id, Arc::new(image));
            }
        }
        Ok(out)
    }

    /// How many triangles `recipe` is drawn with, wearing this catalogue's pictures and images: its
    /// plain and pictured pieces, the images and signs on them, its flowing surfaces, and two for
    /// each puff of its clouds.
    pub fn triangles(&self, recipe: &Recipe) -> usize {
        let uses = |key: &str| self.pictures.get(key).map(|p| p.use_);
        let has = |id: &str| self.images.contains_key(id);
        let recipe = &*pictures::bare_where_missing(recipe, &uses);
        let mut corners = build::object_mesh(recipe, &[]).map_or(0, |m| m.positions.len());
        let mut add = |n: usize| corners += n;
        for s in pictures::picture_sets(recipe, &[], &uses) {
            add(s.positions.len());
        }
        for s in tiled::tiled_sets(recipe, &has) {
            add(s.positions.len());
        }
        for s in decals::decal_sets(recipe, &has) {
            add(s.positions.len());
        }
        for s in decals::sign_sets(recipe, &recipe.colors(&[]), &Default::default()) {
            add(s.positions.len());
        }
        for (_, surface) in flowing::flowing_sets(recipe, &[]) {
            add(surface.len());
        }
        for (_, puffs) in clouds::cloud_sets(recipe, &[]) {
            add(puffs.len() * 6);
        }
        corners / 3
    }

    /// This catalogue with package `slug`'s objects known by bare id too, as that package names
    /// its own: a World's catalogue.
    pub fn owned_by(&self, slug: &str) -> Catalogue {
        let mut out = self.clone();
        let prefix = format!("{slug}:");
        for (key, recipe) in &self.recipes {
            if let Some(id) = key.strip_prefix(&prefix) {
                out.recipes.insert(id.to_string(), recipe.clone());
            }
        }
        out
    }
}

/// A source of tiles with the object definitions in a catalogue.
pub struct WithObjects {
    pub inner: Shared,
    pub catalogue: Arc<Catalogue>,
    /// Paint's textures, from the same packages.
    pub grounds: Arc<crate::ground::textures::GroundTextures>,
    /// What only you see, in play.
    pub yours: Option<Arc<yours::Yours>>,
    /// How its caves are drawn.
    pub caves_as: crate::ground::caves::CavesAs,
}

impl TileSource for WithObjects {
    fn has_outside(&self) -> bool {
        self.inner.has_outside()
    }
    fn tile(&self, tx: i64, tz: i64) -> Option<DrawnTile> {
        self.inner.tile(tx, tz)
    }
    fn platters(&self) -> Platters {
        self.inner.platters()
    }
    fn far_tiles(&self) -> Vec<(i64, i64)> {
        self.inner.far_tiles()
    }
    fn far_changed(&self) -> Vec<(i64, i64)> {
        self.inner.far_changed()
    }
    fn caves(&self) -> Vec<CaveNetwork> {
        self.inner.caves()
    }
    fn caves_version(&self) -> u64 {
        self.inner.caves_version()
    }
    fn cave_mesh(&self, slug: &str) -> Option<Vec<CaveVertex>> {
        let mesh = self.inner.cave_mesh(slug)?;
        Some(crate::ground::caves::floors_only(mesh, self.caves_as))
    }
    fn cave_theme_at(&self, at: [f64; 3]) -> Option<wanderdelve_ground::cave_themes::CaveTheme> {
        self.inner.cave_theme_at(at)
    }
    fn cave_decals(&self, slug: &str) -> Vec<crate::ground::cave_decals::Decal> {
        self.inner.cave_decals(slug)
    }
    fn mouth_rock(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::MouthRock> {
        self.inner.mouth_rock(tx, tz)
    }
    fn cave_water(&self, tile: (i64, i64)) -> Vec<([f64; 2], wanderdelve_ground::cave_pools::Wet)> {
        self.inner.cave_water(tile)
    }
    fn cave_falls(&self, tile: (i64, i64)) -> Vec<wanderdelve_ground::cave_pools::Fall> {
        self.inner.cave_falls(tile)
    }
    fn cave_floors(
        &self,
        tile: (i64, i64),
        each: &mut dyn FnMut(&wanderdelve_ground::cave_themes::CaveTheme, &wanderdelve_ground::CaveBake),
    ) {
        self.inner.cave_floors(tile, each)
    }
    fn cave_entrances(&self) -> Arc<Vec<wanderdelve_ground::CaveEntrance>> {
        self.inner.cave_entrances()
    }
    fn plate_slabs(&self, px: i64, pz: i64) -> Vec<Slab> {
        self.inner.plate_slabs(px, pz)
    }
    fn plate_structures(&self, px: i64, pz: i64) -> Vec<(Placement, Arc<Structure>)> {
        self.inner.plate_structures(px, pz)
    }
    fn ground_textures(&self) -> Option<Arc<crate::ground::textures::GroundTextures>> {
        Some(self.grounds.clone())
    }
    fn ground_height(&self, x: f64, z: f64) -> Option<f64> {
        self.inner.ground_height(x, z)
    }
    fn water_level(&self, x: f64, z: f64) -> Option<f64> {
        self.inner.water_level(x, z)
    }
    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<PlacedObject> {
        let mut placed = self.inner.placed_objects(tx, tz);
        if let Some(yours) = &self.yours {
            yours.over(tx, tz, &mut placed);
        }
        placed
    }
    fn ghost_objects(&self) -> Vec<PlacedObject> {
        self.inner.ghost_objects()
    }
    fn ghosts_changed(&self) -> bool {
        self.inner.ghosts_changed()
    }
    fn ghost_structures(&self) -> Vec<crate::ground::tiles::GhostStructure> {
        self.inner.ghost_structures()
    }
    fn ghost_structures_changed(&self) -> bool {
        self.inner.ghost_structures_changed()
    }
    fn ghost_slabs(&self) -> Vec<crate::ground::tiles::GhostSlab> {
        self.inner.ghost_slabs()
    }
    fn ghost_slabs_changed(&self) -> bool {
        self.inner.ghost_slabs_changed()
    }
    fn changed(&self) -> Vec<(i64, i64)> {
        self.inner.changed()
    }
    fn plates_changed(&self) -> Vec<(i64, i64)> {
        self.inner.plates_changed()
    }
    fn objects_changed(&self) -> Vec<(i64, i64)> {
        let mut changed = self.inner.objects_changed();
        changed.extend(self.yours.iter().flat_map(|y| y.objects_changed()));
        changed
    }

    fn clutter_changed(&self) -> Vec<(i64, i64)> {
        self.inner.clutter_changed()
    }

    fn lights_changed(&self) -> Vec<(i64, i64)> {
        let mut changed = self.inner.lights_changed();
        changed.extend(self.yours.iter().flat_map(|y| y.lights_changed()));
        changed
    }

    fn structures_version(&self) -> u64 {
        self.inner.structures_version()
    }
    fn tile_things(&self, tx: i64, tz: i64) -> Vec<wanderdelve_ground::Thing> {
        let mut things = self.inner.tile_things(tx, tz);
        if let Some(yours) = &self.yours {
            yours.there(tx, tz, &mut things);
        }
        things
    }
    fn cave_air(&self, x: f64, z: f64) -> Vec<[f64; 2]> {
        self.inner.cave_air(x, z)
    }
    fn near_caves(&self, x: f64, z: f64) -> bool {
        self.inner.near_caves(x, z)
    }
    fn object_recipe(&self, kind: &str) -> Option<Arc<Recipe>> {
        if let Some(lit) = kind.strip_suffix(yours::OUT) {
            return self.object_recipe(lit).map(|r| Arc::new(r.out()));
        }
        self.catalogue
            .recipes
            .get(kind)
            .cloned()
            .or_else(|| self.inner.object_recipe(kind))
    }
    fn object_set(&self, name: &str) -> Vec<String> {
        match self.catalogue.sets.get(name) {
            Some(kinds) => kinds.clone(),
            None => self.inner.object_set(name),
        }
    }
    fn object_image(&self, id: &str) -> Option<Arc<Image>> {
        self.catalogue
            .images
            .get(id)
            .cloned()
            .or_else(|| self.inner.object_image(id))
    }
    fn object_picture(&self, key: &str) -> Option<Arc<Picture>> {
        self.catalogue
            .pictures
            .get(key)
            .cloned()
            .or_else(|| self.inner.object_picture(key))
    }
}

#[cfg(test)]
mod catalogue_tests;
#[cfg(test)]
mod clouds_tests;
#[cfg(test)]
mod flowing_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod yours_tests;

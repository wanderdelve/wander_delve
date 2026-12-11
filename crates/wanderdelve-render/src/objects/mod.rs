//! Built objects: their definitions, from assets packages such as stock-objects and stock-trees
//! (`recipe.rs`), the primitives they're made of (`primitives.rs`) and their meshes (`build.rs`).

pub mod build;
pub mod cards;
pub mod csg;
pub mod decals;
pub mod images;
pub mod leafsets;
pub mod lettering;
pub mod lofi;
pub mod pictures;
pub mod primitives;
pub mod recipe;
pub mod tiled;
pub mod tubes;

use std::collections::HashMap;
use std::sync::Arc;

use images::Image;
use pictures::Picture;
use recipe::Recipe;
use wanderdelve_ground::platter::Platters;
use wanderdelve_ground::{DrawnTile, Placement, Slab, Structure};
use wanderdelve_source::package::Package;
use wanderdelve_source::set::PackageSet;
use wanderdelve_world::files::Files;

use crate::ground::caves::CaveVertex;
use crate::ground::loader::Shared;
use crate::ground::tiles::{CaveNetwork, PlacedObject, TileSource};

/// The object definitions a package has, by id, placed as `built:<id>`. One that doesn't read is
/// left out, and the rest are drawn.
pub fn recipes(package: &Package) -> HashMap<String, Recipe> {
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

/// The kinds of built object there are to draw, by kind, `<slug>:<id>` and `built:<id>` (as world
/// files and the built-in data name them), and the pictures they
/// wear: from the packages read, a later one's in place of an earlier one's, and from the world,
/// its own in place of a package's.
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
        for member in set.members() {
            let package = Package {
                assets: set.assets(member.slug(), &Self::KINDS)?,
                ..Package::new(member.manifest.clone())
            };
            for (id, asset) in package.assets.of("objects") {
                let field = |f: &str| asset.meta.get(f).and_then(serde_json::Value::as_str);
                if let (Some(collection), Some(set)) = (field("collection"), field("set")) {
                    let name = format!("{}:{collection}/{set}", member.slug());
                    let kinds = out.sets.entry(name).or_default();
                    kinds.push(format!("{}:{id}", member.slug()));
                    kinds.sort();
                }
            }
            for (id, recipe) in recipes(&package) {
                let recipe = Arc::new(recipe);
                out.recipes
                    .insert(format!("{}:{id}", member.slug()), recipe.clone());
                out.recipes.insert(format!("built:{id}"), recipe);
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

    /// This catalogue with package `slug`'s objects known by bare id too, as that package names
    /// its own: a package World's catalogue.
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

    /// This catalogue with world `files`' own kinds added, each in place of a package's of the
    /// same id: its built objects (`objects/<id>.json`) and the images they wear
    /// (`textures/<id>.json`).
    pub fn with_world(&self, files: &Files) -> anyhow::Result<Catalogue> {
        let mut out = self.clone();
        for (id, bytes) in world_files(files, "objects")? {
            // The game server's sizes of the world's kinds, not a kind.
            if id == "kinds" {
                continue;
            }
            let recipe = Recipe::parse(&bytes).map_err(|e| anyhow::anyhow!("objects/{id}.json: {e}"))?;
            out.recipes.insert(format!("built:{id}"), Arc::new(recipe));
        }
        for (id, bytes) in world_files(files, "textures")? {
            let image: Image =
                serde_json::from_slice(&bytes).map_err(|e| anyhow::anyhow!("textures/{id}.json: {e}"))?;
            out.images.insert(id, Arc::new(image));
        }
        Ok(out)
    }
}

/// The JSON files right in folder `dir` of a world, each by its name less `.json`, with its bytes.
fn world_files(files: &Files, dir: &str) -> anyhow::Result<Vec<(String, Vec<u8>)>> {
    let mut out = Vec::new();
    for path in files.list(dir)? {
        let Some(id) = path
            .strip_prefix(&format!("{dir}/"))
            .and_then(|name| name.strip_suffix(".json"))
        else {
            continue;
        };
        if let Some(bytes) = files.read(&path)? {
            out.push((id.to_string(), bytes));
        }
    }
    Ok(out)
}

/// A source of tiles with the object definitions in a catalogue.
pub struct WithObjects {
    pub inner: Shared,
    pub catalogue: Arc<Catalogue>,
    /// Paint's textures, from the same packages.
    pub grounds: Arc<crate::ground::textures::GroundTextures>,
}

impl TileSource for WithObjects {
    fn tile(&self, tx: i64, tz: i64) -> Option<DrawnTile> {
        self.inner.tile(tx, tz)
    }
    fn platters(&self) -> Platters {
        self.inner.platters()
    }
    fn caves(&self) -> Vec<CaveNetwork> {
        self.inner.caves()
    }
    fn cave_mesh(&self, slug: &str) -> Option<Vec<CaveVertex>> {
        self.inner.cave_mesh(slug)
    }
    fn mouth_rock(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::MouthRock> {
        self.inner.mouth_rock(tx, tz)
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
        self.inner.placed_objects(tx, tz)
    }
    fn tile_things(&self, tx: i64, tz: i64) -> Vec<wanderdelve_ground::Thing> {
        self.inner.tile_things(tx, tz)
    }
    fn cave_air(&self, x: f64, z: f64) -> Vec<[f64; 2]> {
        self.inner.cave_air(x, z)
    }
    fn near_caves(&self, x: f64, z: f64) -> bool {
        self.inner.near_caves(x, z)
    }
    fn object_recipe(&self, kind: &str) -> Option<Arc<Recipe>> {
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
mod tests;

//! The editor's terrain as the renderer draws it: heights, still water, each cell's biome and the
//! paint on it with its textures, the trees and objects placed on it, and its caves, and the tiles and caves it changed
//! drawn again, and ghosts: objects, structures and slabs shown but not placed, such as the one
//! under the pointer. An object whose kind no package has is drawn as a pink box.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use wanderdelve_edit::drawn_caves::DrawnCave;
use wanderdelve_edit::growing::Objects;
use wanderdelve_edit::terrain::{Draws, Terrain};
use wanderdelve_ground::{Biomes, CaveEntrance, DrawnTile, Placement, Structure, Thing};
use wanderdelve_render::ground::TileSource;
use wanderdelve_render::ground::caves::{CaveVertex, CavesAs, floors_only};
use wanderdelve_render::ground::textures::GroundTextures;
use wanderdelve_render::ground::tiles::{
    CaveNetwork, GhostSlab, GhostStructure, PlacedObject, join_mesh, mesh_on,
};
use wanderdelve_render::objects::Catalogue;
use wanderdelve_render::objects::images::Image;
use wanderdelve_render::objects::pictures::Picture;
use wanderdelve_render::objects::recipe::Recipe;
use wanderdelve_render::structures::fittings::built_into_tile;
use wanderdelve_source::placements::Placement as Placed;

use super::footing::things_in;

/// The kind a placement whose kind no package has is drawn as.
pub const MISSING: &str = "~missing";
/// How big the box a missing kind's drawn as is, ft.
const MISSING_FT: f64 = 2.0;

/// The pink box a missing kind's drawn as, standing on its foot.
fn missing_box() -> Arc<Recipe> {
    static BOX: std::sync::OnceLock<Arc<Recipe>> = std::sync::OnceLock::new();
    BOX.get_or_init(|| {
        let half = MISSING_FT / 2.0;
        let json = serde_json::json!({
            "palette": [{ "color": "#ff40c0" }],
            "pieces": [{ "type": "box", "size": [MISSING_FT, MISSING_FT, MISSING_FT], "at": [0.0, half, 0.0] }],
        });
        Arc::new(serde_json::from_value(json).expect("the missing kind's box"))
    })
    .clone()
}

/// What the trees and objects are drawn from: their definitions, their kinds' sizes, and the
/// package whose bare ids the placements use; and the textures paint's drawn with.
pub struct Drawn {
    pub grounds: Arc<GroundTextures>,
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
    /// The objects shown but not placed, and whether they've changed since the renderer asked.
    ghosts: Mutex<Vec<Placed>>,
    ghosts_changed: AtomicBool,
    /// The structures shown but not placed, the same.
    ghost_structures: Mutex<Vec<GhostStructure>>,
    ghost_structures_changed: AtomicBool,
    /// The slabs shown but not made, the same.
    ghost_slabs: Mutex<Vec<GhostSlab>>,
    ghost_slabs_changed: AtomicBool,
    /// Whether caves are drawn as the blocks they're made of, not as they're played.
    blocks: AtomicBool,
    /// Whether caves are drawn as only their floors, which goes before the blocks: CavesAs, as
    /// its number.
    floors: AtomicU8,
}

impl Tiles {
    pub fn of(terrain: Arc<Terrain>) -> Tiles {
        Tiles {
            terrain,
            biomes: Mutex::new(Arc::new(Biomes::default())),
            drawn: Mutex::new(None),
            ghosts: Mutex::new(Vec::new()),
            ghosts_changed: AtomicBool::new(false),
            ghost_structures: Mutex::new(Vec::new()),
            ghost_structures_changed: AtomicBool::new(false),
            ghost_slabs: Mutex::new(Vec::new()),
            ghost_slabs_changed: AtomicBool::new(false),
            blocks: AtomicBool::new(false),
            floors: AtomicU8::new(0),
        }
    }

    /// Draws the trees and objects placed from `drawn`, every tile again.
    pub fn set_objects(&self, drawn: Drawn) {
        *self.drawn.lock().expect("the editor's objects") = Some(Arc::new(drawn));
        self.terrain.touch_all();
    }

    /// Draws caves as the 4 ft blocks they're made of, or as they're played.
    pub fn show_blocks(&self, blocks: bool) {
        self.blocks.store(blocks, Ordering::Relaxed);
    }

    /// Draws caves as only their floors, or as they're played or as blocks.
    pub fn show_floors(&self, how: CavesAs) {
        let n = match how {
            CavesAs::Played => 0,
            CavesAs::Floors => 1,
            CavesAs::Walkable => 2,
        };
        self.floors.store(n, Ordering::Relaxed);
    }

    /// How the caves' floors are drawn.
    fn floors(&self) -> CavesAs {
        match self.floors.load(Ordering::Relaxed) {
            1 => CavesAs::Floors,
            2 => CavesAs::Walkable,
            _ => CavesAs::Played,
        }
    }

    /// `version` of a cave, apart for how it's drawn.
    fn as_drawn(&self, version: u64) -> u64 {
        let floors = u64::from(self.floors.load(Ordering::Relaxed));
        (version * 3 + floors) * 2 + u64::from(self.blocks.load(Ordering::Relaxed))
    }

    /// Shows `ghosts`, in place of those shown before.
    pub fn set_ghosts(&self, ghosts: Vec<Placed>) {
        let mut shown = self.ghosts.lock().expect("the editor's ghosts");
        if *shown != ghosts {
            *shown = ghosts;
            self.ghosts_changed.store(true, Ordering::Relaxed);
        }
    }

    /// Shows structures `ghosts`, in place of those shown before.
    pub fn set_ghost_structures(&self, ghosts: Vec<GhostStructure>) {
        let mut shown = self
            .ghost_structures
            .lock()
            .expect("the editor's ghost structures");
        let same = |a: &GhostStructure, b: &GhostStructure| {
            a.placement == b.placement && a.clash == b.clash && Arc::ptr_eq(&a.plan, &b.plan)
        };
        if shown.len() != ghosts.len() || !shown.iter().zip(&ghosts).all(|(a, b)| same(a, b)) {
            *shown = ghosts;
            self.ghost_structures_changed.store(true, Ordering::Relaxed);
        }
    }

    /// Shows slabs `ghosts`, in place of those shown before.
    pub fn set_ghost_slabs(&self, ghosts: Vec<GhostSlab>) {
        let mut shown = self.ghost_slabs.lock().expect("the editor's ghost slabs");
        if *shown != ghosts {
            *shown = ghosts;
            self.ghost_slabs_changed.store(true, Ordering::Relaxed);
        }
    }

    /// What placement `p` is drawn as, None where it's off the ground.
    fn drawn_as(&self, drawn: &Drawn, p: &Placed) -> Option<PlacedObject> {
        let stand = drawn.objects.stand(&self.terrain, &drawn.slug, p)?;
        let (kind, height) = match drawn.catalogue.recipes.contains_key(&stand.kind) {
            true => (stand.kind.clone(), drawn.objects.height(&stand.kind)),
            false => (MISSING.to_string(), MISSING_FT),
        };
        let (looks, night) = Thing::own_looks(p);
        Some(PlacedObject {
            height,
            kind,
            at: [p.x(), stand.foot, p.z()],
            yaw: p.turn.to_radians(),
            tilt: p.tilt.to_radians(),
            spin: p.spin.to_radians(),
            scale: stand.scale,
            looks,
            night,
            only_for: None,
        })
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

    fn far_tiles(&self) -> Vec<(i64, i64)> {
        self.terrain.tiles()
    }

    fn far_changed(&self) -> Vec<(i64, i64)> {
        self.terrain.take_changed_for(Draws::Far)
    }

    fn objects_changed(&self) -> Vec<(i64, i64)> {
        self.terrain.take_changed_for(Draws::Objects)
    }

    fn clutter_changed(&self) -> Vec<(i64, i64)> {
        self.terrain.take_changed_for(Draws::Clutter)
    }

    fn lights_changed(&self) -> Vec<(i64, i64)> {
        self.terrain.take_changed_for(Draws::Lights)
    }

    fn structures_version(&self) -> u64 {
        self.terrain.structure_edits()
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

    fn bare_joins(&self) -> Vec<Vec<[f64; 2]>> {
        self.terrain
            .bare_joins()
            .iter()
            .flat_map(|p| p.bare_rings())
            .collect()
    }

    fn caves(&self) -> Vec<CaveNetwork> {
        let caves = self.terrain.caves();
        let network = |c: &Arc<DrawnCave>| CaveNetwork {
            slug: c.slug.clone(),
            bounds: c.air.bounds.map(|v| v as f32),
            version: self.as_drawn(c.version()),
        };
        let joins = self.terrain.cave_joins();
        let joins = joins
            .iter()
            .map(|j| CaveNetwork::of_join(&j.piece, self.as_drawn(j.version)));
        caves.iter().map(network).chain(joins).collect()
    }

    fn caves_version(&self) -> u64 {
        self.as_drawn(self.terrain.caves_version())
    }

    fn cave_theme_at(&self, at: [f64; 3]) -> Option<wanderdelve_ground::cave_themes::CaveTheme> {
        let caves = self.terrain.caves();
        let in_box = wanderdelve_render::ground::tiles::in_box;
        let cave = caves
            .iter()
            .find(|c| in_box(c.air.bounds.map(|v| v as f32), at))?;
        Some(cave.themed().theme_at(at).clone())
    }

    fn cave_decals(&self, slug: &str) -> Vec<wanderdelve_render::ground::cave_decals::Decal> {
        let caves = self.terrain.caves();
        let Some(cave) = caves.iter().find(|c| c.slug == slug) else {
            return Vec::new();
        };
        cave.decals
            .iter()
            .filter_map(wanderdelve_render::ground::cave_decals::drawn)
            .collect()
    }

    fn cave_mesh(&self, slug: &str) -> Option<Vec<CaveVertex>> {
        let floors = self.floors();
        let joins = self.terrain.cave_joins();
        if let Some(j) = joins.iter().find(|j| j.piece.join.drawn_name() == slug) {
            return Some(floors_only(join_mesh(self, &j.piece, &j.theme), floors));
        }
        let caves = self.terrain.caves();
        let cave = caves.iter().find(|c| c.slug == slug)?;
        let in_mouth = |x, z| self.terrain.in_mouth(x, z);
        if floors != CavesAs::Played {
            let bake = cave.cut_bake();
            return Some(floors_only(
                mesh_on(self, &in_mouth, bake.meshes(), &cave.themed()),
                floors,
            ));
        }
        if self.blocks.load(Ordering::Relaxed) {
            let (corners, triangles) = cave.cut(cave.blocks(&self.terrain));
            let blocks = std::iter::once((&corners[..], &triangles[..]));
            return Some(mesh_on(self, &in_mouth, blocks, &cave.themed()));
        }
        let bake = cave.cut_bake();
        let backs = cave.backs(&bake);
        let backs = std::iter::once((&backs.0[..], &backs.1[..]));
        Some(mesh_on(
            self,
            &in_mouth,
            bake.meshes().chain(backs),
            &cave.themed(),
        ))
    }

    fn cave_water(&self, tile: (i64, i64)) -> Vec<([f64; 2], wanderdelve_ground::cave_pools::Wet)> {
        let caves = self.terrain.caves();
        caves
            .iter()
            .filter(|c| !c.pools.is_empty() && c.reaches(tile))
            .flat_map(|c| wanderdelve_render::ground::tiles::in_tile(&c.pools, tile))
            .collect()
    }

    fn cave_falls(&self, tile: (i64, i64)) -> Vec<wanderdelve_ground::cave_pools::Fall> {
        let caves = self.terrain.caves();
        caves
            .iter()
            .filter(|c| !c.pools.is_empty() && c.reaches(tile))
            .flat_map(|c| wanderdelve_render::ground::tiles::falls_in_tile(&c.pools, tile))
            .collect()
    }

    fn cave_floors(
        &self,
        tile: (i64, i64),
        each: &mut dyn FnMut(&wanderdelve_ground::cave_themes::CaveTheme, &wanderdelve_ground::CaveBake),
    ) {
        for cave in self.terrain.caves().iter() {
            if !cave.theme.clutter.is_empty() && cave.reaches(tile) {
                each(&cave.theme, cave.bake());
            }
        }
    }

    fn cave_entrances(&self) -> Arc<Vec<CaveEntrance>> {
        let caves = self.terrain.caves();
        Arc::new(caves.iter().flat_map(|c| c.entrances.clone()).collect())
    }

    fn cave_air(&self, x: f64, z: f64) -> Vec<[f64; 2]> {
        self.terrain.cave_air(x, z)
    }

    fn near_caves(&self, x: f64, z: f64) -> bool {
        self.terrain.near_caves(x, z)
    }

    fn ground_textures(&self) -> Option<Arc<GroundTextures>> {
        Some(self.drawn()?.grounds.clone())
    }

    fn water_level(&self, x: f64, z: f64) -> Option<f64> {
        self.terrain.water_at(x, z)
    }

    fn tile_things(&self, tx: i64, tz: i64) -> Vec<Thing> {
        let Some(drawn) = self.drawn() else {
            return Vec::new();
        };
        things_in(&self.terrain, &drawn.objects, &drawn.slug, (tx, tz), |_, _| true)
    }

    fn ground_height(&self, x: f64, z: f64) -> Option<f64> {
        self.terrain.standing_height(x, z)
    }

    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<PlacedObject> {
        let Some(drawn) = self.drawn() else {
            return Vec::new();
        };
        let mut placed = self.terrain.placed_in(tx, tz);
        placed.extend(self.terrain.cave_objects_in(tx, tz));
        let mut out: Vec<_> = placed.iter().filter_map(|p| self.drawn_as(&drawn, p)).collect();
        out.extend(built_into_tile(self, (tx, tz), &drawn.slug));
        out
    }

    fn ghost_objects(&self) -> Vec<PlacedObject> {
        let Some(drawn) = self.drawn() else {
            return Vec::new();
        };
        let ghosts = self.ghosts.lock().expect("the editor's ghosts").clone();
        ghosts.iter().filter_map(|p| self.drawn_as(&drawn, p)).collect()
    }

    fn ghosts_changed(&self) -> bool {
        self.ghosts_changed.swap(false, Ordering::Relaxed)
    }

    fn ghost_structures(&self) -> Vec<GhostStructure> {
        self.ghost_structures
            .lock()
            .expect("the editor's ghost structures")
            .clone()
    }

    fn ghost_structures_changed(&self) -> bool {
        self.ghost_structures_changed.swap(false, Ordering::Relaxed)
    }

    fn ghost_slabs(&self) -> Vec<GhostSlab> {
        self.ghost_slabs.lock().expect("the editor's ghost slabs").clone()
    }

    fn ghost_slabs_changed(&self) -> bool {
        self.ghost_slabs_changed.swap(false, Ordering::Relaxed)
    }

    fn object_recipe(&self, kind: &str) -> Option<Arc<Recipe>> {
        if kind == MISSING {
            return Some(missing_box());
        }
        // A plan names the package's own objects bare.
        let drawn = self.drawn()?;
        let kind = wanderdelve_source::names::qualify(&drawn.slug, kind);
        drawn.catalogue.recipes.get(&kind).cloned()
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

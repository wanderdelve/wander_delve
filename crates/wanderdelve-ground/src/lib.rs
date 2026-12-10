//! A continent's ground as the game walks it, as /create's builder does (client/src/create/ground.js
//! Renditions): heights, water and biomes from its plate files, and the mouths caves open in it.
//! Off the tiles is sea. A port of the Go server's `internal/worlds` ground (ground.go and the files
//! beside it), checked on the same fixture world and what the client finds on it
//! (game-server/internal/worlds/testdata).

pub mod baking;
#[cfg(test)]
mod baking_tests;
pub mod biome_assets;
mod biomes;
mod cache;
mod cavemesh;
mod caves;
pub mod derived;
mod digits;
pub mod entrance_mouths;
#[cfg(test)]
mod entrance_mouths_tests;
mod error;
mod faces;
mod fill;
mod geom;
pub mod grid_tiles;
#[cfg(test)]
mod grid_tiles_tests;
mod kinds;
pub mod lootables;
mod meshopt;
pub mod mouths;
mod navfurniture;
mod navmesh;
mod navsearch;
mod objectmesh;
pub mod own;
pub mod paint;
#[cfg(test)]
mod paint_tests;
mod placements;
pub mod plate;
mod platemesh;
pub mod platter;
#[cfg(test)]
mod platter_tests;
pub mod questobjects;
pub mod road_cells;
#[cfg(test)]
mod road_cells_tests;
mod sample;
mod sight;
mod slabmesh;
mod slabs;
mod solids;
pub mod stations;
mod structures;
#[cfg(test)]
mod testworld;
mod things;
mod warm;

/// A tile as drawing needs it: its corner heights, its cells' terrains and water, and its paint.
#[derive(Clone, Debug)]
pub struct DrawnTile {
    /// The biomes its cells' terrains are among.
    pub biomes: Arc<Biomes>,
    /// `CELL_CORNERS` × `CELL_CORNERS` corner heights, row by row, feet.
    pub heights: Vec<f32>,
    /// Each cell's terrain, its place among the ground's biomes' terrains (`Ground::biomes`), row
    /// by row.
    pub terrain: Vec<u16>,
    /// The water's surface over each cell, NaN where it's dry; None for no water.
    pub level: Option<Vec<f32>>,
    /// Each cell's water type, an index into `WATER_TYPES`, and how it runs, (x, z) ft/s two to a
    /// cell, None where it's all still.
    pub kind: Vec<u8>,
    pub flow: Option<Vec<f32>>,
    /// Its paint, or None for a tile never painted.
    pub paint: Option<paint::Paint>,
    /// The cells cave mouths reach, drawn in pieces, or None where none do.
    pub mouth: Option<MouthPieces>,
    /// Each cell's road kind, 0 for none; None for no roads.
    pub road: Option<Vec<u8>>,
}

/// The cells of a tile that cave mouths reach, which are drawn in pieces in their place, leaving
/// out those inside the mouths.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MouthPieces {
    /// The cells, j * TILE_CELLS + i.
    pub cells: Vec<usize>,
    /// Their pieces outside the mouths, three corners a triangle, each [x, height, z] in feet from
    /// the tile's northwest corner.
    pub corners: Vec<[f32; 3]>,
}

pub use biomes::{BIOME_TERRAINS, Biome, BiomeWater, Biomes, Terrain, WATER_TYPES};
pub use caves::{
    BakeCrossing, BakeSpan, CAVE_ROCK, CaveBake, CaveBox, CaveEntrance, MOUTH_ROCK_FT, MouthRock, NetSpan,
    read_cave_bake,
};
pub use error::{Error, Result};
pub use kinds::{KindEntry, STOCK_KINDS};
pub use navsearch::{Entrance, Way, pull_taut};
pub use placements::Looks;
pub use plate::{CELL_CORNERS, CELL_FT, CHUNK_CELLS, PLATE_FT, PLATE_TILES, TILE_CELLS, TILE_FT};
pub use platemesh::{MeshEntry, MeshPiece, MeshSpot, MeshStep};
pub use sample::{SWIM_DEPTH, Sample, Stand, max_climb, mob_climb};
pub use sight::{RockAt, SIGHT_CHEST_FT, SightSolid, sight_clear};
pub use slabs::{SLAB_REACH_FT, Slab};
pub use solids::{ObjectSolid, PlacedSolid, SightCut, SolidBody, SolidPlacement, SolidRecipe};
pub use structures::{
    BalconyEdge, PLINTH_EDGE_FT, PlanEdge, PlinthStep, RoofEnd, RoofFace, RoofShape, STAIR_STEP_FT,
    STRUCTURE_THICKNESS_FT, SlopeFlight, SlopeShape, SlopeStep, StiltPosts, StructureLooks, balcony_edges,
    footprint_areas, footprint_holes, ground_top, grown_points, height_on, hull_facets, hull_thickness,
    outline_points, plinth_parts, roof_shape, slope_parts, slope_rails, stands_on_ground, stilt_posts,
    wall_height,
};
pub use structures::{
    Footprint, OpeningDoor, PlacedStructure, Placement, Plinth, PreparedStructure, Stilts, Structure,
    StructureConnection, StructureFloor, StructureHull, StructureLight, StructureObject, StructureOpening,
    StructureRoof, StructureRoom, StructureWall, Thing, WallPaint, place, prepare, read_placed_structures,
};
pub use things::Blocking;

use std::any::Any;
use std::collections::HashMap;
use std::sync::Arc;

use wanderdelve_world::files::Files;
use wanderdelve_world::source::Source;

use cache::Cache;
use faces::{face_height, face_slope, splits_down};
use kinds::Kinds;
use mouths::{PIECE_FT, TILE_PIECES, half_at, piece_face, triangle_corners};
use navfurniture::NavShut;
use navmesh::NavMesh;
use plate::{Tile, read_plate};
use slabs::read_placed;
use things::ThingBins;

/// The sea floor's height where there are no tiles.
pub const EMPTY_FT: f64 = -100.0;
/// How far up a walker steps onto a slab, and what's lower isn't in the way.
pub const STEP_FT: f64 = 2.5;
/// How high a mob steps up at once, and how wide a dip it steps across, whatever its size.
pub const MOB_STEP_FT: f64 = 4.0;
pub const MOB_GAP_FT: f64 = 4.0;

/// Sight starts this far over the feet of who's looking.
pub const SIGHT_EYE_FT: f64 = 5.0;

/// The heights over the feet a move is checked against slabs at: over a step, up to the eyes.
pub(crate) const BODY_HEIGHTS: [f64; 3] = [2.0, 3.5, 5.0];

/// One plate: its tiles, by their index in the plate, and the slabs its placed file holds.
#[derive(Default)]
struct Plate {
    tiles: HashMap<usize, Tile>,
    slabs: Vec<Slab>,
    /// The objects placed by hand that structures bring, and the heights they stand at, by index
    /// (Ground::object_y).
    objects: ThingBins,
    bottoms: Cache<u32, f64>,
    /// The structures reaching the plate.
    structures: Vec<Placement>,
}

/// One continent's ground, read a plate at a time as it's needed and kept. Many can ask at once.
pub struct Ground {
    source: Arc<Source>,
    continent: String,
    /// The biomes its cells store, read when first asked for.
    biomes: std::sync::OnceLock<Arc<Biomes>>,
    /// A package Land's slabs by plate, and its placed structures with the tiles they reach.
    land: Cache<(), Arc<LandPlaced>>,
    plates: Cache<(i64, i64), Option<Arc<Plate>>>,
    /// The platters read, None where there's no file.
    platters: Cache<(i64, i64), Option<Arc<platter::Platter>>>,
    /// The world's own objects' sizes (kinds.rs).
    kinds: Cache<(), Arc<Kinds>>,
    /// A package World's object kinds, as placements and records name them, by the key each is
    /// known by (`object_key`).
    object_keys: Cache<String, Option<String>>,
    /// A package World's objects by key: their sizes and solids, and their tags.
    objects: Cache<String, Option<fill::PackageObject>>,
    /// A package World's structure looks, read the first time a structure is.
    looks: std::sync::OnceLock<&'static StructureLooks>,
    /// What stands in each tile (fill.rs), by tile.
    filled: Cache<(i64, i64), Arc<ThingBins>>,
    /// The cave layout's networks with files (caves.rs).
    cave_index: Cache<(), Arc<Vec<caves::CaveBox>>>,
    cave_entrances: Cache<(), Arc<Vec<caves::CaveEntrance>>>,
    /// A package Land's cave networks, worked out once (caves.rs).
    land_caves: Cache<(), Arc<caves::LandCaves>>,
    /// Cave networks' bakes, by slug, None for none.
    bakes: Cache<String, Option<Arc<caves::CaveBake>>>,
    /// The objects placed in cave networks, by slug.
    /// A broken file's error is kept too, so it's read and reported once.
    cave_objects: Cache<String, Result<Arc<Vec<placements::Placement>>>>,
    /// By tile: whether it or one beside it has caves.
    caves_beside: Cache<(i64, i64), bool>,
    /// Structures' plans by id, None for one that can't be read.
    plans: Cache<String, Option<Arc<Structure>>>,
    /// Structures by id, prepared for walking on, None for one that can't be read.
    structures: Cache<String, Option<Arc<PreparedStructure>>>,
    /// Built objects by id: whether you can see through them (sight.rs).
    through: Cache<String, bool>,
    /// By plate: its caves' and slabs' navmesh (platemesh.rs), None for none.
    meshes: Cache<(i64, i64), Option<Arc<NavMesh>>>,
    /// Where derived data is kept on disk, and the key of the packages it's derived from.
    derived: std::sync::OnceLock<(derived::Cache, String)>,
    /// The doorways furniture closes (navfurniture.rs).
    shut: NavShut,
    /// What callers keep with the ground, by name (Ground::keep).
    kept: Cache<String, Arc<dyn Any + Send + Sync>>,
    /// Builds plates' meshes ahead of need, once started (warm.rs).
    warmer: warm::Warmer,
}

/// A Land's `biomes.json`: the biomes its cells store, by name, each at the place cells store it
/// by; null for a place no biome is at.
#[derive(serde::Deserialize)]
struct LandBiomes {
    biomes: Vec<Option<String>>,
}

/// What a package Land places across its plates: its slabs, each by the plate it's at, and its
/// placed structures, each with the tiles it reaches.
#[derive(Default)]
struct LandPlaced {
    slabs: HashMap<(i64, i64), Vec<Slab>>,
    structures: Vec<Placement>,
    /// Its roads and worn areas, which mark the cells they cover.
    roads: road_cells::RoadCells,
}

impl Ground {
    /// Continent `continent` of a world in old-format world files.
    pub fn new(files: Arc<Files>, continent: &str) -> Ground {
        Ground::of(Arc::new(Source::Files(files)), continent)
    }

    /// Continent `continent` of a world, from its world files or a package.
    pub fn of(source: Arc<Source>, continent: &str) -> Ground {
        Ground {
            source,
            continent: continent.to_string(),
            biomes: std::sync::OnceLock::new(),
            land: Cache::default(),
            plates: Cache::default(),
            platters: Cache::default(),
            kinds: Cache::default(),
            object_keys: Cache::default(),
            objects: Cache::default(),
            looks: std::sync::OnceLock::new(),
            filled: Cache::default(),
            cave_index: Cache::default(),
            cave_entrances: Cache::default(),
            land_caves: Cache::default(),
            bakes: Cache::default(),
            cave_objects: Cache::default(),
            caves_beside: Cache::default(),
            plans: Cache::default(),
            structures: Cache::default(),
            through: Cache::default(),
            meshes: Cache::default(),
            derived: std::sync::OnceLock::new(),
            shut: NavShut::default(),
            kept: Cache::default(),
            warmer: warm::Warmer::default(),
        }
    }

    /// Keeps what's derived from the ground in `cache`, under `key`, the packages it's made from
    /// (`derived::set_key`): read from there where it's been derived before. Only the first call
    /// counts.
    pub fn keep_derived(&self, cache: derived::Cache, key: String) {
        let _ = self.derived.set((cache, key));
    }

    /// What a caller keeps with the ground under `name`, made by `start` the first time it's asked
    /// for: a cache of its own, say, that lasts as long as the ground does.
    pub fn keep(
        &self,
        name: &str,
        start: impl FnOnce() -> Arc<dyn Any + Send + Sync>,
    ) -> Arc<dyn Any + Send + Sync> {
        let kept = self.kept.get(&name.to_string(), || Ok(start()));
        kept.unwrap_or_else(|_| unreachable!("making what's kept can't fail"))
    }

    /// Samples the ground at continent feet (x, z). Off the tiles is sea.
    pub fn at(&self, x: f64, z: f64) -> Result<Sample> {
        let mut s = Sample {
            ground: EMPTY_FT,
            water: f64::NAN,
            ..Default::default()
        };
        let mut face = self.face_at(x, z)?;
        // Inside a structure's footprint the ground isn't there to stand on: its floors are.
        let under = self.structures_near(x, z, 0.0)?;
        if under.iter().any(|st| st.in_footprint(x, z)) {
            face = None;
        }
        if let Some((h, slope)) = face {
            s.ground = h;
            s.steep = slope;
        }
        if let Some((level, kind)) = self.water_at(x, z)? {
            s.water = level;
            s.water_type = WATER_TYPES[(kind as usize).min(WATER_TYPES.len() - 1)];
        }
        if let Some((name, tags)) = self.biome_at(x, z)? {
            s.biome = name;
            s.biome_tags = tags;
        }
        if let Some((h, _)) = face {
            (s.floors, s.floor_slopes, s.open) = self.cave_floors(x, z, h)?;
        }
        // Every face a mob stands on, split by whether a character does.
        let (max, mob) = (max_climb(), mob_climb());
        let mut hold = |tops: Vec<f64>, slopes: Vec<f64>| {
            for (top, slope) in tops.into_iter().zip(slopes) {
                if slope <= max + 1e-9 {
                    s.footholds.push(top);
                } else {
                    s.steep_footholds.push(top);
                }
            }
        };
        let mut hulls = Vec::new();
        self.each_slab_near(x, z, 0.0, |slab| {
            let (tops, slopes) = slab.foothold_slopes(x, z, mob);
            hold(tops, slopes);
            hulls.extend(slab.hull_top(x, z));
        })?;
        s.hulls = hulls;
        for st in &under {
            let (tops, slopes) = st.foothold_slopes(x, z, mob);
            hold(tops, slopes);
        }
        // And objects' faces flat enough, a crate's top or a log's (solids.rs).
        self.each_solid_at(x, z, |solid| {
            let (tops, slopes) = solid.foothold_slopes(x, z, mob);
            hold(tops, slopes);
        })?;
        Ok(s)
    }

    /// The slabs plate (px, pz)'s placed file holds. Each reaches at most SLAB_REACH_FT from its
    /// plate.
    pub fn plate_slabs(&self, px: i64, pz: i64) -> Result<Vec<Slab>> {
        Ok(self.plate(px, pz)?.map(|p| p.slabs.clone()).unwrap_or_default())
    }

    /// The structures whose anchors are in plate (px, pz) that its placed file places, with their
    /// plans, so each is given by one plate: one the world hasn't got or can't read is left out.
    pub fn plate_structures(&self, px: i64, pz: i64) -> Result<Vec<(Placement, Arc<Structure>)>> {
        let Some(plate) = self.plate(px, pz)? else {
            return Ok(Vec::new());
        };
        let home = |v: f64| (v / PLATE_FT).floor() as i64;
        let mut out = Vec::new();
        for pl in &plate.structures {
            if (home(pl.at[0]), home(pl.at[2])) != (px, pz) {
                continue;
            }
            if let Some(plan) = self.plan(&pl.structure)? {
                out.push((pl.clone(), plan));
            }
        }
        Ok(out)
    }

    /// Runs `f` on each slab whose corners come within `by` feet of (x, z) across the ground.
    fn each_slab_near(&self, x: f64, z: f64, by: f64, mut f: impl FnMut(&Slab)) -> Result<()> {
        for p in self.plates_near(x, z, by + SLAB_REACH_FT * 2.0)? {
            for slab in p.slabs.iter().filter(|s| s.near(x, z, by)) {
                f(slab);
            }
        }
        Ok(())
    }

    /// The plates within `reach` of (x, z) that have anything.
    fn plates_near(&self, x: f64, z: f64, reach: f64) -> Result<Vec<Arc<Plate>>> {
        let (fx, tx) = (
            ((x - reach) / PLATE_FT).floor() as i64,
            ((x + reach) / PLATE_FT).floor() as i64,
        );
        let (fz, tz) = (
            ((z - reach) / PLATE_FT).floor() as i64,
            ((z + reach) / PLATE_FT).floor() as i64,
        );
        let mut out = Vec::new();
        for pz in fz..=tz {
            for px in fx..=tx {
                out.extend(self.plate(px, pz)?);
            }
        }
        Ok(out)
    }

    /// Plate (px, pz): its plate file and placed file, read the first time it's asked for, or None
    /// where it has neither.
    fn plate(&self, px: i64, pz: i64) -> Result<Option<Arc<Plate>>> {
        self.plates.get(&(px, pz), || {
            let files = match &*self.source {
                Source::Files(files) => files,
                Source::Package(package) => return self.package_plate(package, px, pz),
            };
            let name = format!("places/continents/{}/plates/{px}_{pz}.plate", self.continent);
            let placed_name = format!("places/continents/{}/placed/{px}_{pz}.json", self.continent);
            let ground = files.read(&name)?;
            let placed = files.read(&placed_name)?;
            if ground.is_none() && placed.is_none() {
                return Ok(None);
            }
            let mut p = Plate::default();
            if let Some(data) = ground {
                p.tiles = read_plate(&data, px, pz).map_err(|e| e.context(&name))?;
            }
            if let Some(data) = placed {
                p.slabs = read_placed(&data).map_err(|e| e.context(&placed_name))?;
                p.structures = read_placed_structures(&data).map_err(|e| e.context(&placed_name))?;
                // The structures bring their own objects, which stand in the way.
                let mut objects = Vec::new();
                for pl in &p.structures {
                    objects.extend(self.placed_objects(pl, px, pz)?);
                }
                p.objects = ThingBins::new(objects);
            }
            Ok(Some(Arc::new(p)))
        })
    }

    /// Platter (px, pz)'s renditions, read the first time it's asked for, or None where it has no
    /// file.
    pub fn platter(&self, px: i64, pz: i64) -> Result<Option<Arc<platter::Platter>>> {
        self.platters.get(&(px, pz), || {
            let name = format!("places/continents/{}/platters/{px}_{pz}.platter", self.continent);
            let Some(files) = self.files() else {
                return self.package_platter(px, pz);
            };
            match files.read(&name)? {
                Some(data) => Ok(Some(Arc::new(
                    platter::read_platter(&data).map_err(|e| e.context(&name))?,
                ))),
                None => Ok(None),
            }
        })
    }

    /// Every platter of the continent, by where it is, in order.
    pub fn platters(&self) -> Result<platter::Platters> {
        let dir = format!("places/continents/{}/platters", self.continent);
        let mut out = Vec::new();
        let Some(files) = self.files() else {
            let mut at: Vec<(i64, i64)> = self
                .package_chunks()
                .into_iter()
                .map(|(cx, cz)| platter::platter_of_plate(cx, cz).0)
                .collect();
            at.sort_unstable();
            at.dedup();
            for (qx, qz) in at {
                if let Some(platter) = self.platter(qx, qz)? {
                    out.push(((qx, qz), platter));
                }
            }
            return Ok(out);
        };
        for name in files.list(&dir)? {
            let Some(at) = name
                .rsplit('/')
                .next()
                .and_then(|file| file.strip_suffix(".platter"))
                .and_then(|stem| stem.split_once('_'))
                .and_then(|(px, pz)| Some((px.parse().ok()?, pz.parse().ok()?)))
            else {
                continue;
            };
            if let Some(platter) = self.platter(at.0, at.1)? {
                out.push((at, platter));
            }
        }
        Ok(out)
    }

    /// A package's platter (qx, qz), its renditions made from its chunks' tiles; None where it has
    /// no chunks.
    fn package_platter(&self, qx: i64, qz: i64) -> Result<Option<Arc<platter::Platter>>> {
        let Source::Package(package) = &*self.source else {
            return Ok(None);
        };
        let side = platter::PLATTER_PLATES;
        let mut out = platter::Platter::default();
        for pz in qz * side..(qz + 1) * side {
            for px in qx * side..(qx + 1) * side {
                let Some(chunk) = self.package_chunk(&package.folder, px, pz)? else {
                    continue;
                };
                let tiles = grid_tiles::tiles_of(&chunk, &[], px, pz);
                let renditions: HashMap<usize, platter::Rendition> = tiles
                    .iter()
                    .map(|(&k, tile)| (k, platter::tile_rendition(tile)))
                    .collect();
                let plate = platter::plate_rendition(|i, j| renditions.get(&(j * PLATE_TILES as usize + i)));
                for (k, r) in renditions {
                    let (tx, tz) = (
                        px * PLATE_TILES + k as i64 % PLATE_TILES,
                        pz * PLATE_TILES + k as i64 / PLATE_TILES,
                    );
                    out.tiles.insert(platter::platter_of(tx, tz).1, r);
                }
                if let Some(plate) = plate {
                    out.plates.insert(platter::platter_of_plate(px, pz).1, plate);
                }
            }
        }
        Ok((!out.plates.is_empty()).then(|| Arc::new(out)))
    }

    /// A package Land's ground chunks, (cx, cz) in order.
    pub(crate) fn package_chunks(&self) -> Vec<(i64, i64)> {
        let Source::Package(package) = &*self.source else {
            return Vec::new();
        };
        let dir = format!("lands/{}/ground", self.continent);
        let mut chunks: Vec<(i64, i64)> = package
            .folder
            .files(&dir)
            .unwrap_or_default()
            .iter()
            .filter_map(|f| match wanderdelve_source::land::chunk_name(f)? {
                ((x, z), "heights") => Some((x as i64, z as i64)),
                _ => None,
            })
            .collect();
        chunks.sort_unstable();
        chunks
    }

    /// A package Land's ground chunk (cx, cz), if it has one.
    pub(crate) fn package_chunk(
        &self,
        folder: &wanderdelve_source::files::Folder,
        cx: i64,
        cz: i64,
    ) -> Result<Option<wanderdelve_source::land::Chunk>> {
        wanderdelve_source::land::Ground::read_chunk(folder, &self.continent, cx as i32, cz as i32)
            .map_err(|e| Error::from(e).context(format!("{} chunk {cx}_{cz}", self.continent)))
    }

    /// Its world files, where the world is in them.
    pub(crate) fn files(&self) -> Option<&Arc<Files>> {
        self.source.files()
    }

    /// One of its world files, or None for a package, which keeps caves and platters its own way.
    pub(crate) fn file(&self, name: &str) -> Result<Option<Vec<u8>>> {
        match self.files() {
            Some(files) => Ok(files.read(name)?),
            None => Ok(None),
        }
    }

    /// The world's source.
    pub fn source(&self) -> &Arc<Source> {
        &self.source
    }

    /// Plate (px, pz) of a package: its chunk's tiles, and the slabs and structures there.
    fn package_plate(
        &self,
        package: &wanderdelve_world::source::PackageWorld,
        px: i64,
        pz: i64,
    ) -> Result<Option<Arc<Plate>>> {
        let (cx, cz) = (px as i32, pz as i32);
        let chunk = self.package_chunk(&package.folder, px, pz)?;
        let land = self.land_placed()?;
        let slabs = land.slabs.get(&(px, pz)).cloned().unwrap_or_default();
        let home = |t: &[i64; 2]| (t[0].div_euclid(PLATE_TILES), t[1].div_euclid(PLATE_TILES)) == (px, pz);
        let structures: Vec<Placement> = land
            .structures
            .iter()
            .filter(|pl| pl.tiles.iter().any(home))
            .cloned()
            .collect();
        if chunk.is_none() && slabs.is_empty() && structures.is_empty() {
            return Ok(None);
        }
        let mut p = Plate::default();
        if let Some(chunk) = chunk {
            let placed = wanderdelve_source::placements::Placements::read_chunk(
                &package.folder,
                &self.continent,
                cx,
                cz,
            )?;
            let caves = self.land_caves()?;
            p.tiles = grid_tiles::tiles_of(&chunk, &placed, px, pz);
            for (&index, tile) in p.tiles.iter_mut() {
                let (tx, tz) = (
                    px * PLATE_TILES + index as i64 % PLATE_TILES,
                    pz * PLATE_TILES + index as i64 / PLATE_TILES,
                );
                tile.road = land.roads.tile(tx, tz);
                if let Some(mouths) = caves.mouths.get(&(tx, tz)) {
                    tile.mouths = mouths.clone();
                    tile.holes = mouths::holes(&tile.mouths, tx, tz);
                    (tile.cut, tile.rim) = mouths::cut(&tile.mouths, tx, tz, &tile.holes);
                }
            }
        }
        let mut objects = Vec::new();
        for pl in &structures {
            objects.extend(self.placed_objects(pl, px, pz)?);
        }
        p.objects = ThingBins::new(objects);
        p.slabs = slabs;
        p.structures = structures;
        Ok(Some(Arc::new(p)))
    }

    /// A package Land's slabs and placed structures, read once.
    fn land_placed(&self) -> Result<Arc<LandPlaced>> {
        self.land.get(&(), || {
            let mut out = LandPlaced {
                roads: road_cells::RoadCells::read(
                    self.source.land_records(&self.continent, "roads"),
                    self.source.land_records(&self.continent, "worn"),
                ),
                ..LandPlaced::default()
            };
            for (id, v) in self.source.land_records(&self.continent, "slabs") {
                let slab = Slab::read(v).map_err(|e| Error::new(format!("slab {id}: {e}")))?;
                let home = (
                    (slab.at[0] / PLATE_FT).floor() as i64,
                    (slab.at[2] / PLATE_FT).floor() as i64,
                );
                out.slabs.entry(home).or_default().push(slab);
            }
            for (id, v) in self.source.land_records(&self.continent, "placed-structures") {
                let mut pl: Placement = serde_json::from_value(v)
                    .map_err(|e| Error::new(format!("placed structure {id}: {e}")))?;
                if let Some(prepared) = self.structure(&pl.structure)? {
                    pl.tiles = place(prepared, pl.at, pl.turn).tiles();
                }
                out.structures.push(pl);
            }
            Ok(Arc::new(out))
        })
    }

    /// What drawing needs of tile (tx, tz), or None where there's no tile.
    pub fn drawn_tile(&self, tx: i64, tz: i64) -> Result<Option<DrawnTile>> {
        let tile = self.with_tile(tx, tz, |tile| {
            let paint = tile
                .paint
                .as_ref()
                .map(|p| match p {
                    plate::TilePaint::Lines(lines) => {
                        paint::Paint::read(&lines.palette, &lines.chunks, &lines.maps)
                    }
                    plate::TilePaint::Read(paint) => Ok(paint.clone()),
                })
                .transpose()
                .map_err(|e| e.context(format!("tile {tx}, {tz}'s paint")))?;
            Ok(DrawnTile {
                biomes: self.biomes().clone(),
                heights: tile.heights.clone(),
                terrain: tile.biome.iter().map(|&c| self.biomes().place(c)).collect(),
                level: tile.level.clone(),
                kind: tile.kind.clone(),
                flow: tile.flow.clone(),
                paint,
                mouth: Self::mouth_pieces(tile, tx, tz),
                road: tile.road.clone(),
            })
        })?;
        tile.transpose()
    }

    /// The pieces of tile (tx, tz)'s cells that cave mouths reach, or None where none do.
    fn mouth_pieces(t: &Tile, tx: i64, tz: i64) -> Option<MouthPieces> {
        if t.cut.is_empty() {
            return None;
        }
        let mut cells: Vec<usize> = t.cut.iter().map(|&c| c as usize).collect();
        cells.sort_unstable();
        let mut corners = Vec::new();
        for &c in &cells {
            let (ci, cj) = ((c % TILE_CELLS) as i64, (c / TILE_CELLS) as i64);
            for pj in 2 * cj..2 * cj + 2 {
                for pi in 2 * ci..2 * ci + 2 {
                    for half in 0..2 {
                        if t.holes.contains(&((pj * TILE_PIECES + pi) * 2 + half as i64)) {
                            continue;
                        }
                        for [du, dv] in triangle_corners(pi, pj, half) {
                            let (qi, qj) = (pi + du, pj + dv);
                            let y =
                                Self::piece_corner(t, tx, tz, qi + tx * TILE_PIECES, qj + tz * TILE_PIECES);
                            corners.push([
                                (qi as f64 * PIECE_FT) as f32,
                                y as f32,
                                (qj as f64 * PIECE_FT) as f32,
                            ]);
                        }
                    }
                }
            }
        }
        Some(MouthPieces { cells, corners })
    }

    /// The height of tile `t`'s ground at 4 ft point (si, sj), continent feet over PIECE_FT, in a
    /// cell a mouth reaches: a mouth's point's height where it has one, else on the cell's face.
    fn piece_corner(t: &Tile, tx: i64, tz: i64, si: i64, sj: i64) -> f64 {
        let side = TILE_PIECES + 1;
        let (pi, pj) = (si - tx * TILE_PIECES, sj - tz * TILE_PIECES);
        if let Some(&r) = t.rim.get(&(pj * side + pi)) {
            return r;
        }
        let last = TILE_CELLS as i64 - 1;
        let (ci, cj) = (last.min(pi / 2), last.min(pj / 2));
        let (cu, cv) = (ci as usize, cj as usize);
        face_height(
            t.corner(cu, cv),
            t.corner(cu + 1, cv),
            t.corner(cu, cv + 1),
            t.corner(cu + 1, cv + 1),
            pi as f64 / 2.0 - ci as f64,
            pj as f64 / 2.0 - cj as f64,
            splits_down(ci, cj),
        )
    }

    /// Runs `f` on tile (tx, tz), or gives None where there's none.
    fn with_tile<T>(&self, tx: i64, tz: i64, f: impl FnOnce(&Tile) -> T) -> Result<Option<T>> {
        let (px, pz) = (tx.div_euclid(PLATE_TILES), tz.div_euclid(PLATE_TILES));
        let Some(plate) = self.plate(px, pz)? else {
            return Ok(None);
        };
        let index = ((tz - pz * PLATE_TILES) * PLATE_TILES + tx - px * PLATE_TILES) as usize;
        Ok(plate.tiles.get(&index).map(f))
    }

    /// The ground's height at (x, z), on the faces between cell corners, or None where there's no
    /// tile.
    pub fn height_at(&self, x: f64, z: f64) -> Result<Option<f64>> {
        Ok(self.face_at(x, z)?.map(|(h, _)| h))
    }

    /// The ground's height at (x, z) and how steep its face there is, rise over run, or None where
    /// there's no tile.
    pub fn face_at(&self, x: f64, z: f64) -> Result<Option<(f64, f64)>> {
        let (tx, tz) = ((x / TILE_FT).floor() as i64, (z / TILE_FT).floor() as i64);
        self.with_tile(tx, tz, |t| {
            let u = (x - tx as f64 * TILE_FT) / CELL_FT;
            let v = (z - tz as f64 * TILE_FT) / CELL_FT;
            let i = (CELL_CORNERS - 2).min(u.floor() as usize);
            let j = (CELL_CORNERS - 2).min(v.floor() as usize);
            let (fu, fv) = (u - i as f64, v - j as f64);
            // A cell a cave mouth reaches is stood on its pieces, which meet the mouth's edge at its
            // heights.
            if t.cut.contains(&((j * TILE_CELLS + i) as i64)) {
                return piece_face(x, z, |si, sj| Self::piece_corner(t, tx, tz, si, sj));
            }
            let (nw, ne) = (t.corner(i, j), t.corner(i + 1, j));
            let (sw, se) = (t.corner(i, j + 1), t.corner(i + 1, j + 1));
            let down = splits_down(i as i64, j as i64);
            (
                face_height(nw, ne, sw, se, fu, fv, down),
                face_slope(nw, ne, sw, se, fu, fv, CELL_FT, down),
            )
        })
    }

    /// The cell at (x, z)'s index in its tile, and the tile.
    fn cell(x: f64, z: f64) -> (i64, i64, usize) {
        let (tx, tz) = ((x / TILE_FT).floor() as i64, (z / TILE_FT).floor() as i64);
        let k = ((z - tz as f64 * TILE_FT) / CELL_FT).floor() as usize * TILE_CELLS
            + ((x - tx as f64 * TILE_FT) / CELL_FT).floor() as usize;
        (tx, tz, k)
    }

    /// The biome of the cell at (x, z) and its tags, or None off the tiles.
    pub fn biome_at(&self, x: f64, z: f64) -> Result<Option<(String, Vec<String>)>> {
        let (tx, tz, k) = Self::cell(x, z);
        Ok(self
            .with_tile(tx, tz, |t| {
                let b = self.biomes().place(*t.biome.get(k)?);
                let biome = self.biomes().biome(b)?;
                Some((biome.name.clone(), biome.tags.clone()))
            })?
            .flatten())
    }

    /// The biomes its cells' terrains are among: a package Land's, those it lists from its
    /// set's packages; world files', those `biome_assets::use_for_world_files` gave, unless
    /// `with_biomes` gave others.
    pub fn biomes(&self) -> &Arc<Biomes> {
        self.biomes.get_or_init(|| match &*self.source {
            Source::Files(_) => biome_assets::world_files(),
            Source::Package(world) => Arc::new(self.land_biomes(world).unwrap_or_else(|e| {
                eprintln!("couldn't read land {}'s biomes: {e}", self.continent);
                Biomes::default()
            })),
        })
    }

    /// The ground with `biomes` for the biomes its cells store.
    pub fn with_biomes(self, biomes: Arc<Biomes>) -> Ground {
        let _ = self.biomes.set(biomes);
        self
    }

    /// The biomes a package Land lists in `lands/<land>/biomes.json`, found among its set's
    /// packages.
    fn land_biomes(
        &self,
        world: &wanderdelve_world::source::PackageWorld,
    ) -> std::result::Result<Biomes, String> {
        let path = format!("lands/{}/biomes.json", self.continent);
        let Some(bytes) = world.folder.read(&path).map_err(|e| e.to_string())? else {
            return Ok(Biomes::default());
        };
        let palette: LandBiomes = serde_json::from_slice(&bytes).map_err(|e| format!("{path}: {e}"))?;
        let all = biome_assets::biome_assets(&world.set)?;
        let (biomes, missing) = biome_assets::palette_biomes(&palette.biomes, &world.slug, &all);
        if !missing.is_empty() {
            eprintln!(
                "land {} lists biomes no package has: {}",
                self.continent,
                missing.join(", ")
            );
        }
        Ok(biomes)
    }

    /// The water at (x, z): its level and type, or None where it's dry. Off the tiles it's the
    /// sea's.
    pub fn water_at(&self, x: f64, z: f64) -> Result<Option<(f64, u8)>> {
        let (tx, tz, k) = Self::cell(x, z);
        let Some(found) = self.with_tile(tx, tz, |t| {
            let level = t.level.as_ref()?;
            let l = level[k];
            (!l.is_nan()).then(|| (l as f64, t.kind[k]))
        })?
        else {
            return Ok(Some((0.0, biomes::SEA_TYPE)));
        };
        Ok(found)
    }

    /// What the straight move from a to b (continent feet, the feet's height) runs into, or None: a
    /// slab at a character's body height, from a step over its feet up to its eyes, or a tree or
    /// object, by its solid (solids.rs) or else its footprint. What it starts in doesn't stop it
    /// moving. It takes the character as a line up its middle, so it lets through any move the
    /// client's walker, a body round it, makes. A cave's rock comes first, then slabs, structures and
    /// things.
    pub fn enters(&self, a: [f64; 3], b: [f64; 3]) -> Result<Option<String>> {
        let reach = (b[0] - a[0]).hypot(b[2] - a[2]);
        if self.enters_cave_rock(a, b, reach)? {
            return Ok(Some(CAVE_ROCK.into()));
        }
        let mut into = false;
        self.each_slab_near((a[0] + b[0]) / 2.0, (a[2] + b[2]) / 2.0, reach / 2.0, |slab| {
            into = into
                || BODY_HEIGHTS
                    .iter()
                    .any(|up| slab.enters([a[0], a[1] + up, a[2]], [b[0], b[1] + up, b[2]]));
        })?;
        if into {
            return Ok(Some("a slab".into()));
        }
        for st in self.structures_near((a[0] + b[0]) / 2.0, (a[2] + b[2]) / 2.0, reach / 2.0)? {
            if BODY_HEIGHTS
                .iter()
                .any(|up| st.enters([a[0], a[1] + up, a[2]], [b[0], b[1] + up, b[2]], false))
            {
                return Ok(Some("a structure".into()));
            }
        }
        let things =
            self.things_between((a[0] + b[0]) / 2.0, (a[2] + b[2]) / 2.0, reach / 2.0, b[1], b[1])?;
        let steps = (reach / 0.5).ceil() as usize;
        for t in &things {
            let into = match &t.solid {
                Some(solid) => self.enters_solid(t, solid, a, b, steps)?,
                None if t.inside(a[0], a[2]) => false,
                None => {
                    t.crosses(a[0], a[2], b[0], b[2])
                        || (1..=steps).any(|n| {
                            let u = n as f64 / steps as f64;
                            t.inside(a[0] + (b[0] - a[0]) * u, a[2] + (b[2] - a[2]) * u)
                        })
                }
            };
            if into {
                return Ok(Some(format!("a {}", t.kind)));
            }
        }
        Ok(None)
    }

    /// Whether the move from a to b, looked at in `steps`, runs into a part of a thing's solid it
    /// didn't start in, from a step over the feet up to the eyes.
    fn enters_solid(
        &self,
        t: &Thing,
        solid: &ObjectSolid,
        a: [f64; 3],
        b: [f64; 3],
        steps: usize,
    ) -> Result<bool> {
        let placed = t.standing(solid, self.thing_bottom(t)?);
        let body = |u: f64| {
            let y = a[1] + (b[1] - a[1]) * u;
            SolidBody {
                x: a[0] + (b[0] - a[0]) * u,
                z: a[2] + (b[2] - a[2]) * u,
                radius: 0.0,
                ground: y + STEP_FT,
                top: y + SIGHT_EYE_FT,
            }
        };
        let from = body(0.0);
        Ok((1..=steps).any(|n| !placed.moves_into(from, body(n as f64 / steps as f64)).is_empty()))
    }

    /// Where a character put at (x, z) stands: on the ground, or a swimming depth under deep
    /// water.
    pub fn standing(&self, x: f64, z: f64) -> Result<[f64; 3]> {
        let s = self.at(x, z)?;
        let mut y = s.ground;
        if !s.water.is_nan() && s.water - SWIM_DEPTH > s.ground {
            y = s.water - SWIM_DEPTH;
        }
        Ok([x, y, z])
    }

    /// Whether the ground at continent feet (x, z) is inside a cave mouth, and so left out.
    pub fn in_mouth(&self, x: f64, z: f64) -> Result<bool> {
        let (tx, tz) = ((x / TILE_FT).floor() as i64, (z / TILE_FT).floor() as i64);
        Ok(self
            .with_tile(tx, tz, |t| {
                let i = (x / PIECE_FT).floor() as i64 - tx * TILE_PIECES;
                let j = (z / PIECE_FT).floor() as i64 - tz * TILE_PIECES;
                t.holes
                    .contains(&((j * TILE_PIECES + i) * 2 + half_at(x, z) as i64))
            })?
            .unwrap_or(false))
    }
}

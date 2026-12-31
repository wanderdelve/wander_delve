//! A continent's ground as the game walks it, as /create's builder does (client/src/create/ground.js
//! Renditions): heights, water and biomes from its plate files, and the mouths caves open in it.
//! Off the tiles is sea. A port of the Go server's `internal/worlds` ground (ground.go and the files
//! beside it), checked on the same fixture world and what the client finds on it
//! (game-server/internal/worlds/testdata).

mod arrival;
pub mod baking;
#[cfg(test)]
mod baking_tests;
pub mod biome_assets;
mod biomes;
mod cache;
pub mod cave_pools;
pub mod cave_regions;
pub mod cave_themes;
mod cavemesh;
mod caves;
pub mod derived;
mod dungeon;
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
pub mod joins;
mod kinds;
pub mod ladders;
#[cfg(test)]
mod ladders_tests;
pub mod lootables;
pub mod mouths;
mod navfurniture;
mod navmesh;
mod navsearch;
mod objectmesh;
#[cfg(test)]
mod only_for_tests;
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
#[cfg(test)]
mod segments_tests;
mod sight;
mod slabmesh;
mod slabs;
mod solids;
pub mod stations;
mod structures;
#[cfg(test)]
mod testworld;
mod things;
#[cfg(test)]
mod tile_cells_tests;
#[cfg(test)]
mod tilts_tests;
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
    /// The roads and worn areas drawn on it, or None for none.
    pub ways: Option<road_cells::Ways>,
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
};
pub use error::{Error, Result};
pub use faces::{face_height, face_slope, splits_down};
pub use fill::{Standing, lowest_round};
pub use kinds::KindEntry;
pub use navsearch::{Entrance, Room, Way, pull_taut};
pub use placements::{Looks, Placement as ObjectPlacement};
pub use plate::{CELL_CORNERS, CELL_FT, CHUNK_CELLS, PLATE_FT, PLATE_TILES, TILE_CELLS, TILE_FT};
pub use platemesh::{MeshEntry, MeshPiece, MeshSpot, MeshStep};
pub use sample::{LAVA_SINK_FT, SWIM_DEPTH, Sample, Stand, max_climb, mob_climb};
pub use sight::{RockAt, SIGHT_CHEST_FT, SightSolid, sight_clear};
pub use slabs::{SLAB_REACH_FT, Slab};
pub use solids::{ObjectSolid, PlacedSolid, SightCut, SolidBody, SolidPlacement, SolidRecipe, turned};
pub use structures::{
    BURIED_FT, BalconyEdge, HullSize, LowerWay, PLINTH_EDGE_FT, PlanEdge, PlinthStep, RoofEnd, RoofFace,
    RoofShape, STAIR_STEP_FT, STRUCTURE_THICKNESS_FT, SlopeFlight, SlopeShape, SlopeStep, StiltPosts,
    StructureLooks, balcony_edges, buried, falls_flat, footprint_areas, footprint_holes, ground_top,
    grown_points, height_on, hull_facets, hull_keel, hull_thickness, lower_ways, outline_points,
    plinth_parts, roof_shape, slope_parts, slope_rails, stands_on_ground, stilt_posts, wall_height,
};
pub use structures::{
    Cover as StructureCover, OVERLAP_SQFT, cover as structure_cover, overlap as structure_overlap,
};
pub use structures::{
    Doorway, Footprint, OpeningDoor, PlacedStructure, Placement, Plinth, PreparedStructure, Stilts,
    Structure, StructureConnection, StructureFloor, StructureHull, StructureLight, StructureMark,
    StructureObject, StructureOpening, StructureRoof, StructureRoom, StructureWall, Thing, Through,
    WallPaint, convex_hull, place, prepare,
};
pub use things::{Blocking, Footprint as ObjectFootprint, OnlyFor, in_ring};

use std::any::Any;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use wanderdelve_world::source::Source;

use cache::Cache;
use mouths::{PIECE_FT, TILE_PIECES, half_at, piece_face};
use navfurniture::NavShut;
use navmesh::NavMesh;
use plate::Tile;
use things::{ThingBins, Who};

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
    /// Where its Land's files are: the package that holds it, and its key there.
    at: LandAt,
    /// The Land's placements as they stand in an editor, in place of those saved.
    placed: Option<Arc<wanderdelve_source::placements::Placements>>,
    /// The biomes its cells store, read when first asked for.
    biomes: std::sync::OnceLock<Arc<Biomes>>,
    /// An instanced Land's boundary, read when first asked for.
    boundary: std::sync::OnceLock<Option<wanderdelve_world::boundary::Boundary>>,
    /// A package Land's slabs by plate, and its placed structures with the tiles they reach.
    land: Cache<(), Arc<LandPlaced>>,
    plates: Cache<(i64, i64), Option<Arc<Plate>>>,
    /// The platters read, None where there's no file.
    platters: Cache<(i64, i64), Option<Arc<platter::Platter>>>,
    /// A World's object kinds, as placements and records name them, by the key each is
    /// known by (`object_key`).
    object_keys: Cache<String, Option<String>>,
    /// A World's objects by key: their sizes and solids, and their tags.
    objects: Cache<String, Option<fill::PackageObject>>,
    /// A World's structure looks, read the first time a structure is.
    looks: std::sync::OnceLock<&'static StructureLooks>,
    /// What stands in each tile (fill.rs), by tile.
    filled: Cache<(i64, i64), Arc<ThingBins>>,
    /// The holders of its Linkstones, as placements (fill.rs).
    linkstones: Cache<(), Arc<Vec<placements::Placement>>>,
    /// The cave layout's networks with files (caves.rs).
    cave_index: Cache<(), Arc<Vec<caves::CaveBox>>>,
    cave_entrances: Cache<(), Arc<Vec<caves::CaveEntrance>>>,
    /// A package Land's cave networks, worked out once (caves.rs).
    land_caves: Cache<(), Arc<caves::LandCaves>>,
    /// The joins with open ends, laid bare of the ground (caves.rs).
    bare_joins: Cache<(), Arc<Vec<Arc<joins::Piece>>>>,
    /// Cave networks' bakes, by slug, None for none.
    bakes: Cache<String, Option<Arc<caves::CaveBake>>>,
    /// The bakes again, with the blocks of their joins cut out: what's drawn and walked by paths.
    cut_bakes: Cache<String, Option<Arc<caves::CaveBake>>>,
    /// The objects placed in cave networks, by slug.
    /// A broken file's error is kept too, so it's read and reported once.
    cave_objects: Cache<String, Result<Arc<Vec<placements::Placement>>>>,
    /// By tile: whether it or one beside it has caves.
    caves_beside: Cache<(i64, i64), bool>,
    /// Structures' plans by id, None for one that can't be read.
    plans: Cache<String, Option<Arc<Structure>>>,
    /// Structures by id, prepared for walking on, None for one that can't be read.
    structures: Cache<String, Option<Arc<PreparedStructure>>>,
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
    /// Floors to stand on that the Land doesn't keep, as slabs' records: a flow's masses' floors, in
    /// the masses tool's views (Ground::with_floors).
    floors: Vec<serde_json::Value>,
    /// The Land's cave networks as an editor has them, in place of its saved ones
    /// (Ground::with_caves).
    caves: Option<wanderdelve_source::Caves>,
}

/// Where a Land's files are: the package that holds it, its folder, and the Land's key there.
struct LandAt {
    slug: String,
    folder: wanderdelve_source::files::Folder,
    key: String,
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

/// What a move out of an instanced Land's boundary runs into (`Ground::enters`).
pub const BOUNDARY_EDGE: &str = "the boundary";

impl Ground {
    /// An instanced Land's boundary, which nothing gets past, if it has one.
    pub fn boundary(&self) -> Option<&wanderdelve_world::boundary::Boundary> {
        self.boundary
            .get_or_init(|| {
                let land = self.source.land(&self.continent)?;
                wanderdelve_world::boundary::of_land(&land.settings)
            })
            .as_ref()
    }

    /// Whether a move from a to b leaves an instanced Land's boundary.
    pub(crate) fn leaves_boundary(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        self.boundary().is_some_and(|edge| edge.leaves(a, b))
    }

    /// The World package's slug, whose own records its Lands name bare.
    pub fn slug(&self) -> &str {
        &self.source.slug
    }

    /// The same ground with `floors` to stand on too, each a slab's record, which the Land doesn't
    /// keep: a flow's masses' floors, as the masses tool shows them.
    pub fn with_floors(mut self, floors: Vec<serde_json::Value>) -> Ground {
        self.floors = floors;
        self
    }

    /// The same ground with the Land's cave networks as `caves` has them, not as they're saved: an
    /// editor's, so its checks walk the caves it's changed.
    pub fn with_caves(mut self, caves: wanderdelve_source::Caves) -> Ground {
        self.caves = Some(caves);
        self
    }

    /// Land `continent` of a World package.
    pub fn of(source: Arc<Source>, continent: &str) -> Ground {
        let at = match source.land(continent) {
            Some(land) => LandAt {
                slug: land.slug.clone(),
                folder: land.folder.clone(),
                key: land.key.clone(),
            },
            None => LandAt {
                slug: source.slug.clone(),
                folder: source.folder.clone(),
                key: continent.to_string(),
            },
        };
        Ground {
            source,
            continent: continent.to_string(),
            at,
            placed: None,
            biomes: std::sync::OnceLock::new(),
            boundary: std::sync::OnceLock::new(),
            land: Cache::default(),
            plates: Cache::default(),
            platters: Cache::default(),
            object_keys: Cache::default(),
            objects: Cache::default(),
            looks: std::sync::OnceLock::new(),
            filled: Cache::default(),
            linkstones: Cache::default(),
            cave_index: Cache::default(),
            cave_entrances: Cache::default(),
            land_caves: Cache::default(),
            bare_joins: Cache::default(),
            bakes: Cache::default(),
            cut_bakes: Cache::default(),
            cave_objects: Cache::default(),
            caves_beside: Cache::default(),
            plans: Cache::default(),
            structures: Cache::default(),
            meshes: Cache::default(),
            derived: std::sync::OnceLock::new(),
            shut: NavShut::default(),
            kept: Cache::default(),
            warmer: warm::Warmer::default(),
            floors: Vec::new(),
            caves: None,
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

    /// Samples the ground at continent feet (x, z). Off the tiles is sea. A cave's lava holds feet
    /// up a little way into it, as a foothold.
    pub fn at(&self, x: f64, z: f64) -> Result<Sample> {
        self.at_by(x, z, Who::NoOne)
    }

    /// The same for a character with `flags`, with the objects there only for some that are there
    /// for it.
    pub fn at_for(&self, x: f64, z: f64, flags: &BTreeSet<String>) -> Result<Sample> {
        self.at_by(x, z, Who::With(flags))
    }

    fn at_by(&self, x: f64, z: f64, who: Who) -> Result<Sample> {
        let mut s = Sample {
            ground: EMPTY_FT,
            water: f64::NAN,
            ..Default::default()
        };
        let mut face = self.face_at(x, z)?;
        let surface = face;
        // Inside a structure's footprint the ground isn't there to stand on: its floors are, and the
        // floors of caves under it. One buried under the ground, in a cave, leaves it be.
        let under = self.structures_near(x, z, 0.0)?;
        for st in under.iter().filter(|st| st.in_footprint(x, z)) {
            let at = st.at();
            if !st.buried(self.height_at(at[0], at[2])?) {
                face = None;
                break;
            }
        }
        // Nor where a join's block stands bare of it, by an open end: the block's top is.
        let mut bare_tops = Vec::new();
        if face.is_some() && self.near_caves(x, z)? {
            for piece in self.bare_joins()?.iter().filter(|p| p.bare_at(x, z)) {
                face = None;
                bare_tops.extend(piece.block_at(x, z).map(|[_, top]| top));
            }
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
        if let Some((h, _)) = surface {
            (s.floors, s.floor_slopes, s.open) = self.cave_floors(x, z, h)?;
            if !s.floors.is_empty() {
                s.pools = self.cave_water_at(x, z)?;
                s.footholds.extend(lava_holds(&s));
            }
        }
        s.footholds.extend(bare_tops);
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
        self.each_slab_near(x, z, 0.0, |slab| {
            let (tops, slopes) = slab.foothold_slopes(x, z, mob);
            hold(tops, slopes);
        })?;
        for st in &under {
            let (tops, slopes) = st.foothold_slopes(x, z, mob);
            hold(tops, slopes);
            s.hulls.extend(st.hull_floor(x, z));
        }
        // And objects' faces flat enough, a crate's top or a log's (solids.rs).
        self.each_solid_at(x, z, who, |solid| {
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

    /// Whether a slab's corners come within `by` feet of (x, z) across the ground.
    pub(crate) fn slab_near(&self, x: f64, z: f64, by: f64) -> Result<bool> {
        let mut found = false;
        self.each_slab_near(x, z, by, |_| found = true)?;
        Ok(found)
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
        self.plates.get(&(px, pz), || self.package_plate(px, pz))
    }

    /// The tiles its chunks cover.
    pub fn tiles(&self) -> Vec<(i64, i64)> {
        let side = 0..PLATE_TILES;
        self.package_chunks()
            .into_iter()
            .flat_map(|(cx, cz)| {
                let of = move |j: i64, i: i64| (cx * PLATE_TILES + i, cz * PLATE_TILES + j);
                let side = side.clone();
                side.clone()
                    .flat_map(move |j| side.clone().map(move |i| of(j, i)))
            })
            .collect()
    }

    /// Platter (px, pz)'s renditions, read the first time it's asked for, or None where it has no
    /// file.
    pub fn platter(&self, px: i64, pz: i64) -> Result<Option<Arc<platter::Platter>>> {
        self.platters.get(&(px, pz), || self.package_platter(px, pz))
    }

    /// Every platter of the continent, by where it is, in order.
    pub fn platters(&self) -> Result<platter::Platters> {
        let mut out = Vec::new();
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
        Ok(out)
    }

    /// A package's platter (qx, qz), its renditions made from its chunks' tiles; None where it has
    /// no chunks.
    fn package_platter(&self, qx: i64, qz: i64) -> Result<Option<Arc<platter::Platter>>> {
        let side = platter::PLATTER_PLATES;
        let mut out = platter::Platter::default();
        for pz in qz * side..(qz + 1) * side {
            for px in qx * side..(qx + 1) * side {
                let Some(chunk) = self.package_chunk(px, pz)? else {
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
        let dir = format!("lands/{}/ground", self.at.key);
        let mut chunks: Vec<(i64, i64)> = self
            .at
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
    pub(crate) fn package_chunk(&self, cx: i64, cz: i64) -> Result<Option<wanderdelve_source::land::Chunk>> {
        wanderdelve_source::land::Ground::read_chunk(&self.at.folder, &self.at.key, cx as i32, cz as i32)
            .map_err(|e| Error::from(e).context(format!("{} chunk {cx}_{cz}", self.continent)))
    }

    /// The world's source.
    pub fn source(&self) -> &Arc<Source> {
        &self.source
    }

    /// Plate (px, pz) of a package: its chunk's tiles, and the slabs and structures there.
    fn package_plate(&self, px: i64, pz: i64) -> Result<Option<Arc<Plate>>> {
        let (cx, cz) = (px as i32, pz as i32);
        let chunk = self.package_chunk(px, pz)?;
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
            let placed = self.chunk_placed(cx, cz)?;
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

    /// Chunk (cx, cz)'s placements: an editor's where it gave them, or else as they're saved.
    pub(crate) fn chunk_placed(&self, cx: i32, cz: i32) -> Result<Vec<wanderdelve_source::Placement>> {
        Ok(match &self.placed {
            Some(placed) => placed.chunk(cx, cz).to_vec(),
            None => {
                wanderdelve_source::placements::Placements::read_chunk(&self.at.folder, &self.at.key, cx, cz)?
            }
        })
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
            let mut slabs = self.source.land_records(&self.continent, "slabs");
            let floors = self.floors.iter().enumerate();
            slabs.extend(floors.map(|(n, v)| (format!("floor-{n}"), v.clone())));
            for (id, v) in slabs {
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
        let land = self.land_placed()?;
        let tile = self.with_tile(tx, tz, |tile| {
            if tile.heights.is_empty() {
                return None;
            }
            let paint = tile.paint.clone();
            Some(DrawnTile {
                biomes: self.biomes().clone(),
                heights: tile.heights.clone(),
                terrain: tile.biome.iter().map(|&c| self.biomes().place(c)).collect(),
                level: tile.level.clone(),
                kind: tile.kind.clone(),
                flow: tile.flow.clone(),
                paint,
                mouth: mouths::pieces(&tile.cut, &tile.holes, &tile.rim, |i, j| tile.corner(i, j)),
                road: tile.road.clone(),
                ways: land.roads.ways(tx, tz),
            })
        })?;
        Ok(tile.flatten())
    }

    /// The height of tile `t`'s ground at 4 ft point (si, sj), continent feet over PIECE_FT, in a
    /// cell a mouth reaches: a mouth's point's height where it has one, else on the cell's face.
    fn piece_corner(t: &Tile, tx: i64, tz: i64, si: i64, sj: i64) -> f64 {
        let (pi, pj) = (si - tx * TILE_PIECES, sj - tz * TILE_PIECES);
        mouths::piece_height(&t.rim, &|i, j| t.corner(i, j), pi, pj)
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
        let face = self.with_tile(tx, tz, |t| {
            if t.heights.is_empty() {
                return None;
            }
            let u = (x - tx as f64 * TILE_FT) / CELL_FT;
            let v = (z - tz as f64 * TILE_FT) / CELL_FT;
            let i = (CELL_CORNERS - 2).min(u.floor() as usize);
            let j = (CELL_CORNERS - 2).min(v.floor() as usize);
            let (fu, fv) = (u - i as f64, v - j as f64);
            // A cell a cave mouth reaches is stood on its pieces, which meet the mouth's edge at its
            // heights.
            if t.cut.contains(&((j * TILE_CELLS + i) as i64)) {
                return Some(piece_face(x, z, |si, sj| Self::piece_corner(t, tx, tz, si, sj)));
            }
            let (nw, ne) = (t.corner(i, j), t.corner(i + 1, j));
            let (sw, se) = (t.corner(i, j + 1), t.corner(i + 1, j + 1));
            let down = splits_down(i as i64, j as i64);
            Some((
                face_height(nw, ne, sw, se, fu, fv, down),
                face_slope(nw, ne, sw, se, fu, fv, CELL_FT, down),
            ))
        })?;
        Ok(face.flatten())
    }

    /// The cell at (x, z)'s index in its tile, and the tile.
    fn cell(x: f64, z: f64) -> (i64, i64, usize) {
        let (tx, tz) = ((x / TILE_FT).floor() as i64, (z / TILE_FT).floor() as i64);
        // A point a hair before a tile's edge rounds onto the edge, past the tile's last cell.
        let along =
            |v: f64, t: i64| (((v - t as f64 * TILE_FT) / CELL_FT).floor() as usize).min(TILE_CELLS - 1);
        (tx, tz, along(z, tz) * TILE_CELLS + along(x, tx))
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

    /// The biomes its cells' terrains are among, those its Land lists from its set's packages,
    /// unless `with_biomes` gave others.
    pub fn biomes(&self) -> &Arc<Biomes> {
        self.biomes.get_or_init(|| {
            Arc::new(self.land_biomes().unwrap_or_else(|e| {
                eprintln!("couldn't read land {}'s biomes: {e}", self.continent);
                Biomes::default()
            }))
        })
    }

    /// The ground with `biomes` for the biomes its cells store.
    pub fn with_biomes(self, biomes: Arc<Biomes>) -> Ground {
        let _ = self.biomes.set(biomes);
        self
    }

    /// The biomes a package Land lists in `lands/<land>/biomes.json`, found among its set's
    /// packages.
    fn land_biomes(&self) -> std::result::Result<Biomes, String> {
        let world = &*self.source;
        let (biomes, missing) =
            biome_assets::land_biomes(&self.at.folder, &world.set, &self.at.slug, &self.at.key)?;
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
    /// client's walker, a body round it, makes. A cave's rock comes first, then a boundary, slabs,
    /// structures and things. What's there only for some characters isn't in the way.
    pub fn enters(&self, a: [f64; 3], b: [f64; 3]) -> Result<Option<String>> {
        self.enters_by(a, b, Who::NoOne)
    }

    /// The same for a character with `flags`, which what's there for it is in the way of.
    pub fn enters_for(&self, a: [f64; 3], b: [f64; 3], flags: &BTreeSet<String>) -> Result<Option<String>> {
        self.enters_by(a, b, Who::With(flags))
    }

    fn enters_by(&self, a: [f64; 3], b: [f64; 3], who: Who) -> Result<Option<String>> {
        let reach = (b[0] - a[0]).hypot(b[2] - a[2]);
        if self.enters_cave_rock(a, b, reach)? {
            return Ok(Some(CAVE_ROCK.into()));
        }
        if self.leaves_boundary(a, b) {
            return Ok(Some(BOUNDARY_EDGE.into()));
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
                .any(|up| st.enters([a[0], a[1] + up, a[2]], [b[0], b[1] + up, b[2]], Through::Walking))
            {
                return Ok(Some("a structure".into()));
            }
        }
        let (mx, mz) = ((a[0] + b[0]) / 2.0, (a[2] + b[2]) / 2.0);
        let things = self.things_between_for(mx, mz, reach / 2.0, [b[1], b[1]], who)?;
        for t in &things {
            if t.stops(self.thing_bottom(t)?, a, b) {
                return Ok(Some(format!("a {}", t.kind)));
            }
        }
        Ok(None)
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

/// Where a cave's lava holds feet up at a sample, with its pools and floors: sunk LAVA_SINK_FT into
/// each lava span, or on its bed where it's shallower than that.
pub fn lava_holds(s: &Sample) -> Vec<f64> {
    s.pools
        .iter()
        .filter(|w| w.liquid == cave_pools::Liquid::Lava && !w.sump())
        .map(|w| {
            let bed = s
                .floors
                .iter()
                .copied()
                .filter(|&f| f >= w.bottom - 4.0 && f <= w.top())
                .fold(w.bottom, f64::max);
            (w.top() - sample::LAVA_SINK_FT).max(bed)
        })
        .collect()
}

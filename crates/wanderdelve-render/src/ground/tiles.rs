//! Which tiles are on the GPU: those within sight of the camera, each in a slot of the ground's
//! texture arrays.

use std::collections::{HashMap, HashSet};

use std::cell::RefCell;
use std::sync::Arc;

use wanderdelve_ground::platter::Platters;
use wanderdelve_ground::{
    CELL_FT, CaveEntrance, DrawnTile, Ground, MouthRock, Placement, Slab, Structure, TILE_CELLS, TILE_FT,
};

use wanderdelve_ground::cave_themes::CaveTheme;
use wanderdelve_ground::joins::Piece;

use crate::ground::caves::{CaveGround, CaveVertex, cave_mesh};
use crate::ground::colors;
use crate::structures::fittings::built_into_tile;
use wanderdelve_ground::cave_regions::Themed;

/// A structure shown but not placed: where it stands, its plan, and whether it clashes with what's
/// placed, drawn red where it does.
#[derive(Clone, Debug)]
pub struct GhostStructure {
    pub placement: Placement,
    pub plan: Arc<Structure>,
    pub clash: bool,
}

/// A slab shown but not made, and whether it's wrong, drawn red where it is.
#[derive(Clone, Debug, PartialEq)]
pub struct GhostSlab {
    pub slab: Slab,
    pub wrong: bool,
}

/// Where the ground's tiles come from.
pub trait TileSource {
    /// Tile (tx, tz) as drawing needs it, or None where there's no tile.
    fn tile(&self, tx: i64, tz: i64) -> Option<DrawnTile>;

    /// Whether there's a sky, a skyline and a sea round it, as a Land has.
    fn has_outside(&self) -> bool {
        true
    }

    /// The tiles changed since it was last asked, to draw again: an editor's, as it's edited. A
    /// source that never changes has none.
    fn changed(&self) -> Vec<(i64, i64)> {
        Vec::new()
    }

    /// The same, asked apart, for drawing the trees and objects on them again.
    fn objects_changed(&self) -> Vec<(i64, i64)> {
        Vec::new()
    }

    /// The same, asked apart, for growing clutter on them again.
    fn clutter_changed(&self) -> Vec<(i64, i64)> {
        Vec::new()
    }

    /// The same, asked apart, for shining placed lights on them again.
    fn lights_changed(&self) -> Vec<(i64, i64)> {
        Vec::new()
    }

    /// A number that changes as the structures do, an editor's, for opening the ground under them
    /// again.
    fn structures_version(&self) -> u64 {
        0
    }

    /// The 4096 ft plates whose structures changed since it was last asked, for drawing their
    /// slabs and structures again.
    fn plates_changed(&self) -> Vec<(i64, i64)> {
        Vec::new()
    }

    /// Where there may be ground, for drawing all of it from afar: every tile that has some, and
    /// others perhaps.
    fn far_tiles(&self) -> Vec<(i64, i64)> {
        Vec::new()
    }

    /// The tiles changed since it was last asked, asked apart, for drawing them from afar again.
    fn far_changed(&self) -> Vec<(i64, i64)> {
        Vec::new()
    }

    /// Every platter of the continent, the ground from afar, by where each is.
    fn platters(&self) -> Platters {
        Vec::new()
    }

    /// The continent's cave networks.
    fn caves(&self) -> Vec<CaveNetwork> {
        Vec::new()
    }

    /// A number that changes as the caves do, an editor's, for drawing those that did again.
    fn caves_version(&self) -> u64 {
        0
    }

    /// Cave network `slug`'s rock, a triangle list, or None where it has none drawn.
    fn cave_mesh(&self, _slug: &str) -> Option<Vec<CaveVertex>> {
        None
    }

    /// The decals on cave network `slug`'s rock.
    fn cave_decals(&self, _slug: &str) -> Vec<crate::ground::cave_decals::Decal> {
        Vec::new()
    }

    /// The theme of the cave network whose box holds `at`, or None where none does.
    fn cave_theme_at(&self, _at: [f64; 3]) -> Option<CaveTheme> {
        None
    }

    /// What clutter round tile (tx, tz)'s cave mouths grows on, or None where none reach it.
    fn mouth_rock(&self, _tx: i64, _tz: i64) -> Option<MouthRock> {
        None
    }

    /// The water and lava in caves under tile (tx, tz): each flooded column's northwest corner,
    /// continent feet, and a flooded span of it.
    fn cave_water(&self, _tile: (i64, i64)) -> Vec<([f64; 2], wanderdelve_ground::cave_pools::Wet)> {
        Vec::new()
    }

    /// The falls between its caves' pools that stand in tile (tx, tz).
    fn cave_falls(&self, _tile: (i64, i64)) -> Vec<wanderdelve_ground::cave_pools::Fall> {
        Vec::new()
    }

    /// Calls `each` with the theme and baked rock of each cave network whose box reaches tile
    /// (tx, tz), for the clutter on its floors.
    fn cave_floors(
        &self,
        _tile: (i64, i64),
        _each: &mut dyn FnMut(&CaveTheme, &wanderdelve_ground::CaveBake),
    ) {
    }

    /// The continent's cave entrances.
    fn cave_entrances(&self) -> Arc<Vec<CaveEntrance>> {
        Arc::default()
    }

    /// The slabs plate (px, pz) holds.
    fn plate_slabs(&self, _px: i64, _pz: i64) -> Vec<Slab> {
        Vec::new()
    }

    /// The structures whose anchors are in plate (px, pz), each with its plan.
    fn plate_structures(&self, _px: i64, _pz: i64) -> Vec<(Placement, Arc<Structure>)> {
        Vec::new()
    }

    /// Paint's textures, where there are any.
    fn ground_textures(&self) -> Option<Arc<super::textures::GroundTextures>> {
        None
    }

    /// The ground's height at (x, z), or None off the tiles.
    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        None
    }

    /// The outlines, [x, z] corners, where the caves' joins stand bare of the ground by their open
    /// ends, so the ground gives way there.
    fn bare_joins(&self) -> Vec<Vec<[f64; 2]>> {
        Vec::new()
    }

    /// The water's level at (x, z), or None where it's dry.
    fn water_level(&self, _x: f64, _z: f64) -> Option<f64> {
        None
    }

    /// The trees and objects placed in tile (tx, tz), as they stand in the way.
    fn tile_things(&self, _tx: i64, _tz: i64) -> Vec<wanderdelve_ground::Thing> {
        Vec::new()
    }

    /// The cave air over (x, z), each span's floor and ceiling.
    fn cave_air(&self, _x: f64, _z: f64) -> Vec<[f64; 2]> {
        Vec::new()
    }

    /// Whether there are caves in the tile at (x, z) or one beside it.
    fn near_caves(&self, _x: f64, _z: f64) -> bool {
        false
    }

    /// The trees and objects placed in tile (tx, tz), and those built into the structures there,
    /// each where it stands.
    fn placed_objects(&self, _tx: i64, _tz: i64) -> Vec<PlacedObject> {
        Vec::new()
    }

    /// Objects shown but not placed, such as an editor's under the pointer, drawn wherever they
    /// stand.
    fn ghost_objects(&self) -> Vec<PlacedObject> {
        Vec::new()
    }

    /// Whether the ghosts changed since it was last asked, to draw them again.
    fn ghosts_changed(&self) -> bool {
        false
    }

    /// Structures shown but not placed, such as an editor's under the pointer, each with its plan
    /// and whether it clashes with what's placed, to be drawn red.
    fn ghost_structures(&self) -> Vec<GhostStructure> {
        Vec::new()
    }

    /// Whether the ghost structures changed since it was last asked, to draw them again.
    fn ghost_structures_changed(&self) -> bool {
        false
    }

    /// Slabs shown but not made, such as an editor's being drawn.
    fn ghost_slabs(&self) -> Vec<GhostSlab> {
        Vec::new()
    }

    /// Whether the ghost slabs changed since it was last asked, to draw them again.
    fn ghost_slabs_changed(&self) -> bool {
        false
    }

    /// A kind of built object's definition, `<slug>:<id>`, or None for one it hasn't got.
    fn object_recipe(&self, _kind: &str) -> Option<Arc<crate::objects::recipe::Recipe>> {
        None
    }

    /// The kinds in variant set `name`, `<slug>:<collection>/<set>`, or none for a set it hasn't
    /// got.
    fn object_set(&self, _name: &str) -> Vec<String> {
        Vec::new()
    }

    /// An image built objects tile over their pieces or lay on their faces, by id, or None for one
    /// it hasn't got.
    fn object_image(&self, _id: &str) -> Option<Arc<crate::objects::images::Image>> {
        None
    }

    /// A picture built objects wear, `bark:<name>` or `sheet:<name>`, or None for one it hasn't
    /// got.
    fn object_picture(&self, _key: &str) -> Option<Arc<crate::objects::pictures::Picture>> {
        None
    }
}

/// A tree or object placed in a tile: its kind, where its foot stands, its turn about up in
/// radians, its scale, and its kind's height.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlacedObject {
    pub kind: String,
    pub at: [f64; 3],
    pub yaw: f64,
    /// Radians it leans forward about its own x, after its spin, before its yaw.
    pub tilt: f64,
    /// Radians about its own up, as built.
    pub spin: f64,
    pub scale: f64,
    pub height: f64,
    /// How its placement says it looks beyond its kind: its colours and its signs' wording; None
    /// for as its kind does.
    pub looks: Option<Arc<wanderdelve_ground::Looks>>,
    /// Whether its placement says its light shines only at night, or None for as its kind says.
    pub night: Option<bool>,
    /// Which characters it's there for, or None for all of them.
    pub only_for: Option<Arc<wanderdelve_ground::OnlyFor>>,
}

impl From<wanderdelve_ground::Thing> for PlacedObject {
    /// A thing the ground has stood at its bottom.
    fn from(t: wanderdelve_ground::Thing) -> PlacedObject {
        PlacedObject {
            at: [t.x, t.bottom, t.z],
            yaw: t.yaw,
            tilt: t.tilt,
            spin: t.spin,
            scale: t.scale,
            // The kind's own height: the ground's is already scaled.
            height: t.height / t.scale_or_one(),
            kind: t.kind,
            looks: t.looks,
            night: t.night,
            only_for: t.only_for,
        }
    }
}

/// A cave network: its slug, and the box its rock's in, continent feet, low corner then high.
#[derive(Clone, Debug, PartialEq)]
pub struct CaveNetwork {
    pub slug: String,
    pub bounds: [f32; 6],
    /// A number that changes when its rock has to be drawn again.
    pub version: u64,
}

impl CaveNetwork {
    /// The piece joining caves `piece`, which is drawn as a network of its own.
    pub fn of_join(piece: &Piece, version: u64) -> CaveNetwork {
        CaveNetwork {
            slug: piece.join.drawn_name(),
            bounds: piece.bounds().map(|v| v as f32),
            version,
        }
    }
}

/// Whether `at` is in box `bounds`, its lowest x, y and z then its highest.
pub fn in_box(bounds: [f32; 6], at: [f64; 3]) -> bool {
    (0..3).all(|k| f64::from(bounds[k]) <= at[k] && at[k] <= f64::from(bounds[k + 3]))
}

/// Each tile's cells' colours, by tile, None where there's no tile.
type TileColors = HashMap<(i64, i64), Option<Vec<[u8; 3]>>>;

/// The ground's colour at (x, z), sRGB 0 to 1, as its cell's drawn from afar, or None where
/// there's no ground.
pub fn ground_color_at(ground: &dyn TileSource, x: f64, z: f64) -> Option<[f32; 3]> {
    let (tx, tz) = ((x / TILE_FT).floor() as i64, (z / TILE_FT).floor() as i64);
    let tile = ground.tile(tx, tz)?;
    let cells = match &tile.paint {
        Some(paint) => colors::painted_over(paint, colors::unpainted(&tile.terrain, &tile.biomes)),
        None => colors::unpainted(&tile.terrain, &tile.biomes),
    };
    let i = (((x - tx as f64 * TILE_FT) / CELL_FT) as usize).min(TILE_CELLS - 1);
    let j = (((z - tz as f64 * TILE_FT) / CELL_FT) as usize).min(TILE_CELLS - 1);
    Some(cells.get(j * TILE_CELLS + i)?.map(|v| f32::from(v) / 255.0))
}

/// The ground round a cave, for its mesh, keeping each tile's colours it reads.
struct GroundRound<'a> {
    ground: &'a dyn TileSource,
    in_mouth: &'a dyn Fn(f64, f64) -> bool,
    colors: RefCell<TileColors>,
}

impl CaveGround for GroundRound<'_> {
    fn height_at(&self, x: f64, z: f64) -> Option<f64> {
        self.ground.ground_height(x, z)
    }

    fn in_mouth(&self, x: f64, z: f64) -> bool {
        (self.in_mouth)(x, z)
    }

    fn color_at(&self, x: f64, z: f64) -> [f32; 3] {
        let (tx, tz) = ((x / TILE_FT).floor() as i64, (z / TILE_FT).floor() as i64);
        let mut colors = self.colors.borrow_mut();
        let cells = colors.entry((tx, tz)).or_insert_with(|| {
            let tile = self.ground.tile(tx, tz)?;
            Some(match &tile.paint {
                Some(paint) => colors::painted_over(paint, colors::unpainted(&tile.terrain, &tile.biomes)),
                None => colors::unpainted(&tile.terrain, &tile.biomes),
            })
        });
        let Some(cells) = cells else { return [0.5; 3] };
        let i = (((x - tx as f64 * TILE_FT) / CELL_FT) as usize).min(TILE_CELLS - 1);
        let j = (((z - tz as f64 * TILE_FT) / CELL_FT) as usize).min(TILE_CELLS - 1);
        cells[j * TILE_CELLS + i].map(|v| f32::from(v) / 255.0)
    }
}

/// The rock of `sections`, a bake's (`CaveBake::meshes`), drawn in `themed`, a theme and its regions', on `ground`, whose mouths `in_mouth` says are
/// where.
pub fn mesh_on<'a>(
    ground: &dyn TileSource,
    in_mouth: &dyn Fn(f64, f64) -> bool,
    sections: impl Iterator<Item = (&'a [f64], &'a [u32])>,
    themed: &Themed,
) -> Vec<CaveVertex> {
    let round = GroundRound {
        ground,
        in_mouth,
        colors: RefCell::new(HashMap::new()),
    };
    cave_mesh(sections, themed, &round)
}

/// The piece joining caves `piece`, drawn in `theme`, on `ground`.
pub fn join_mesh(ground: &dyn TileSource, piece: &Piece, theme: &CaveTheme) -> Vec<CaveVertex> {
    let (corners, triangles) = piece.drawn();
    let whole = std::iter::once((&corners[..], &triangles[..]));
    mesh_on(ground, &|_, _| false, whole, &Themed::plain(theme.clone()))
}

impl TileSource for Ground {
    fn mouth_rock(&self, tx: i64, tz: i64) -> Option<MouthRock> {
        Ground::mouth_rock(self, tx, tz).unwrap_or_else(|e| {
            eprintln!("couldn't read tile {tx}, {tz}'s cave mouths: {e}");
            None
        })
    }

    fn cave_water(&self, tile: (i64, i64)) -> Vec<([f64; 2], wanderdelve_ground::cave_pools::Wet)> {
        let caves = TileSource::caves(self);
        let mut out = Vec::new();
        for c in caves {
            let Some(flooded) = self.cave_pools_of(&c.slug).ok().flatten() else {
                continue;
            };
            out.extend(in_tile(&flooded, tile));
        }
        out
    }

    fn cave_falls(&self, tile: (i64, i64)) -> Vec<wanderdelve_ground::cave_pools::Fall> {
        let caves = TileSource::caves(self);
        let mut out = Vec::new();
        for c in caves {
            if let Some(flooded) = self.cave_pools_of(&c.slug).ok().flatten() {
                out.extend(falls_in_tile(&flooded, tile));
            }
        }
        out
    }

    fn cave_floors(
        &self,
        (tx, tz): (i64, i64),
        each: &mut dyn FnMut(&CaveTheme, &wanderdelve_ground::CaveBake),
    ) {
        let (x0, z0) = (tx as f32 * TILE_FT as f32, tz as f32 * TILE_FT as f32);
        let (x1, z1) = (x0 + TILE_FT as f32, z0 + TILE_FT as f32);
        for c in TileSource::caves(self) {
            let b = c.bounds;
            if b[0] >= x1 || b[3] <= x0 || b[2] >= z1 || b[5] <= z0 {
                continue;
            }
            let theme = self.cave_theme(&c.slug);
            if theme.clutter.is_empty() {
                continue;
            }
            if let Some(bake) = self.cave_cut_of(&c.slug).ok().flatten() {
                each(&theme, &bake);
            }
        }
    }

    fn cave_entrances(&self) -> Arc<Vec<CaveEntrance>> {
        Ground::cave_entrances(self).unwrap_or_else(|e| {
            eprintln!("couldn't read the cave entrances: {e}");
            Arc::default()
        })
    }

    fn tile(&self, tx: i64, tz: i64) -> Option<DrawnTile> {
        self.drawn_tile(tx, tz).unwrap_or_else(|e| {
            eprintln!("couldn't read tile {tx}, {tz}: {e}");
            None
        })
    }

    fn far_tiles(&self) -> Vec<(i64, i64)> {
        self.tiles()
    }

    fn platters(&self) -> Platters {
        Ground::platters(self).unwrap_or_else(|e| {
            eprintln!("couldn't read the platters: {e}");
            Vec::new()
        })
    }

    fn caves(&self) -> Vec<CaveNetwork> {
        let boxes = self.cave_boxes().unwrap_or_else(|e| {
            eprintln!("couldn't read the cave layout: {e}");
            Default::default()
        });
        boxes
            .iter()
            .filter_map(|b| {
                Some(CaveNetwork {
                    slug: b.slug.clone(),
                    bounds: b.bounds?.map(|v| v as f32),
                    version: 0,
                })
            })
            .chain(
                self.cave_joins()
                    .unwrap_or_default()
                    .iter()
                    .map(|p| CaveNetwork::of_join(p, 0)),
            )
            .collect()
    }

    fn plate_slabs(&self, px: i64, pz: i64) -> Vec<Slab> {
        Ground::plate_slabs(self, px, pz).unwrap_or_else(|e| {
            eprintln!("couldn't read plate {px}, {pz}'s slabs: {e}");
            Vec::new()
        })
    }

    fn ground_height(&self, x: f64, z: f64) -> Option<f64> {
        self.height_at(x, z).ok().flatten()
    }

    fn bare_joins(&self) -> Vec<Vec<[f64; 2]>> {
        let joins = Ground::bare_joins(self).unwrap_or_default();
        joins.iter().flat_map(|p| p.bare_rings()).collect()
    }

    fn water_level(&self, x: f64, z: f64) -> Option<f64> {
        self.water_at(x, z).ok().flatten().map(|(level, _)| level)
    }

    fn cave_air(&self, x: f64, z: f64) -> Vec<[f64; 2]> {
        self.baked_air(x, z)
            .map(|spans| spans.iter().map(|s| [s.span.floor, s.span.ceiling]).collect())
            .unwrap_or_default()
    }

    fn near_caves(&self, x: f64, z: f64) -> bool {
        Ground::near_caves(self, x, z).unwrap_or(false)
    }

    fn tile_things(&self, tx: i64, tz: i64) -> Vec<wanderdelve_ground::Thing> {
        self.things_in_tile(tx, tz).unwrap_or_else(|e| {
            eprintln!("couldn't read tile {tx}, {tz}'s objects: {e}");
            Vec::new()
        })
    }

    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<PlacedObject> {
        let things = self.things_in_tile(tx, tz).unwrap_or_else(|e| {
            eprintln!("couldn't read tile {tx}, {tz}'s objects: {e}");
            Vec::new()
        });
        let mut out: Vec<_> = things.into_iter().map(PlacedObject::from).collect();
        out.extend(built_into_tile(self, (tx, tz), self.slug()));
        out
    }

    fn plate_structures(&self, px: i64, pz: i64) -> Vec<(Placement, Arc<Structure>)> {
        Ground::plate_structures(self, px, pz).unwrap_or_else(|e| {
            eprintln!("couldn't read plate {px}, {pz}'s structures: {e}");
            Vec::new()
        })
    }

    fn cave_theme_at(&self, at: [f64; 3]) -> Option<CaveTheme> {
        let network = self.caves().into_iter().find(|c| in_box(c.bounds, at))?;
        Some(self.cave_themed(&network.slug).theme_at(at).clone())
    }

    fn cave_decals(&self, slug: &str) -> Vec<crate::ground::cave_decals::Decal> {
        let stored = Ground::cave_decals(self, slug).unwrap_or_else(|e| {
            eprintln!("couldn't read cave {slug}'s decals: {e}");
            Default::default()
        });
        stored
            .iter()
            .filter_map(crate::ground::cave_decals::drawn)
            .collect()
    }

    fn cave_mesh(&self, slug: &str) -> Option<Vec<CaveVertex>> {
        let in_mouth = |x, z| self.in_mouth(x, z).unwrap_or(false);
        if let Some((piece, theme)) = self.cave_join_drawn(slug).ok().flatten() {
            return Some(join_mesh(self, &piece, &theme));
        }
        let bake = self.cave_cut_of(slug).unwrap_or_else(|e| {
            eprintln!("couldn't read cave {slug}'s bake: {e}");
            None
        })?;
        let backs = bake.backs(&self.joins_of(slug).unwrap_or_default());
        let backs = std::iter::once((&backs.0[..], &backs.1[..]));
        Some(mesh_on(
            self,
            &in_mouth,
            bake.meshes().chain(backs),
            &self.cave_themed(slug),
        ))
    }
}

/// The tiles within `sight_ft` of (x, z): those any of whose ground is that near, nearest first.
pub fn within(x: f32, z: f32, sight_ft: f32) -> Vec<(i64, i64)> {
    let tile = TILE_FT as f32;
    let reach = (sight_ft / tile).ceil() as i64 + 1;
    let (cx, cz) = ((x / tile).floor() as i64, (z / tile).floor() as i64);
    let mut out = Vec::new();
    for tz in cz - reach..=cz + reach {
        for tx in cx - reach..=cx + reach {
            let near_x = x.clamp(tx as f32 * tile, (tx + 1) as f32 * tile);
            let near_z = z.clamp(tz as f32 * tile, (tz + 1) as f32 * tile);
            let ft = (near_x - x).hypot(near_z - z);
            if ft <= sight_ft {
                out.push((ft, (tx, tz)));
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter().map(|(_, tile)| tile).collect()
}

/// The slots tiles are kept in, the tiles known to be missing, and those kept that have changed
/// and are to be read again.
pub struct Slots {
    capacity: u32,
    by_tile: HashMap<(i64, i64), u32>,
    free: Vec<u32>,
    absent: HashSet<(i64, i64)>,
    stale: HashSet<(i64, i64)>,
}

impl Slots {
    pub fn new(capacity: u32) -> Slots {
        Slots {
            capacity,
            by_tile: HashMap::new(),
            free: (0..capacity).rev().collect(),
            absent: HashSet::new(),
            stale: HashSet::new(),
        }
    }

    /// Lets go of every tile not in `wanted`, and gives those in it to read: those kept that have
    /// changed, then those not yet kept or known missing, as many as there are free slots, each in
    /// `wanted`'s order.
    pub fn update(&mut self, wanted: &[(i64, i64)]) -> Vec<(i64, i64)> {
        let keep: HashSet<_> = wanted.iter().copied().collect();
        let gone: Vec<_> = self
            .by_tile
            .keys()
            .filter(|tile| !keep.contains(tile))
            .copied()
            .collect();
        for tile in gone {
            if let Some(slot) = self.by_tile.remove(&tile) {
                self.free.push(slot);
            }
        }
        self.absent.retain(|tile| keep.contains(tile));
        self.stale.retain(|tile| self.by_tile.contains_key(tile));
        let stale = wanted.iter().filter(|tile| self.stale.contains(tile));
        let new = wanted
            .iter()
            .filter(|tile| !self.by_tile.contains_key(tile) && !self.absent.contains(tile))
            .take(self.free.len());
        stale.chain(new).copied().collect()
    }

    /// Notes that these tiles have changed: those kept are read again into the slots they have,
    /// drawn as they were till then, and those known missing are asked for again.
    pub fn changed(&mut self, tiles: &[(i64, i64)]) {
        for tile in tiles {
            self.absent.remove(tile);
            if self.by_tile.contains_key(tile) {
                self.stale.insert(*tile);
            }
        }
    }

    /// The slot for tile `tile` read: the one it has, read again, or a free one, or none if every
    /// slot's taken.
    pub fn place(&mut self, tile: (i64, i64)) -> Option<u32> {
        if let Some(&slot) = self.by_tile.get(&tile) {
            self.stale.remove(&tile);
            return Some(slot);
        }
        self.take(tile)
    }

    /// Gives tile a slot, or none if every slot's taken.
    pub fn take(&mut self, tile: (i64, i64)) -> Option<u32> {
        let slot = self.free.pop()?;
        self.by_tile.insert(tile, slot);
        Some(slot)
    }

    /// Notes that tile has no ground, so it isn't asked for again while it's wanted. One kept that
    /// has none now lets its slot go.
    pub fn missing(&mut self, tile: (i64, i64)) {
        if let Some(slot) = self.by_tile.remove(&tile) {
            self.free.push(slot);
        }
        self.stale.remove(&tile);
        self.absent.insert(tile);
    }

    /// The tiles kept and their slots.
    pub fn kept(&self) -> impl Iterator<Item = ((i64, i64), u32)> + '_ {
        self.by_tile.iter().map(|(&tile, &slot)| (tile, slot))
    }

    pub fn capacity(&self) -> u32 {
        self.capacity
    }
}

/// The columns of `flooded` in tile `tile`, each its northwest corner and its spans.
/// The falls of `flooded` that stand in tile (tx, tz).
pub fn falls_in_tile(
    flooded: &wanderdelve_ground::cave_pools::Flooded,
    (tx, tz): (i64, i64),
) -> Vec<wanderdelve_ground::cave_pools::Fall> {
    let tile = |v: f64| (v / TILE_FT).floor() as i64;
    let f = flooded.falls.iter();
    f.filter(|f| (tile(f.at[0]), tile(f.at[1])) == (tx, tz))
        .copied()
        .collect()
}

pub fn in_tile(
    flooded: &wanderdelve_ground::cave_pools::Flooded,
    (tx, tz): (i64, i64),
) -> Vec<([f64; 2], wanderdelve_ground::cave_pools::Wet)> {
    let tile = |v: f64| (v / TILE_FT).floor() as i64;
    flooded
        .columns()
        .filter(|(at, _)| (tile(at[0]), tile(at[1])) == (tx, tz))
        .flat_map(|(at, spans)| spans.iter().map(move |w| (at, *w)))
        .collect()
}

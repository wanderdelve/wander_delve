//! A Land's ground as the editor holds it, shared with whatever draws it: the app's view reads
//! it on its own thread while the editor changes it, and hears which tiles changed.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use wanderdelve_ground::paint::{self, POINTS, Paint, SPOTS};
use wanderdelve_ground::plate::code_flow;
use wanderdelve_ground::{
    Biomes, CELL_CORNERS, CELL_FT, CHUNK_CELLS, DrawnTile, TILE_CELLS, face_height, face_slope, splits_down,
};
use wanderdelve_source::edit::Corner;
use wanderdelve_source::grid::{CELLS, CORNERS, SMALL, Water};

/// The cells a 64 ft water chunk is a side.
const SMALL_CELLS: usize = CELLS / SMALL;
use wanderdelve_source::land::{Ground, SquarePaint};
use wanderdelve_source::placements::{Placement, Placements};

/// 64 ft squares a tile's side.
pub const TILE_SQUARES: i64 = (TILE_CELLS / CHUNK_CELLS) as i64;

/// A Land's ground, shared between the editor and drawing.
pub struct Terrain {
    ground: RwLock<Ground>,
    /// The trees and objects placed on it.
    placed: RwLock<Placements>,
    /// The tiles changed since each that draws from them last asked.
    changed: Mutex<BTreeMap<Draws, BTreeSet<(i64, i64)>>>,
    /// The structures placed on it, each with its plan, for drawing.
    structures: RwLock<Vec<DrawnStructure>>,
    /// The slabs on it, for drawing.
    slabs: RwLock<Vec<wanderdelve_ground::Slab>>,
    /// The 4096 ft plates whose structures or slabs changed, for drawing.
    changed_plates: Mutex<BTreeSet<(i64, i64)>>,
    /// The roads and worn areas, which paint the cells they cover.
    roads: RwLock<wanderdelve_ground::road_cells::RoadCells>,
    /// The caves under it.
    pub(crate) drawn_caves: crate::drawn_caves::DrawnCaves,
    /// How many times it's been changed.
    edits: AtomicU64,
    /// How many times the structures on it have.
    structure_edits: AtomicU64,
}

/// What draws from the ground's tiles, each hearing of the changed ones apart from the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Draws {
    Ground,
    /// The ground from afar.
    Far,
    /// The trees and objects placed.
    Objects,
    Clutter,
    /// What placed lights shine on and are shaded by.
    Lights,
}

impl Draws {
    pub(crate) const ALL: [Draws; 5] = [
        Draws::Ground,
        Draws::Far,
        Draws::Objects,
        Draws::Clutter,
        Draws::Lights,
    ];
}

/// A structure placed on the ground, with its plan.
pub type DrawnStructure = (wanderdelve_ground::Placement, Arc<wanderdelve_ground::Structure>);

/// A cell too steep to walk: its northwest corner, and its corners' heights in feet, northwest,
/// northeast, southwest and southeast.
pub type SteepCell = ((i64, i64), [f64; 4]);

impl Terrain {
    pub fn new(ground: Ground) -> Terrain {
        Terrain::with(ground, Placements::default())
    }

    /// The ground with what's placed on it.
    pub fn with(ground: Ground, placed: Placements) -> Terrain {
        Terrain {
            ground: RwLock::new(ground),
            placed: RwLock::new(placed),
            changed: Mutex::default(),
            structures: RwLock::new(Vec::new()),
            slabs: RwLock::new(Vec::new()),
            changed_plates: Mutex::new(BTreeSet::new()),
            roads: RwLock::new(Default::default()),
            drawn_caves: Default::default(),
            edits: AtomicU64::new(0),
            structure_edits: AtomicU64::new(0),
        }
    }

    /// Changes the ground by `f`, which gives the corners it changed, so their tiles are drawn
    /// again.
    pub fn edit(&self, f: impl FnOnce(&mut Ground) -> Vec<Corner>) {
        let corners = f(&mut self.ground.write().expect("the editor's ground"));
        self.edits.fetch_add(1, Ordering::Relaxed);
        let cells = TILE_CELLS as i64;
        // A corner on an edge is every tile's that meets there.
        let meet = |g: i64| [(g - 1).div_euclid(cells), g.div_euclid(cells)];
        let tiles: BTreeSet<(i64, i64)> = corners
            .iter()
            .flat_map(|&(gx, gz)| {
                meet(gz)
                    .into_iter()
                    .flat_map(move |tz| meet(gx).map(|tx| (tx, tz)))
            })
            .collect();
        // Foundations go down to the ground.
        let home = |v: f64| (v / wanderdelve_ground::PLATE_FT).floor() as i64;
        let standing = self.structures.read().expect("the editor's structures");
        let plates: Vec<(i64, i64)> = standing
            .iter()
            .filter(|(p, _)| p.tiles.iter().any(|t| tiles.contains(&(t[0], t[1]))))
            .map(|(p, _)| (home(p.at[0]), home(p.at[2])))
            .collect();
        drop(standing);
        self.changed_plates
            .lock()
            .expect("the editor's changed plates")
            .extend(plates);
        let tiles: Vec<_> = tiles.into_iter().collect();
        self.drawn_caves.ground_changed(&tiles);
        self.mark(tiles);
    }

    /// Marks these tiles to be drawn again by everything that draws from them.
    pub(crate) fn mark(&self, tiles: Vec<(i64, i64)>) {
        self.mark_for(&Draws::ALL, &tiles);
    }

    /// Marks these tiles to be drawn again by each of `by`.
    pub(crate) fn mark_for(&self, by: &[Draws], tiles: &[(i64, i64)]) {
        let mut changed = self.changed.lock().expect("the editor's changed tiles");
        for &by in by {
            changed.entry(by).or_default().extend(tiles);
        }
    }

    /// Changes the ground and what's placed on it by `f`, which gives the corners it changed, so
    /// their tiles are drawn again.
    pub fn edit_all(&self, f: impl FnOnce(&mut Ground, &mut Placements) -> Vec<Corner>) {
        let mut placed = self.placed.write().expect("the editor's placements");
        self.edit(|ground| f(ground, &mut placed));
    }

    /// What `f` gives of what's placed on the ground.
    pub fn read_placed<T>(&self, f: impl FnOnce(&Placements) -> T) -> T {
        f(&self.placed.read().expect("the editor's placements"))
    }

    /// What's placed in tile (tx, tz).
    pub fn placed_in(&self, tx: i64, tz: i64) -> Vec<Placement> {
        let (x0, z0) = (tx as f64 * 512.0, tz as f64 * 512.0);
        let per = (CELLS / TILE_CELLS) as i64;
        let (Ok(cx), Ok(cz)) = (
            i32::try_from(tx.div_euclid(per)),
            i32::try_from(tz.div_euclid(per)),
        ) else {
            return Vec::new();
        };
        self.read_placed(|p| {
            p.chunk(cx, cz)
                .iter()
                .filter(|p| p.x() >= x0 && p.x() < x0 + 512.0 && p.z() >= z0 && p.z() < z0 + 512.0)
                .cloned()
                .collect()
        })
    }

    /// How many times it's been changed: a new number means the ground may be different.
    pub fn edits(&self) -> u64 {
        self.edits.load(Ordering::Relaxed)
    }

    /// What `f` gives of the ground as it is.
    pub fn read<T>(&self, f: impl FnOnce(&Ground) -> T) -> T {
        f(&self.ground.read().expect("the editor's ground"))
    }

    /// What `f` gives of the ground, changing it but drawing nothing again: for saving, which
    /// changes what's to be written and not the heights.
    pub(crate) fn with_ground<T>(&self, f: impl FnOnce(&mut Ground, &mut Placements) -> T) -> T {
        let mut placed = self.placed.write().expect("the editor's placements");
        f(
            &mut self.ground.write().expect("the editor's ground"),
            &mut placed,
        )
    }

    /// The tiles whose ground changed since it was last asked, in order.
    pub fn take_changed(&self) -> Vec<(i64, i64)> {
        self.take_changed_for(Draws::Ground)
    }

    /// The tiles changed since `by` last asked, in order.
    pub fn take_changed_for(&self, by: Draws) -> Vec<(i64, i64)> {
        let mut changed = self.changed.lock().expect("the editor's changed tiles");
        changed.remove(&by).unwrap_or_default().into_iter().collect()
    }

    /// How many times the structures on it have changed.
    pub fn structure_edits(&self) -> u64 {
        self.structure_edits.load(Ordering::Relaxed)
    }

    /// The structures placed, with their plans.
    pub fn structures(&self) -> Vec<DrawnStructure> {
        self.structures.read().expect("the editor's structures").clone()
    }

    /// The structures whose anchors are in 4096 ft plate (px, pz), with their plans.
    pub fn plate_structures(&self, px: i64, pz: i64) -> Vec<DrawnStructure> {
        let home = |v: f64| (v / wanderdelve_ground::PLATE_FT).floor() as i64;
        let all = self.structures.read().expect("the editor's structures");
        all.iter()
            .filter(|(p, _)| (home(p.at[0]), home(p.at[2])) == (px, pz))
            .cloned()
            .collect()
    }

    /// Sets the structures placed to `now`, and the tiles of those that changed, as they were and
    /// as they are, to be drawn again, with their plates.
    pub fn set_structures(&self, now: Vec<DrawnStructure>) {
        let mut all = self.structures.write().expect("the editor's structures");
        let same = |a: &DrawnStructure, b: &DrawnStructure| a.0 == b.0 && Arc::ptr_eq(&a.1, &b.1);
        let mut tiles = BTreeSet::new();
        for s in all.iter().filter(|a| !now.iter().any(|b| same(a, b))) {
            tiles.extend(s.0.tiles.iter().map(|t| (t[0], t[1])));
        }
        for s in now.iter().filter(|b| !all.iter().any(|a| same(a, b))) {
            tiles.extend(s.0.tiles.iter().map(|t| (t[0], t[1])));
        }
        *all = now;
        drop(all);
        if tiles.is_empty() {
            return;
        }
        let per = wanderdelve_ground::PLATE_TILES;
        self.changed_plates
            .lock()
            .expect("the editor's changed plates")
            .extend(
                tiles
                    .iter()
                    .map(|&(tx, tz)| (tx.div_euclid(per), tz.div_euclid(per))),
            );
        self.edits.fetch_add(1, Ordering::Relaxed);
        self.structure_edits.fetch_add(1, Ordering::Relaxed);
        self.mark(tiles.into_iter().collect());
    }

    /// The slabs whose `at`s are in 4096 ft plate (px, pz), as the ground sorts them.
    pub fn plate_slabs(&self, px: i64, pz: i64) -> Vec<wanderdelve_ground::Slab> {
        let home = |v: f64| (v / wanderdelve_ground::PLATE_FT).floor() as i64;
        let all = self.slabs.read().expect("the editor's slabs");
        all.iter()
            .filter(|s| (home(s.at[0]), home(s.at[2])) == (px, pz))
            .cloned()
            .collect()
    }

    /// Sets the slabs to `now`, and the plates of those that changed, as they were and as they
    /// are, to be drawn again, with the tiles under them.
    pub fn set_slabs(&self, now: Vec<wanderdelve_ground::Slab>) {
        let mut all = self.slabs.write().expect("the editor's slabs");
        let home = |v: f64| (v / wanderdelve_ground::PLATE_FT).floor() as i64;
        let tile = |v: f64| (v / wanderdelve_ground::TILE_FT).floor() as i64;
        let mut plates = BTreeSet::new();
        let mut tiles = BTreeSet::new();
        let changed = all
            .iter()
            .filter(|a| !now.contains(a))
            .chain(now.iter().filter(|b| !all.contains(b)));
        for s in changed {
            plates.insert((home(s.at[0]), home(s.at[2])));
            let corners = s.face(&s.outline);
            let (x0, x1) = corners
                .iter()
                .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[0]), b.max(p[0])));
            let (z0, z1) = corners
                .iter()
                .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[2]), b.max(p[2])));
            for tz in tile(z0)..=tile(z1) {
                for tx in tile(x0)..=tile(x1) {
                    tiles.insert((tx, tz));
                }
            }
        }
        *all = now;
        drop(all);
        if plates.is_empty() {
            return;
        }
        self.changed_plates
            .lock()
            .expect("the editor's changed plates")
            .extend(plates);
        self.edits.fetch_add(1, Ordering::Relaxed);
        let tiles: Vec<_> = tiles.into_iter().collect();
        self.mark_for(&[Draws::Objects, Draws::Clutter, Draws::Lights], &tiles);
    }

    /// Tile (tx, tz)'s cells' road kinds, as the ground has them, or None where no road or worn
    /// area marks one.
    pub fn tile_road(&self, tx: i64, tz: i64) -> Option<Vec<u8>> {
        self.roads.read().expect("the editor's roads").tile(tx, tz)
    }

    /// Sets the roads and worn areas to `now`, and the tiles where their cells may differ to be
    /// drawn again.
    pub fn set_roads(&self, now: wanderdelve_ground::road_cells::RoadCells) {
        let mut roads = self.roads.write().expect("the editor's roads");
        let tiles: Vec<(i64, i64)> = roads
            .changed(&now)
            .into_iter()
            .flat_map(crate::roads::tiles_of)
            .collect();
        *roads = now;
        drop(roads);
        if tiles.is_empty() {
            return;
        }
        self.mark_for(&[Draws::Ground, Draws::Far, Draws::Clutter], &tiles);
        self.edits.fetch_add(1, Ordering::Relaxed);
    }

    /// The 4096 ft plates whose structures or slabs changed since it was last asked, in order.
    pub fn take_changed_plates(&self) -> Vec<(i64, i64)> {
        let mut changed = self.changed_plates.lock().expect("the editor's changed plates");
        std::mem::take(&mut *changed).into_iter().collect()
    }

    /// Where the ground is, in feet: its chunks' west, north, east and south edges, or None for
    /// ground with no chunks.
    pub fn bounds(&self) -> Option<[f64; 4]> {
        self.read(|g| {
            let chunks: Vec<_> = g.chunks().collect();
            let size = CELLS as f64 * CELL_FT;
            let west = chunks.iter().map(|c| c.0).min()?;
            let north = chunks.iter().map(|c| c.1).min()?;
            let east = chunks.iter().map(|c| c.0).max()? + 1;
            let south = chunks.iter().map(|c| c.1).max()? + 1;
            Some([west, north, east, south].map(|e| f64::from(e) * size))
        })
    }

    /// Tile (tx, tz)'s corner heights in feet, `CELL_CORNERS` a side, row by row, or None off the
    /// ground.
    pub fn tile_heights(&self, tx: i64, tz: i64) -> Option<Vec<f32>> {
        let per = (CELLS / TILE_CELLS) as i64;
        let (cx, cz) = (tx.div_euclid(per), tz.div_euclid(per));
        let (ti, tj) = (tx.rem_euclid(per) as usize, tz.rem_euclid(per) as usize);
        let ground = self.ground.read().expect("the editor's ground");
        let chunk = ground.chunk(i32::try_from(cx).ok()?, i32::try_from(cz).ok()?)?;
        let (gi, gj) = (ti * TILE_CELLS, tj * TILE_CELLS);
        let mut heights = Vec::with_capacity(CELL_CORNERS * CELL_CORNERS);
        for j in 0..CELL_CORNERS {
            for i in 0..CELL_CORNERS {
                heights.push(*chunk.heights.get((gj + j) * CORNERS + gi + i) as f32 / 4.0);
            }
        }
        Some(heights)
    }

    /// Tile (tx, tz)'s cells' terrain codes, `TILE_CELLS` a side, row by row, or None off the
    /// ground.
    pub fn tile_terrain(&self, tx: i64, tz: i64) -> Option<Vec<u16>> {
        let per = (CELLS / TILE_CELLS) as i64;
        let (cx, cz) = (tx.div_euclid(per), tz.div_euclid(per));
        let (ti, tj) = (tx.rem_euclid(per) as usize, tz.rem_euclid(per) as usize);
        let ground = self.ground.read().expect("the editor's ground");
        let chunk = ground.chunk(i32::try_from(cx).ok()?, i32::try_from(cz).ok()?)?;
        let (gi, gj) = (ti * TILE_CELLS, tj * TILE_CELLS);
        let mut cells = Vec::with_capacity(TILE_CELLS * TILE_CELLS);
        for j in 0..TILE_CELLS {
            for i in 0..TILE_CELLS {
                cells.push(*chunk.terrain.get((gj + j) * CELLS + gi + i));
            }
        }
        Some(cells)
    }

    /// Tile (tx, tz) as the renderer draws it, its cells' terrains as `biomes` lists them, and
    /// its paint where any of it's painted; None off the ground.
    pub fn drawn_tile(&self, tx: i64, tz: i64, biomes: Arc<Biomes>) -> Option<DrawnTile> {
        let heights = self.tile_heights(tx, tz)?;
        let (level, kind) = match self.tile_water(tx, tz) {
            Some((level, kind)) => (Some(level), kind),
            None => (None, Vec::new()),
        };
        let codes = self.tile_terrain(tx, tz)?;
        Some(DrawnTile {
            terrain: codes.iter().map(|&c| biomes.place(c)).collect(),
            biomes,
            level,
            kind,
            flow: self.tile_flow(tx, tz),
            paint: self.tile_paint(tx, tz),
            mouth: self.tile_mouth(tx, tz, &heights),
            heights,
            road: self.tile_road(tx, tz),
            ways: self.roads.read().expect("the editor's roads").ways(tx, tz),
        })
    }

    /// Tile (tx, tz)'s paint, a chunk no one painted having no looks; None where none of it's
    /// painted or it's off the ground.
    pub fn tile_paint(&self, tx: i64, tz: i64) -> Option<Paint> {
        let squares: Vec<SquarePaint> = self.read(|g| {
            (0..TILE_SQUARES * TILE_SQUARES)
                .map(|c| {
                    g.paint(
                        tx * TILE_SQUARES + c % TILE_SQUARES,
                        tz * TILE_SQUARES + c / TILE_SQUARES,
                    )
                })
                .collect::<Option<_>>()
        })?;
        if squares.iter().all(SquarePaint::is_none) {
            return None;
        }
        let mut out = Paint {
            chunks: Vec::with_capacity(squares.len()),
            maps: Default::default(),
        };
        for (c, square) in squares.iter().enumerate() {
            out.chunks.push(chunk_of(square));
            for (&n, blend) in &square.blends {
                let mut map = [0u8; SPOTS * SPOTS * 3];
                for (s, &v) in blend.iter().enumerate() {
                    map[s * 3] = (v & 15) as u8;
                    map[s * 3 + 1] = ((v >> 4) & 15) as u8;
                    map[s * 3 + 2] = (v >> 8) as u8;
                }
                out.maps.insert(cell_of(c, usize::from(n)), map);
            }
        }
        Some(out)
    }

    /// The tiles its chunks cover.
    pub fn tiles(&self) -> Vec<(i64, i64)> {
        let per = (CELLS / TILE_CELLS) as i64;
        self.read(|g| {
            g.chunks()
                .flat_map(|(cx, cz)| {
                    let (x0, z0) = (i64::from(cx) * per, i64::from(cz) * per);
                    (0..per).flat_map(move |j| (0..per).map(move |i| (x0 + i, z0 + j)))
                })
                .collect()
        })
    }

    /// Marks every tile changed, so all are drawn again, as when what the cells' terrains mean
    /// has changed.
    pub fn touch_all(&self) {
        let tiles = self.tiles();
        self.edits.fetch_add(1, Ordering::Relaxed);
        self.mark(tiles);
    }

    /// Tile (tx, tz)'s water as the renderer takes it: each cell's surface in feet, NaN where
    /// it's dry, and its type (`wanderdelve_ground::WATER_TYPES`), row by row; None where the
    /// tile's dry or off the ground.
    pub fn tile_water(&self, tx: i64, tz: i64) -> Option<(Vec<f32>, Vec<u8>)> {
        let per = (TILE_CELLS / SMALL_CELLS) as i64;
        let cells = TILE_CELLS * TILE_CELLS;
        let (mut level, mut kind) = (vec![f32::NAN; cells], vec![0u8; cells]);
        let mut any = false;
        self.read(|g| {
            for sj in 0..per {
                for si in 0..per {
                    let Some(w) = g.water(tx * per + si, tz * per + sj) else {
                        continue;
                    };
                    if w.kind == 0 || w.wet == 0 {
                        continue;
                    }
                    any = true;
                    for k in 0..SMALL_CELLS * SMALL_CELLS {
                        if w.wet >> k & 1 == 1 {
                            let (ci, cj) = (k % SMALL_CELLS, k / SMALL_CELLS);
                            let cell = (sj as usize * SMALL_CELLS + cj) * TILE_CELLS
                                + si as usize * SMALL_CELLS
                                + ci;
                            level[cell] = w.level as f32 / 4.0;
                            kind[cell] = w.kind - 1;
                        }
                    }
                }
            }
        });
        any.then_some((level, kind))
    }

    /// How tile (tx, tz)'s water runs as the renderer takes it: each cell's way east and south, feet
    /// a second, row by row; None where it's all still.
    pub fn tile_flow(&self, tx: i64, tz: i64) -> Option<Vec<f32>> {
        let per = (TILE_CELLS / SMALL_CELLS) as i64;
        let mut out: Option<Vec<f32>> = None;
        self.read(|g| {
            for (sj, si) in (0..per).flat_map(|sj| (0..per).map(move |si| (sj, si))) {
                let Some(flows) = g.flows(tx * per + si, tz * per + sj) else {
                    continue;
                };
                let out = out.get_or_insert_with(|| vec![0.0; TILE_CELLS * TILE_CELLS * 2]);
                for (k, &code) in flows.iter().enumerate() {
                    let (ci, cj) = (k % SMALL_CELLS, k / SMALL_CELLS);
                    let cell = (sj as usize * SMALL_CELLS + cj) * TILE_CELLS + si as usize * SMALL_CELLS + ci;
                    (out[2 * cell], out[2 * cell + 1]) = code_flow(i64::from(code));
                }
            }
        });
        out
    }

    /// The water over (x, z), or None where it's dry or off the ground.
    fn water_over(&self, x: f64, z: f64) -> Option<Water> {
        let (gx, gz) = ((x / CELL_FT).floor() as i64, (z / CELL_FT).floor() as i64);
        let n = CELLS as i64;
        let (cx, cz) = (
            i32::try_from(gx.div_euclid(n)).ok()?,
            i32::try_from(gz.div_euclid(n)).ok()?,
        );
        let (i, j) = (gx.rem_euclid(n) as usize, gz.rem_euclid(n) as usize);
        self.read(|g| {
            let water = g
                .chunk(cx, cz)?
                .water
                .get((j / SMALL_CELLS) * SMALL + i / SMALL_CELLS);
            let bit = (j % SMALL_CELLS) * SMALL_CELLS + i % SMALL_CELLS;
            (water.kind > 0 && water.wet >> bit & 1 == 1).then_some(*water)
        })
    }

    /// The water's level over (x, z) in feet, or None where it's dry or off the ground.
    pub fn water_at(&self, x: f64, z: f64) -> Option<f64> {
        self.water_over(x, z).map(|w| f64::from(w.level) / 4.0)
    }

    /// The water's type at (x, z), an index into `WATER_TYPES`, or None where it's dry or off the
    /// ground.
    pub fn water_kind_at(&self, x: f64, z: f64) -> Option<usize> {
        self.water_over(x, z).map(|w| usize::from(w.kind - 1))
    }

    /// Whether (x, z) is on a slab, or within `by` ft of one across the ground.
    pub fn on_slab(&self, x: f64, z: f64, by: f64) -> bool {
        let all = self.slabs.read().expect("the editor's slabs");
        let steep = (50f64).to_radians().tan();
        all.iter().filter(|s| s.near(x, z, by)).any(|s| {
            [(0.0, 0.0), (by, 0.0), (-by, 0.0), (0.0, by), (0.0, -by)]
                .iter()
                .any(|(dx, dz)| !s.footholds(x + dx, z + dz, steep).is_empty())
        })
    }

    /// How steep cell (gx, gz)'s steeper face is, degrees, measured on the face as the game
    /// measures it, or None off the ground.
    pub fn steepness(&self, gx: i64, gz: i64) -> Option<f64> {
        self.read(|g| Some(steepness(gx, gz, corners(g, gx, gz)?)))
    }

    /// The cells from (west, north) to (east, south), inclusive, steeper than `limit` degrees.
    pub fn too_steep(&self, west: i64, north: i64, east: i64, south: i64, limit: f64) -> Vec<SteepCell> {
        self.read(|g| {
            let mut out = Vec::new();
            for gz in north..=south {
                for gx in west..=east {
                    if let Some(c) = corners(g, gx, gz)
                        && steepness(gx, gz, c) > limit
                    {
                        out.push(((gx, gz), c));
                    }
                }
            }
            out
        })
    }

    /// The heights you can stand at at (x, z), feet: the ground's, and the floors of the slabs and
    /// structures over it.
    pub fn stands_at(&self, x: f64, z: f64) -> Vec<f64> {
        let steep = crate::walking::WALK_DEG.to_radians().tan();
        let mut out: Vec<f64> = self.height_at(x, z).into_iter().collect();
        let slabs = self.slabs.read().expect("the editor's slabs");
        out.extend(
            slabs
                .iter()
                .filter(|s| s.near(x, z, 0.0))
                .flat_map(|s| s.footholds(x, z, steep)),
        );
        drop(slabs);
        for (p, plan) in self.structures() {
            let placed =
                wanderdelve_ground::place(Arc::new(wanderdelve_ground::prepare(&plan)), p.at, p.turn);
            if placed.in_footprint(x, z) {
                out.extend(placed.footholds(x, z, steep));
            }
        }
        out
    }

    /// The ground's height at (x, z) in feet, on the face of its cell it's over, as the game has
    /// it, or None off the ground.
    /// Its heights, as cave carving reads the ground.
    pub fn heights(&self) -> impl Fn(f64, f64) -> Option<f64> + '_ {
        move |x, z| self.height_at(x, z)
    }

    pub fn height_at(&self, x: f64, z: f64) -> Option<f64> {
        self.face_at(x, z).map(|(height, _)| height)
    }

    /// The ground's height at (x, z), and how steep its face there is, rise over run, or None off
    /// the ground.
    pub fn face_at(&self, x: f64, z: f64) -> Option<(f64, f64)> {
        let (gx, gz) = (x / CELL_FT, z / CELL_FT);
        let (i, j) = (gx.floor(), gz.floor());
        let (fu, fv) = (gx - i, gz - j);
        let (i, j) = (i as i64, j as i64);
        self.read(|g| {
            let [nw, ne, sw, se] = corners(g, i, j)?;
            let down = splits_down(i, j);
            Some((
                face_height(nw, ne, sw, se, fu, fv, down),
                face_slope(nw, ne, sw, se, fu, fv, CELL_FT, down),
            ))
        })
    }
}

/// Cell (gx, gz)'s corners' heights in feet, northwest, northeast, southwest and southeast, or None
/// off the ground.
fn corners(g: &Ground, gx: i64, gz: i64) -> Option<[f64; 4]> {
    let h = |di: i64, dj: i64| g.height(gx + di, gz + dj).map(|h| f64::from(h) / 4.0);
    Some([h(0, 0)?, h(1, 0)?, h(0, 1)?, h(1, 1)?])
}

/// How steep cell (gx, gz), with corners `[nw, ne, sw, se]`, is on its steeper face, degrees.
fn steepness(gx: i64, gz: i64, [nw, ne, sw, se]: [f64; 4]) -> f64 {
    let down = splits_down(gx, gz);
    [(0.75, 0.25), (0.25, 0.75)]
        .map(|(fu, fv)| face_slope(nw, ne, sw, se, fu, fv, CELL_FT, down))
        .into_iter()
        .fold(0.0, f64::max)
        .atan()
        .to_degrees()
}

/// The cell of a tile that cell `n` of its chunk `c` is, by their places, row by row.
pub fn cell_of(c: usize, n: usize) -> usize {
    let side = TILE_SQUARES as usize;
    let (ci, cj) = ((c % side) * CHUNK_CELLS, (c / side) * CHUNK_CELLS);
    (cj + n / CHUNK_CELLS) * TILE_CELLS + ci + n % CHUNK_CELLS
}

/// A square's paint as a tile's chunk: no looks where it's not painted.
pub fn chunk_of(square: &SquarePaint) -> paint::Chunk {
    let p = &square.paint;
    let looks: Vec<u16> = p
        .looks
        .iter()
        .copied()
        .take_while(|&l| l != wanderdelve_source::grid::Paint::NONE)
        .collect();
    let over = looks.len().saturating_sub(1);
    let weights = (over > 0).then(|| {
        let mut w = vec![0u8; POINTS * POINTS * 3];
        for layer in 0..over {
            for point in 0..POINTS * POINTS {
                w[point * 3 + layer] = p.weights[layer][point];
            }
        }
        w
    });
    paint::Chunk {
        looks,
        weights,
        patches: p.patches,
    }
}

/// A tile's chunk as a square's paint, with `maps`, its cells' blend maps by their place in it.
pub fn square_of(
    chunk: &paint::Chunk,
    maps: impl Iterator<Item = (u8, [u8; SPOTS * SPOTS * 3])>,
) -> SquarePaint {
    let mut out = SquarePaint::none();
    for (l, &look) in chunk.looks.iter().enumerate() {
        out.paint.looks[l] = look;
    }
    out.paint.patches = chunk.patches;
    if let Some(w) = &chunk.weights {
        for layer in 0..chunk.looks.len().saturating_sub(1) {
            for point in 0..POINTS * POINTS {
                out.paint.weights[layer][point] = w[point * 3 + layer];
            }
        }
    }
    for (n, map) in maps {
        let blend = std::array::from_fn(|s| {
            u16::from(map[s * 3]) | u16::from(map[s * 3 + 1]) << 4 | u16::from(map[s * 3 + 2]) << 8
        });
        out.blends.insert(n, blend);
    }
    out
}

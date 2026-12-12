//! A Land's ground as the editor holds it, shared with whatever draws it: the app's view reads
//! it on its own thread while the editor changes it, and hears which tiles changed.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, RwLock};

use wanderdelve_ground::{CELL_CORNERS, CELL_FT, TILE_CELLS, face_height, face_slope, splits_down};
use wanderdelve_source::edit::Corner;
use wanderdelve_source::grid::{CELLS, CORNERS, SMALL};

/// The cells a 64 ft water chunk is a side.
const SMALL_CELLS: usize = CELLS / SMALL;
use wanderdelve_source::land::Ground;

/// A Land's ground, shared between the editor and drawing.
pub struct Terrain {
    ground: RwLock<Ground>,
    changed: Mutex<BTreeSet<(i64, i64)>>,
    /// How many times it's been changed.
    edits: AtomicU64,
}

/// A cell too steep to walk: its northwest corner, and its corners' heights in feet, northwest,
/// northeast, southwest and southeast.
pub type SteepCell = ((i64, i64), [f64; 4]);

impl Terrain {
    pub fn new(ground: Ground) -> Terrain {
        Terrain {
            ground: RwLock::new(ground),
            changed: Mutex::new(BTreeSet::new()),
            edits: AtomicU64::new(0),
        }
    }

    /// Changes the ground by `f`, which gives the corners it changed, so their tiles are drawn
    /// again.
    pub fn edit(&self, f: impl FnOnce(&mut Ground) -> Vec<Corner>) {
        let corners = f(&mut self.ground.write().expect("the editor's ground"));
        self.edits.fetch_add(1, Ordering::Relaxed);
        let mut changed = self.changed.lock().expect("the editor's changed tiles");
        let cells = TILE_CELLS as i64;
        changed.extend(
            corners
                .iter()
                .map(|&(gx, gz)| (gx.div_euclid(cells), gz.div_euclid(cells))),
        );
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
    pub(crate) fn with_ground<T>(&self, f: impl FnOnce(&mut Ground) -> T) -> T {
        f(&mut self.ground.write().expect("the editor's ground"))
    }

    /// The tiles changed since it was last asked, in order.
    pub fn take_changed(&self) -> Vec<(i64, i64)> {
        std::mem::take(&mut *self.changed.lock().expect("the editor's changed tiles"))
            .into_iter()
            .collect()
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

    /// Marks every tile changed, so all are drawn again, as when what the cells' terrains mean
    /// has changed.
    pub fn touch_all(&self) {
        let per = (CELLS / TILE_CELLS) as i64;
        let tiles: Vec<(i64, i64)> = self.read(|g| {
            g.chunks()
                .flat_map(|(cx, cz)| {
                    let (x0, z0) = (i64::from(cx) * per, i64::from(cz) * per);
                    (0..per).flat_map(move |j| (0..per).map(move |i| (x0 + i, z0 + j)))
                })
                .collect()
        });
        self.edits.fetch_add(1, Ordering::Relaxed);
        self.changed
            .lock()
            .expect("the editor's changed tiles")
            .extend(tiles);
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

    /// The water's level over (x, z) in feet, or None where it's dry or off the ground.
    pub fn water_at(&self, x: f64, z: f64) -> Option<f64> {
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
            (water.kind > 0 && water.wet >> bit & 1 == 1).then(|| f64::from(water.level) / 4.0)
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

    /// The ground's height at (x, z) in feet, on the face of its cell it's over, as the game has
    /// it, or None off the ground.
    pub fn height_at(&self, x: f64, z: f64) -> Option<f64> {
        let (gx, gz) = (x / CELL_FT, z / CELL_FT);
        let (i, j) = (gx.floor(), gz.floor());
        let (fu, fv) = (gx - i, gz - j);
        let (i, j) = (i as i64, j as i64);
        self.read(|g| {
            let [nw, ne, sw, se] = corners(g, i, j)?;
            Some(face_height(nw, ne, sw, se, fu, fv, splits_down(i, j)))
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

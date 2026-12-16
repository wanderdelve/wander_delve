//! Ground past what's read in full, as the old editor drew it (`create/ground.js`): each tile an
//! eighth as fine, 8 × 8 parts in the colours its ground and water show from afar, and further out
//! each 4096 ft plate the same, a part a tile. One thread works them all out, nearest first, and
//! again as they change. `passes/far_ground.rs` draws them.

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

use wanderdelve_ground::{CELL_CORNERS, DrawnTile, PLATE_TILES, TILE_CELLS, WATER_TYPES};

use crate::ground::colors::{self, linear, to_byte};
use crate::ground::features::{paint_of, with_features};
use crate::ground::loader::Shared;
use crate::ground::water::look_of;
use crate::ground::ways;

/// Parts a side, and corners.
pub const SIDE: usize = 8;
pub const CORNERS: usize = SIDE + 1;
/// Cells a tile's part is a side.
const STEP: usize = TILE_CELLS / SIDE;

/// The sea's colour from afar, sRGB: the open sea's (`passes/sea.wgsl`), so a Land's edge doesn't
/// show in it.
pub const SEA: [u8; 3] = [0x2e, 0x60, 0x8c];

/// A tile or plate from afar, as the shader reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Far {
    /// Its corners' heights, ft, row by row: the water's where it's over the ground.
    pub heights: [f32; CORNERS * CORNERS],
    /// Its parts' colours, sRGB, row by row; all 0 for one with no ground.
    pub colors: [[u8; 4]; SIDE * SIDE],
    /// Its lowest and highest corners, ft.
    pub low: f32,
    pub high: f32,
}

fn bounded(heights: [f32; CORNERS * CORNERS], colors: [[u8; 4]; SIDE * SIDE]) -> Far {
    Far {
        low: heights.iter().copied().fold(f32::MAX, f32::min),
        high: heights.iter().copied().fold(f32::MIN, f32::max),
        heights,
        colors,
    }
}

/// The mean of some sRGB colours, mixed as light is, or none of none.
fn mean(colors: impl Iterator<Item = [u8; 3]>) -> [u8; 4] {
    let (mut sum, mut n) = ([0f32; 3], 0);
    for c in colors {
        sum = std::array::from_fn(|k| sum[k] + linear(c[k]));
        n += 1;
    }
    if n == 0 {
        return [0; 4];
    }
    let [r, g, b] = sum.map(|v| to_byte(v / n as f32));
    [r, g, b, 255]
}

/// A tile from afar.
pub fn far_tile(tile: &DrawnTile) -> Far {
    let whole = |p: &&wanderdelve_ground::paint::Paint| p.chunks.iter().all(|c| !c.looks.is_empty());
    let mut cells = match tile.paint.as_ref().filter(whole) {
        Some(paint) => colors::painted(paint),
        None => {
            let features = paint_of(tile, |_, _| None);
            let own = tile.paint.as_ref();
            colors::painted(&own.map_or(features.clone(), |own| with_features(own, features)))
        }
    };
    if let Some(ways) = &tile.ways {
        ways::colour(ways, &mut cells);
    }
    let level = |k: usize| tile.level.as_ref().map(|l| l[k]).filter(|l| !l.is_nan());
    for (k, cell) in cells.iter_mut().enumerate() {
        if level(k).is_some() {
            let kind = tile.kind.get(k).copied().unwrap_or(0);
            if WATER_TYPES.get(usize::from(kind)) == Some(&"sea") {
                *cell = SEA;
                continue;
            }
            let look = look_of(kind, tile.terrain.get(k).copied().unwrap_or(0), &tile.biomes);
            *cell =
                std::array::from_fn(|c| (255.0 * (look.color[c] + look.emissive[c]).min(1.0)).round() as u8);
        }
    }
    let heights = std::array::from_fn(|n| {
        let (i, j) = (n % CORNERS * STEP, n / CORNERS * STEP);
        let ground = tile.heights[j * CELL_CORNERS + i];
        // The water's level in the cells round it.
        let wet = [(1, 1), (0, 1), (1, 0), (0, 0)].into_iter().filter_map(|(a, b)| {
            let (i, j) = (i.checked_sub(a)?, j.checked_sub(b)?);
            (i < TILE_CELLS && j < TILE_CELLS).then(|| level(j * TILE_CELLS + i))?
        });
        wet.fold(ground, f32::max)
    });
    let colors = std::array::from_fn(|n| {
        let (i, j) = (n % SIDE * STEP, n / SIDE * STEP);
        mean((0..STEP * STEP).map(|k| cells[(j + k / STEP) * TILE_CELLS + i + k % STEP]))
    });
    bounded(heights, colors)
}

/// A plate from afar, from its tiles, `tile(i, j)` the one i east and j south; None for none.
pub fn far_plate<'a>(tile: impl Fn(usize, usize) -> Option<&'a Far>) -> Option<Far> {
    let tiles: Vec<Option<&Far>> = (0..SIDE * SIDE).map(|k| tile(k % SIDE, k / SIDE)).collect();
    if tiles.iter().all(Option::is_none) {
        return None;
    }
    // A corner's height in any tile that has it; the sea's where none does.
    let heights = std::array::from_fn(|n| {
        let (i, j) = (n % CORNERS, n / CORNERS);
        [(0, 0), (1, 0), (0, 1), (1, 1)]
            .into_iter()
            .find_map(|(a, b)| {
                let (ti, tj) = (i.checked_sub(a)?, j.checked_sub(b)?);
                if ti >= SIDE || tj >= SIDE {
                    return None;
                }
                Some(tiles[tj * SIDE + ti]?.heights[b * SIDE * CORNERS + a * SIDE])
            })
            .unwrap_or(0.0)
    });
    let colors = std::array::from_fn(|k| {
        tiles[k].map_or([0; 4], |t| {
            mean(
                t.colors
                    .iter()
                    .filter(|c| c[3] > 0)
                    .map(|&[r, g, b, _]| [r, g, b]),
            )
        })
    });
    Some(bounded(heights, colors))
}

/// What's been worked out: a tile or plate by where it is, None where there's no ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    Tile(i64, i64),
    Plate(i64, i64),
}

/// The plate tile (tx, tz) is in.
pub fn plate_of((tx, tz): (i64, i64)) -> (i64, i64) {
    (tx.div_euclid(PLATE_TILES), tz.div_euclid(PLATE_TILES))
}

/// A plate, and some of its tiles.
type PlateTiles = ((i64, i64), Vec<(i64, i64)>);

#[derive(Default)]
struct Queue {
    /// The plates whose tiles are wanted, each with those tiles.
    plates: VecDeque<PlateTiles>,
    working: bool,
    stop: bool,
}

/// The thread working the far ground out, for one source.
pub struct FarWorker {
    source: Shared,
    queue: Arc<(Mutex<Queue>, Condvar)>,
    done: Receiver<(Place, Option<Box<Far>>)>,
    thread: Option<JoinHandle<()>>,
}

impl FarWorker {
    /// Works out `tiles` of `source`'s, those nearest tile `from` first.
    pub fn new(source: Shared, tiles: &[(i64, i64)], from: (i64, i64)) -> FarWorker {
        let queue = Arc::new((Mutex::new(Queue::default()), Condvar::new()));
        let (send, done) = channel();
        let thread = {
            let (source, queue) = (source.clone(), queue.clone());
            std::thread::Builder::new()
                .name("far ground".into())
                .spawn(move || {
                    let (lock, wake) = &*queue;
                    let mut made: HashMap<(i64, i64), Box<Far>> = HashMap::new();
                    loop {
                        let ((px, pz), tiles) = {
                            let mut queue = lock.lock().expect("the far ground's queue");
                            queue.working = false;
                            loop {
                                if queue.stop {
                                    return;
                                }
                                if let Some(next) = queue.plates.pop_front() {
                                    queue.working = true;
                                    break next;
                                }
                                queue = wake.wait(queue).expect("the far ground's queue");
                            }
                        };
                        let mut out = Vec::with_capacity(tiles.len() + 1);
                        for (tx, tz) in tiles {
                            let far = source.tile(tx, tz).map(|t| Box::new(far_tile(&t)));
                            match &far {
                                Some(far) => made.insert((tx, tz), far.clone()),
                                None => made.remove(&(tx, tz)),
                            };
                            out.push((Place::Tile(tx, tz), far));
                        }
                        let plate = far_plate(|i, j| {
                            let at = (px * PLATE_TILES + i as i64, pz * PLATE_TILES + j as i64);
                            made.get(&at).map(|far| &**far)
                        });
                        out.push((Place::Plate(px, pz), plate.map(Box::new)));
                        // Sent before it's no longer working, so one that's not busy has nothing to come.
                        for each in out {
                            if send.send(each).is_err() {
                                return;
                            }
                        }
                    }
                })
                .expect("the far ground's worker starts")
        };
        let worker = FarWorker {
            source,
            queue,
            done,
            thread: Some(thread),
        };
        worker.want(tiles, from);
        worker
    }

    /// Whether this reads from `source`.
    pub fn reads(&self, source: &Shared) -> bool {
        Arc::ptr_eq(&self.source, source)
    }

    /// Works these tiles out, again where they've been before, nearest tile `from` first.
    pub fn want(&self, tiles: &[(i64, i64)], from: (i64, i64)) {
        let mut plates: HashMap<(i64, i64), BTreeSet<(i64, i64)>> = HashMap::new();
        for &tile in tiles {
            plates.entry(plate_of(tile)).or_default().insert(tile);
        }
        let (lock, wake) = &*self.queue;
        let mut queue = lock.lock().expect("the far ground's queue");
        for (plate, tiles) in std::mem::take(&mut queue.plates) {
            plates.entry(plate).or_default().extend(tiles);
        }
        let (fx, fz) = plate_of(from);
        let mut plates: Vec<_> = plates
            .into_iter()
            .map(|(plate, tiles)| (plate, tiles.into_iter().collect()))
            .collect();
        plates.sort_by_key(|((x, z), _): &PlateTiles| ((x - fx).pow(2) + (z - fz).pow(2), *x, *z));
        queue.plates = plates.into();
        wake.notify_one();
    }

    /// What's been worked out since it was last asked.
    pub fn done(&self) -> impl Iterator<Item = (Place, Option<Box<Far>>)> + '_ {
        self.done.try_iter()
    }

    /// Whether any's still to work out.
    pub fn busy(&self) -> bool {
        let queue = self.queue.0.lock().expect("the far ground's queue");
        !queue.plates.is_empty() || queue.working
    }
}

impl Drop for FarWorker {
    fn drop(&mut self) {
        {
            let (lock, wake) = &*self.queue;
            lock.lock().expect("the far ground's queue").stop = true;
            wake.notify_all();
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

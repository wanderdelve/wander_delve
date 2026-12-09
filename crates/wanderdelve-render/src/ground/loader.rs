//! Reads tiles off the frame's thread: one worker takes the tiles wanted, nearest first, and makes
//! each ready for the GPU, its heights, cells' colours and bounds. What's wanted is replaced as the
//! camera moves, so tiles gone out of sight before their turn are never read.

use std::collections::{HashSet, VecDeque};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

use wanderdelve_ground::{CELL_CORNERS, DrawnTile, TILE_FT};

use crate::ground::TileSource;
use crate::ground::cdlod::Bounds;
use crate::ground::cliffs::{CliffFaces, cliff_faces, with_mouth};
use crate::ground::colors;
use crate::ground::paint_maps::{self, PaintMaps};
use crate::ground::water::{WaterVertex, water_surface};

/// A tile ready for the GPU.
pub struct Ready {
    /// Its corner heights with a border of its neighbours' a corner wide, `BORDERED` square, so
    /// slopes at its edges are worked out as they are inside it.
    pub heights: Vec<f32>,
    /// Its cells' colours, sRGB with alpha, in row order.
    pub rgba: Vec<u8>,
    pub bounds: Bounds,
    /// Its paint, to draw near.
    pub maps: PaintMaps,
    /// Its steep cells drawn broken, or None where it has none.
    pub cliffs: Option<CliffFaces>,
    /// Its water's surface, or None where it has none.
    pub water: Option<Vec<WaterVertex>>,
}

/// A tile's corners a side with their border.
pub const BORDERED: usize = CELL_CORNERS + 2;

/// How many tiles the worker keeps read: enough that a tile's neighbours, read with it, are mostly
/// still there when they're wanted themselves.
const CACHED: usize = 48;

/// A tile read, or None where there's none.
type Read = Option<Arc<DrawnTile>>;

/// The tiles the worker has read lately, newest last.
struct Cache<'a> {
    source: &'a dyn TileSource,
    tiles: VecDeque<((i64, i64), Read)>,
}

impl<'a> Cache<'a> {
    fn new(source: &'a dyn TileSource) -> Cache<'a> {
        Cache {
            source,
            tiles: VecDeque::new(),
        }
    }

    fn get(&mut self, tile: (i64, i64)) -> Option<Arc<DrawnTile>> {
        if let Some(at) = self.tiles.iter().position(|(t, _)| *t == tile) {
            let kept = self.tiles.remove(at).expect("just found");
            self.tiles.push_back(kept.clone());
            return kept.1;
        }
        let read = self.source.tile(tile.0, tile.1).map(Arc::new);
        self.tiles.push_back((tile, read.clone()));
        if self.tiles.len() > CACHED {
            self.tiles.pop_front();
        }
        read
    }
}

/// Tile `tile` made ready for the GPU, its neighbours' edges joined to it.
fn ready(cache: &mut Cache<'_>, tile: (i64, i64)) -> Option<Ready> {
    let drawn = cache.get(tile)?;
    let around: Vec<Option<Arc<DrawnTile>>> = (-1..=1)
        .flat_map(|dj| (-1..=1).map(move |di| (di, dj)))
        .map(|(di, dj)| {
            if di == 0 && dj == 0 {
                Some(drawn.clone())
            } else {
                cache.get((tile.0 + di, tile.1 + dj))
            }
        })
        .collect();
    let near = |di: i64, dj: i64| around[((dj + 1) * 3 + di + 1) as usize].as_deref();
    let (cells, maps) = match &drawn.paint {
        Some(paint) => (
            colors::painted(paint),
            paint_maps::painted(paint, |di, dj| near(di, dj).and_then(|t| t.paint.as_ref())),
        ),
        None => (colors::unpainted(&drawn.terrain), paint_maps::unpainted()),
    };
    let heights = bordered(&drawn.heights, |di, dj| {
        near(di, dj).map(|t| t.heights.as_slice())
    });
    let (x0, z0) = (tile.0 as f64 * TILE_FT, tile.1 as f64 * TILE_FT);
    let cliffs = with_mouth(cliff_faces(&heights, x0, z0), drawn.mouth.as_ref(), x0, z0);
    let water = water_surface(tile, near);
    Some(Ready {
        bounds: Bounds::of(&drawn.heights),
        rgba: cells.iter().flat_map(|&[r, g, b]| [r, g, b, 255]).collect(),
        heights,
        maps,
        cliffs,
        water,
    })
}

/// A tile's heights with a border a corner wide: its neighbours' corners next to its edges, which
/// share its edge corners, or where there's no neighbour, its own edge's.
pub fn bordered<'a>(heights: &[f32], around: impl Fn(i64, i64) -> Option<&'a [f32]>) -> Vec<f32> {
    let side = CELL_CORNERS as i64;
    let mut out = vec![0f32; BORDERED * BORDERED];
    for j in -1..=side {
        for i in -1..=side {
            // Which tile the corner's in, and where in it: a neighbour's corner 1 in from its
            // edge, its edge being this one's.
            let (di, dj) = (
                if i < 0 {
                    -1
                } else if i >= side {
                    1
                } else {
                    0
                },
                if j < 0 {
                    -1
                } else if j >= side {
                    1
                } else {
                    0
                },
            );
            let (u, v) = (i - di * (side - 1), j - dj * (side - 1));
            let h = match (di, dj) {
                (0, 0) => Some(heights[(j * side + i) as usize]),
                _ => around(di, dj).map(|other| other[(v * side + u) as usize]),
            }
            .unwrap_or_else(|| heights[(j.clamp(0, side - 1) * side + i.clamp(0, side - 1)) as usize]);
            out[((j + 1) * BORDERED as i64 + i + 1) as usize] = h;
        }
    }
    out
}

/// A tile read: ready, or None where there's no ground.
pub struct Loaded {
    pub tile: (i64, i64),
    pub ready: Option<Ready>,
}

/// Where a source and its tiles share their work.
pub type Shared = Arc<dyn TileSource + Send + Sync>;

#[derive(Default)]
struct Queue {
    wanted: VecDeque<(i64, i64)>,
    /// The tiles being read now.
    reading: HashSet<(i64, i64)>,
    /// How many tiles read haven't been taken yet.
    waiting: usize,
    stop: bool,
}

pub struct Loader {
    source: Shared,
    queue: Arc<(Mutex<Queue>, Condvar)>,
    done: Receiver<Loaded>,
    worker: Option<JoinHandle<()>>,
}

impl Loader {
    pub fn new(source: Shared) -> Loader {
        let queue = Arc::new((Mutex::new(Queue::default()), Condvar::new()));
        let (send, done) = channel();
        let worker = {
            let (source, queue) = (source.clone(), queue.clone());
            std::thread::Builder::new()
                .name("ground tiles".into())
                .spawn(move || work(&*source, &queue, &send))
                .expect("the ground's loader starts")
        };
        Loader {
            source,
            queue,
            done,
            worker: Some(worker),
        }
    }

    /// Whether this reads from `source`.
    pub fn reads(&self, source: &Shared) -> bool {
        Arc::ptr_eq(&self.source, source)
    }

    /// Wants these tiles read, in this order, instead of those wanted before. Those being read now
    /// are left to finish.
    pub fn want(&self, tiles: &[(i64, i64)]) {
        let (lock, wake) = &*self.queue;
        let mut queue = lock.lock().expect("the ground's queue");
        queue.wanted = tiles
            .iter()
            .filter(|tile| !queue.reading.contains(tile))
            .copied()
            .collect();
        wake.notify_one();
    }

    /// A tile read, if one's done.
    pub fn next(&self) -> Option<Loaded> {
        let loaded = self.done.try_recv().ok()?;
        self.queue.0.lock().expect("the ground's queue").waiting -= 1;
        Some(loaded)
    }

    /// Whether any tile wanted is still to read.
    pub fn busy(&self) -> bool {
        let queue = self.queue.0.lock().expect("the ground's queue");
        !queue.wanted.is_empty() || !queue.reading.is_empty() || queue.waiting > 0
    }
}

impl Drop for Loader {
    fn drop(&mut self) {
        {
            let (lock, wake) = &*self.queue;
            lock.lock().expect("the ground's queue").stop = true;
            wake.notify_all();
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn work(source: &dyn TileSource, queue: &(Mutex<Queue>, Condvar), done: &Sender<Loaded>) {
    let (lock, wake) = queue;
    let mut cache = Cache::new(source);
    loop {
        let tile = {
            let mut queue = lock.lock().expect("the ground's queue");
            loop {
                if queue.stop {
                    return;
                }
                if let Some(tile) = queue.wanted.pop_front() {
                    queue.reading.insert(tile);
                    break tile;
                }
                queue = wake.wait(queue).expect("the ground's queue");
            }
        };
        let ready = ready(&mut cache, tile);
        // Counted as waiting before it's sent, and sent before it's no longer reading, so a loader
        // that's not busy has nothing to come and nothing left untaken.
        lock.lock().expect("the ground's queue").waiting += 1;
        let sent = done.send(Loaded { tile, ready });
        lock.lock().expect("the ground's queue").reading.remove(&tile);
        if sent.is_err() {
            return;
        }
    }
}

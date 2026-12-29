//! Reads tiles off the frame's thread: one worker takes the tiles wanted, nearest first, and makes
//! each ready for the GPU, its heights, cells' colours and bounds. What's wanted is replaced as the
//! camera moves, so tiles gone out of sight before their turn are never read.

use std::collections::{HashSet, VecDeque};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

use wanderdelve_ground::{CELL_CORNERS, DrawnTile, TILE_FT};
use wgpu::util::DeviceExt;

use crate::ground::TileSource;
use crate::ground::cdlod::Bounds;
use crate::ground::cliffs::{CliffFaces, cliff_faces, with_mouth};
use crate::ground::colors;
use crate::ground::features::{paint_of, with_features};
use crate::ground::paint_maps::{self, PaintMaps};
use crate::ground::water::{WaterVertex, cave_falls, cave_water_surface, water_surface};
use crate::ground::ways::{self, Binned};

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
    /// Its roads and worn ground, to draw near, or None where it has none.
    pub ways: Option<Arc<Binned>>,
}

/// A tile's corners a side with their border.
pub const BORDERED: usize = CELL_CORNERS + 2;

/// How many tiles the worker keeps read: enough that a tile's neighbours, read with it, are mostly
/// still there when they're wanted themselves, and theirs, for the water near their cells.
const CACHED: usize = 64;

/// A tile read, or None where there's none.
type Read = Option<Arc<DrawnTile>>;

/// Tiles kept, newest last.
type Kept = VecDeque<((i64, i64), Read)>;

/// The tiles the worker has read lately, as read and painted: one no one has painted takes paint
/// from its features (`features.rs`).
struct Cache<'a> {
    source: &'a dyn TileSource,
    tiles: Kept,
    painted: Kept,
}

/// A tile kept, moved to the back as the newest, or None where it isn't kept.
fn kept(tiles: &mut Kept, tile: (i64, i64)) -> Option<Read> {
    let at = tiles.iter().position(|(t, _)| *t == tile)?;
    let kept = tiles.remove(at).expect("just found");
    tiles.push_back(kept.clone());
    Some(kept.1)
}

/// Keeps a tile as the newest, letting the oldest go past CACHED.
fn keep(tiles: &mut Kept, tile: (i64, i64), read: Read) {
    tiles.push_back((tile, read));
    if tiles.len() > CACHED {
        tiles.pop_front();
    }
}

impl<'a> Cache<'a> {
    fn new(source: &'a dyn TileSource) -> Cache<'a> {
        Cache {
            source,
            tiles: VecDeque::new(),
            painted: VecDeque::new(),
        }
    }

    /// Lets go of these tiles' reads.
    fn forget(&mut self, tiles: &HashSet<(i64, i64)>) {
        if tiles.is_empty() {
            return;
        }
        self.tiles.retain(|(t, _)| !tiles.contains(t));
        self.painted.retain(|(t, _)| !tiles.contains(t));
    }

    /// A tile as the source has it.
    fn read(&mut self, tile: (i64, i64)) -> Read {
        if let Some(read) = kept(&mut self.tiles, tile) {
            return read;
        }
        let read = self.source.tile(tile.0, tile.1).map(Arc::new);
        keep(&mut self.tiles, tile, read.clone());
        read
    }

    /// A tile with its paint, its features' where no one's painted it.
    fn get(&mut self, tile: (i64, i64)) -> Read {
        if let Some(read) = kept(&mut self.painted, tile) {
            return read;
        }
        let read = self.read(tile).map(|drawn| {
            let unpainted =
                |p: &wanderdelve_ground::paint::Paint| p.chunks.iter().any(|c| c.looks.is_empty());
            if drawn.paint.as_ref().is_some_and(|p| !unpainted(p)) {
                return drawn;
            }
            let around: Vec<Read> = (-1..=1)
                .flat_map(|dj| (-1..=1).map(move |di| (di, dj)))
                .map(|(di, dj)| self.read((tile.0 + di, tile.1 + dj)))
                .collect();
            let features = paint_of(&drawn, |di, dj| {
                around[((dj + 1) * 3 + di + 1) as usize].as_deref()
            });
            let paint = match &drawn.paint {
                Some(own) => with_features(own, features),
                None => features,
            };
            Arc::new(DrawnTile {
                paint: Some(paint),
                ..(*drawn).clone()
            })
        });
        keep(&mut self.painted, tile, read.clone());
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
    let paint = drawn.paint.as_ref().expect("the cache paints every tile");
    let mut cells = colors::painted(paint);
    let glows = cache
        .source
        .ground_textures()
        .map(|t| t.far_glows())
        .unwrap_or_default();
    let shine = colors::shining(paint, &glows, &mut cells);
    if let Some(ways) = &drawn.ways {
        ways::colour(ways, &mut cells);
    }
    let maps = paint_maps::painted(paint, |di, dj| near(di, dj).and_then(|t| t.paint.as_ref()));
    let heights = bordered(&drawn.heights, |di, dj| {
        near(di, dj).map(|t| t.heights.as_slice())
    });
    let (x0, z0) = (tile.0 as f64 * TILE_FT, tile.1 as f64 * TILE_FT);
    let mouth = drawn.mouth.as_ref();
    let mouths = mouth.map_or(&[][..], |m| &m.cells);
    let cliffs = with_mouth(cliff_faces(&heights, mouths, x0, z0), mouth, x0, z0);
    let mut water = water_surface(tile, near);
    let mut cave = cave_water_surface(&cache.source.cave_water(tile));
    cave.extend(cave_falls(&cache.source.cave_falls(tile)));
    if !cave.is_empty() {
        water.get_or_insert_with(Vec::new).extend(cave);
    }
    Some(Ready {
        bounds: Bounds::of(&drawn.heights),
        rgba: cells
            .iter()
            .zip(&shine)
            .flat_map(|(&[r, g, b], &a)| [r, g, b, a])
            .collect(),
        heights,
        maps,
        cliffs,
        water,
        ways: drawn.ways.as_ref().map(|w| Arc::new(ways::binned(w))),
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

/// Corners on the GPU, and how many.
pub type Corners = (wgpu::Buffer, u32);

/// `corners` on the GPU, as `label`, or None where there are none.
fn on_gpu<C: bytemuck::Pod>(
    device: Option<&wgpu::Device>,
    label: &str,
    corners: Option<&Vec<C>>,
) -> Option<Corners> {
    let (device, corners) = (device?, corners?);
    let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytemuck::cast_slice(corners),
        usage: wgpu::BufferUsages::VERTEX,
    });
    Some((buffer, corners.len() as u32))
}

/// A tile read: ready, or None where there's no ground.
pub struct Loaded {
    pub tile: (i64, i64),
    pub ready: Option<Ready>,
    /// Its cliffs' and water's corners on the GPU and how many, where the loader has one.
    pub cliffs: Option<Corners>,
    pub water: Option<Corners>,
    /// How many times tiles had been forgotten when it was read (`Loader::forget`).
    pub generation: u64,
}

/// Where a source and its tiles share their work.
pub type Shared = Arc<dyn TileSource + Send + Sync>;

#[derive(Default)]
struct Queue {
    wanted: VecDeque<(i64, i64)>,
    /// The tiles being read now.
    reading: HashSet<(i64, i64)>,
    /// The tiles read that haven't been taken yet.
    waiting: HashSet<(i64, i64)>,
    /// Tiles changed, whose reads the worker lets go of before it reads another.
    forgotten: HashSet<(i64, i64)>,
    /// How many times tiles have been forgotten.
    generation: u64,
    stop: bool,
}

pub struct Loader {
    source: Shared,
    queue: Arc<(Mutex<Queue>, Condvar)>,
    done: Receiver<Loaded>,
    worker: Option<JoinHandle<()>>,
}

impl Loader {
    /// Reads tiles from `source`, and with `device`, copies their cliffs and water to it on the
    /// same thread, as a phone takes long enough over them to hold a frame up.
    pub fn new(source: Shared, device: Option<wgpu::Device>) -> Loader {
        let queue = Arc::new((Mutex::new(Queue::default()), Condvar::new()));
        let (send, done) = channel();
        let worker = {
            let (source, queue) = (source.clone(), queue.clone());
            std::thread::Builder::new()
                .name("ground tiles".into())
                .spawn(move || work(&*source, device.as_ref(), &queue, &send))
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
    /// are left to finish, and those read and not taken are there to take.
    pub fn want(&self, tiles: &[(i64, i64)]) {
        let (lock, wake) = &*self.queue;
        let mut queue = lock.lock().expect("the ground's queue");
        queue.wanted = tiles
            .iter()
            .filter(|tile| !queue.reading.contains(tile) && !queue.waiting.contains(tile))
            .copied()
            .collect();
        wake.notify_one();
    }

    /// Forgets these tiles as read, since they've changed, so they're read afresh when next
    /// wanted, and their neighbours too, whose edges and paint are joined to them. Gives the
    /// generation from which a tile read is fresh: one read before it is out of date.
    pub fn forget(&self, tiles: &[(i64, i64)]) -> u64 {
        let mut queue = self.queue.0.lock().expect("the ground's queue");
        for &(tx, tz) in tiles {
            for dz in -1..=1 {
                for dx in -1..=1 {
                    queue.forgotten.insert((tx + dx, tz + dz));
                }
            }
        }
        queue.generation += 1;
        queue.generation
    }

    /// A tile read, if one's done.
    pub fn next(&self) -> Option<Loaded> {
        let loaded = self.done.try_recv().ok()?;
        let mut queue = self.queue.0.lock().expect("the ground's queue");
        queue.waiting.remove(&loaded.tile);
        drop(queue);
        Some(loaded)
    }

    /// Whether any tile wanted is still to read.
    pub fn busy(&self) -> bool {
        let queue = self.queue.0.lock().expect("the ground's queue");
        !queue.wanted.is_empty() || !queue.reading.is_empty() || !queue.waiting.is_empty()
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

fn work(
    source: &dyn TileSource,
    device: Option<&wgpu::Device>,
    queue: &(Mutex<Queue>, Condvar),
    done: &Sender<Loaded>,
) {
    let (lock, wake) = queue;
    let mut cache = Cache::new(source);
    loop {
        let (tile, generation) = {
            let mut queue = lock.lock().expect("the ground's queue");
            loop {
                if queue.stop {
                    return;
                }
                if let Some(tile) = queue.wanted.pop_front() {
                    queue.reading.insert(tile);
                    let forgotten = std::mem::take(&mut queue.forgotten);
                    cache.forget(&forgotten);
                    break (tile, queue.generation);
                }
                queue = wake.wait(queue).expect("the ground's queue");
            }
        };
        let ready = ready(&mut cache, tile);
        let cliffs = ready.as_ref().and_then(|r| r.cliffs.as_ref());
        let cliffs = on_gpu(device, "ground cliffs", cliffs.map(|faces| &faces.corners));
        let water = ready.as_ref().and_then(|r| r.water.as_ref());
        let water = on_gpu(device, "water", water);
        // Counted as waiting before it's sent, and sent before it's no longer reading, so a loader
        // that's not busy has nothing to come and nothing left untaken.
        lock.lock().expect("the ground's queue").waiting.insert(tile);
        let sent = done.send(Loaded {
            tile,
            ready,
            cliffs,
            water,
            generation,
        });
        lock.lock().expect("the ground's queue").reading.remove(&tile);
        if sent.is_err() {
            return;
        }
    }
}

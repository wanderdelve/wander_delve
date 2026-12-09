//! Reads tiles off the frame's thread: one worker takes the tiles wanted, nearest first, and makes
//! each ready for the GPU, its heights, cells' colours and bounds. What's wanted is replaced as the
//! camera moves, so tiles gone out of sight before their turn are never read.

use std::collections::{HashSet, VecDeque};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

use crate::ground::TileSource;
use crate::ground::cdlod::Bounds;
use crate::ground::colors;
use crate::ground::paint_maps::{self, PaintMaps};

/// A tile ready for the GPU.
pub struct Ready {
    pub heights: Vec<f32>,
    /// Its cells' colours, sRGB with alpha, in row order.
    pub rgba: Vec<u8>,
    pub bounds: Bounds,
    /// Its paint, to draw near.
    pub maps: PaintMaps,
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
        self.done.try_recv().ok()
    }

    /// Whether any tile wanted is still to read.
    pub fn busy(&self) -> bool {
        let queue = self.queue.0.lock().expect("the ground's queue");
        !queue.wanted.is_empty() || !queue.reading.is_empty()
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
        let ready = source.tile(tile.0, tile.1).map(|drawn| {
            let (cells, maps) = match &drawn.paint {
                Some(paint) => (colors::painted(paint), paint_maps::painted(paint)),
                None => (colors::unpainted(&drawn.terrain), paint_maps::unpainted()),
            };
            Ready {
                bounds: Bounds::of(&drawn.heights),
                rgba: cells.iter().flat_map(|&[r, g, b]| [r, g, b, 255]).collect(),
                heights: drawn.heights,
                maps,
            }
        });
        // Sent before it's no longer reading, so a loader that's not busy has nothing to come.
        let sent = done.send(Loaded { tile, ready });
        lock.lock().expect("the ground's queue").reading.remove(&tile);
        if sent.is_err() {
            return;
        }
    }
}

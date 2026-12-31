//! Building plates' meshes ahead of need, on a thread of its own, so a game asking whether a
//! plate's ground is ready to find paths on never waits while it's made. Making one plate's mesh
//! can take seconds.
//!
//! Until `start_warming`, there's no warmer, and every plate counts as ready: asking for its mesh
//! makes it there and then, as tests and tools want.

use std::collections::HashSet;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};

use crate::platemesh::mesh_plates_near;
use crate::{Ground, PLATE_FT};

/// The warmer's thread, and the plates it's been asked for.
#[derive(Default)]
pub(crate) struct Warmer {
    asks: OnceLock<Sender<(i64, i64)>>,
    /// Plates asked for and not made yet.
    pending: Mutex<HashSet<(i64, i64)>>,
    /// Plates whose making failed: they count as ready, so asking makes them, failing as it does.
    failed: Mutex<HashSet<(i64, i64)>>,
}

impl Ground {
    /// Makes every plate's mesh now, on as many threads as the machine has, telling `progress` how
    /// many of how many are made as each is, in order. With a derived-data cache (`keep_derived`), each is
    /// kept there, or read from it where it was made before. A package Land's plates are its ground
    /// chunks.
    pub fn make_every_mesh(&self, progress: &(dyn Fn(usize, usize) + Sync)) -> crate::Result<()> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let plates = self.package_chunks();
        let next = AtomicUsize::new(0);
        // Counted and told under one lock, so no report of fewer comes after one of more.
        let done = Mutex::new(0);
        let failed = Mutex::new(None);
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        std::thread::scope(|s| {
            for _ in 0..threads.min(plates.len().max(1)) {
                s.spawn(|| {
                    while let Some(&(px, pz)) = plates.get(next.fetch_add(1, Ordering::Relaxed)) {
                        if let Err(e) = self.plate_mesh(px, pz) {
                            failed.lock().expect("no one panics holding it").get_or_insert(e);
                        }
                        let mut done = done.lock().expect("no one panics holding it");
                        *done += 1;
                        progress(*done, plates.len());
                    }
                });
            }
        });
        match failed.into_inner().expect("no one panics holding it") {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    /// Starts a thread that makes plates' meshes as they're warmed or found not ready. It ends
    /// once the ground's gone.
    pub fn start_warming(self: &Arc<Self>) {
        let (tx, rx) = channel::<(i64, i64)>();
        if self.warmer.asks.set(tx).is_err() {
            return;
        }
        let ground = Arc::downgrade(self);
        let name = format!("ground-warmer-{}", self.continent);
        let spawned = std::thread::Builder::new().name(name).spawn(move || {
            for (px, pz) in rx {
                let Some(g) = ground.upgrade() else {
                    return;
                };
                if g.plate_mesh(px, pz).is_err() {
                    lock(&g.warmer.failed).insert((px, pz));
                }
                lock(&g.warmer.pending).remove(&(px, pz));
            }
        });
        if let Err(e) = spawned {
            tracing::warn!(error = %e, "can't start the ground warmer: plates will be made as they're asked for");
        }
    }

    /// Has the meshes of the plates near (x, z) made ahead of need.
    pub fn warm(&self, x: f64, z: f64, within: f64) {
        for [px, pz] in mesh_plates_near(x, z, within) {
            self.plate_ready(px, pz);
        }
    }

    /// Whether the meshes paths between a and b go over, and a little round, are made, so finding
    /// one won't wait on making them. Those that aren't are asked for.
    pub fn mesh_ready(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        let (mx, mz) = ((a[0] + b[0]) / 2.0, (a[2] + b[2]) / 2.0);
        let within = (a[0] - b[0]).abs().max((a[2] - b[2]).abs()) / 2.0 + READY_MARGIN_FT;
        let mut ready = true;
        for [px, pz] in mesh_plates_near(mx, mz, within) {
            ready &= self.plate_ready(px, pz);
        }
        ready
    }

    /// Whether plate (px, pz)'s mesh is made, asking the warmer for it if it isn't.
    fn plate_ready(&self, px: i64, pz: i64) -> bool {
        let Some(asks) = self.warmer.asks.get() else {
            return true;
        };
        if self.meshes.peek(&(px, pz)).is_some() || lock(&self.warmer.failed).contains(&(px, pz)) {
            return true;
        }
        if lock(&self.warmer.pending).insert((px, pz)) && asks.send((px, pz)).is_err() {
            return true; // the warmer's gone: it's made when it's asked for
        }
        false
    }
}

/// How far round the way between two places counts toward whether it's ready.
const READY_MARGIN_FT: f64 = PLATE_FT / 32.0;

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use crate::testworld::{fixture, ground_with};

    use super::*;

    #[test]
    fn without_a_warmer_every_plate_is_ready() {
        let (_dir, g) = ground_with(&mut fixture());
        assert!(g.mesh_ready([10.0, 0.0, 10.0], [500.0, 0.0, 500.0]));
        assert!(g.meshes.peek(&(0, 0)).is_none(), "asking doesn't make it");
    }

    #[test]
    fn the_warmer_makes_a_plate_asked_for_and_then_it_is_ready() {
        let (_dir, g) = ground_with(&mut fixture());
        let g = Arc::new(g);
        g.start_warming();
        assert!(!g.mesh_ready([10.0, 0.0, 10.0], [20.0, 0.0, 20.0]));
        let began = Instant::now();
        while !g.mesh_ready([10.0, 0.0, 10.0], [20.0, 0.0, 20.0]) {
            assert!(began.elapsed() < Duration::from_secs(30), "never made");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(g.meshes.peek(&(0, 0)).is_some());
    }
}

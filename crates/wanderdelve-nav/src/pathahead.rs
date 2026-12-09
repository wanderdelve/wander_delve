//! A thread builds the chunks (pathchunks.rs) round each player ahead of the searches that need
//! them, nearest first. Searches build none themselves, since they run in the tick: one that meets a
//! chunk not built yet goes by its own steps, as it did before there were chunks, so it's never
//! wrong, only slower to give up or to find a way round, until the builder gets there. A port of the
//! Go server's pathahead.go.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::ground::NavGround;
use crate::pathchunks::{PathChunkKey, build_chunk, chunk_at};
use crate::pathcoarse::{chunk_gap, chunks_of};
use crate::pathkept::PathChunks;

/// How far round each player the chunks are built ahead.
pub const PATH_AHEAD_FT: f64 = 400.0;
/// How often the game tells the builder where the players are.
pub const PATH_AHEAD_EVERY: Duration = Duration::from_secs(2);

/// A place to build the chunks round, on its continent's ground.
#[derive(Clone)]
pub struct PathAround {
    pub g: Arc<dyn NavGround>,
    pub at: [f64; 3],
}

/// Builds the chunks within `far` of the places it's told about.
pub struct PathAhead {
    state: Mutex<AheadState>,
    wake: Condvar,
    far: f64,
}

#[derive(Default)]
struct AheadState {
    around: Vec<PathAround>,
    /// It's been told of places since it last looked.
    woken: bool,
    stopped: bool,
}

/// A chunk to build, on its ground, and how far it is from the nearest place.
pub(crate) struct AheadChunk {
    chunks: Arc<PathChunks>,
    g: Arc<dyn NavGround>,
    pub(crate) key: PathChunkKey,
    pub(crate) gap: f64,
}

impl PathAhead {
    pub fn new(far: f64) -> PathAhead {
        PathAhead {
            state: Mutex::default(),
            wake: Condvar::new(),
            far,
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, AheadState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Has the builder build round these places from now on, rather than the ones before.
    pub fn want(&self, around: Vec<PathAround>) {
        let mut s = self.lock();
        s.around = around;
        s.woken = true;
        self.wake.notify_one();
    }

    /// Builds the chunks round the places it's told about until it's stopped, one at a time.
    pub fn run(&self) {
        loop {
            {
                let mut s = self.lock();
                while !s.woken && !s.stopped {
                    s = self.wake.wait(s).unwrap_or_else(|e| e.into_inner());
                }
                if s.stopped {
                    return;
                }
                s.woken = false;
            }
            self.build_missing(|| {
                let s = self.lock();
                s.stopped || s.woken
            });
        }
    }

    /// Stops run.
    pub fn stop(&self) {
        self.lock().stopped = true;
        self.wake.notify_all();
    }

    /// Builds the chunks round the places that aren't built yet, nearest first, until they're all
    /// built or stop says to.
    pub(crate) fn build_missing(&self, mut stop: impl FnMut() -> bool) {
        for c in self.missing() {
            if stop() {
                return;
            }
            if c.chunks.get(c.key).is_none() {
                c.chunks.put(Arc::new(build_chunk(&*c.g, c.key)));
            }
        }
    }

    /// The chunks round the places that aren't built, nearest first. Looking keeps the built ones
    /// lately used.
    pub(crate) fn missing(&self) -> Vec<AheadChunk> {
        let around = self.lock().around.clone();
        let mut nearest: HashMap<(usize, PathChunkKey), usize> = HashMap::new();
        let mut out: Vec<AheadChunk> = Vec::new();
        for p in &around {
            let (Some(chunks), _) = chunks_of(&*p.g) else {
                continue;
            };
            let (lo, hi) = (
                chunk_at(p.at[0] - self.far, p.at[2] - self.far),
                chunk_at(p.at[0] + self.far, p.at[2] + self.far),
            );
            for x in lo.x..=hi.x {
                for z in lo.z..=hi.z {
                    let k = PathChunkKey { x, z };
                    let gap = chunk_gap(k, p.at);
                    if gap > self.far || chunks.get(k).is_some() {
                        continue;
                    }
                    let seen = (Arc::as_ptr(&chunks) as usize, k);
                    if let Some(&i) = nearest.get(&seen) {
                        out[i].gap = out[i].gap.min(gap);
                        continue;
                    }
                    nearest.insert(seen, out.len());
                    out.push(AheadChunk {
                        chunks: chunks.clone(),
                        g: p.g.clone(),
                        key: k,
                        gap,
                    });
                }
            }
        }
        out.sort_by(|a, b| a.gap.total_cmp(&b.gap));
        out
    }
}

#[cfg(test)]
mod tests;

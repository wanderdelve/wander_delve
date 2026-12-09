//! The chunks built for path searches (pathchunks.rs) are kept for every world and continent the
//! server runs, up to one cap for them all, and the least lately used are forgotten over it, not the
//! furthest from anyone, so they aren't built again as players come and go. Where they are anyway,
//! because the cap is too small for the worlds being played, it logs an error saying so. A port of the
//! Go server's pathkept.go.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::pathchunks::{PathChunk, PathChunkKey};

/// How many chunks the server keeps, at 1-2 KB each.
const PATH_CHUNKS_MOST_KEPT: usize = 50_000;
/// How soon after a chunk's forgotten building it again is a rebuild.
pub(crate) const PATH_REBUILT_WITHIN: Duration = Duration::from_secs(10 * 60);
/// The share of a minute's builds that may be rebuilds before it logs an error.
const PATH_REBUILDS_MOST: f64 = 0.05;

/// The server's chunks, over every ground.
pub(crate) static KEPT_CHUNKS: LazyLock<Arc<ChunkLru>> =
    LazyLock::new(|| Arc::new(ChunkLru::new(PATH_CHUNKS_MOST_KEPT)));

/// Each ground's chunks' number, for an LRU to tell them apart.
static NEXT_CHUNKS: AtomicU64 = AtomicU64::new(1);

/// A chunk an LRU keeps, by its ground's chunks' number and its key.
type KeptKey = (u64, PathChunkKey);

/// Keeps chunks for many grounds, up to `most` of them, forgetting the least lately used.
pub(crate) struct ChunkLru {
    most: usize,
    inner: Mutex<LruInner>,
    /// The clock, as time since the epoch.
    pub(crate) now: Box<dyn Fn() -> Duration + Send + Sync>,
    pub(crate) alarm: Box<dyn Fn(&str) + Send + Sync>,
}

#[derive(Default)]
struct LruInner {
    /// The chunks kept, by when each was last used, the least lately first.
    order: BTreeMap<u64, KeptKey>,
    kept: HashMap<KeptKey, (u64, Arc<PathChunk>)>,
    used: u64,
    /// When each chunk was forgotten, for the last PATH_REBUILT_WITHIN.
    gone: HashMap<KeptKey, Duration>,
    /// When this minute's count began, and its builds and rebuilds of chunks.
    since: Option<Duration>,
    builds: usize,
    rebuilds: usize,
}

impl ChunkLru {
    pub(crate) fn new(most: usize) -> ChunkLru {
        ChunkLru {
            most,
            inner: Mutex::default(),
            now: Box::new(|| SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()),
            alarm: Box::new(|said| tracing::error!("{said}")),
        }
    }

    /// The chunks of a ground, kept by this LRU.
    pub(crate) fn chunks(self: &Arc<Self>) -> PathChunks {
        PathChunks {
            lru: self.clone(),
            id: NEXT_CHUNKS.fetch_add(1, Ordering::Relaxed),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, LruInner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// How many chunks it keeps.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.lock().order.len()
    }
}

/// The chunks kept for one continent's ground, by an LRU.
pub(crate) struct PathChunks {
    lru: Arc<ChunkLru>,
    id: u64,
}

impl PathChunks {
    /// The chunk, if it's kept, and now the most lately used.
    pub(crate) fn get(&self, k: PathChunkKey) -> Option<Arc<PathChunk>> {
        let mut l = self.lru.lock();
        let l = &mut *l;
        let (used, chunk) = l.kept.get_mut(&(self.id, k))?;
        l.order.remove(used);
        l.used += 1;
        *used = l.used;
        l.order.insert(l.used, (self.id, k));
        Some(chunk.clone())
    }

    /// Keeps the chunk, as the most lately used, forgetting the least over the LRU's cap.
    pub(crate) fn put(&self, c: Arc<PathChunk>) {
        let now = (self.lru.now)();
        let alarm;
        {
            let mut l = self.lru.lock();
            let l = &mut *l;
            let key = (self.id, c.key);
            l.used += 1;
            if let Some((used, kept)) = l.kept.get_mut(&key) {
                l.order.remove(used);
                (*used, *kept) = (l.used, c);
                l.order.insert(l.used, key);
                return;
            }
            alarm = l.count(key, now, self.lru.most);
            l.kept.insert(key, (l.used, c));
            l.order.insert(l.used, key);
            while l.order.len() > self.lru.most {
                let Some((_, old)) = l.order.pop_first() else {
                    break;
                };
                l.kept.remove(&old);
                l.gone.insert(old, now);
            }
        }
        if let Some(said) = alarm {
            (self.lru.alarm)(&said);
        }
    }

    /// How many of this ground's chunks are kept.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.lru.lock().kept.keys().filter(|k| k.0 == self.id).count()
    }
}

impl LruInner {
    /// Counts a build of a chunk, and a rebuild where it was forgotten lately; and at the end of each
    /// minute says what to log where too many of its builds were rebuilds, and forgets the chunks
    /// forgotten too long ago to count.
    fn count(&mut self, c: KeptKey, now: Duration, most: usize) -> Option<String> {
        let mut said = None;
        if self
            .since
            .is_none_or(|since| now.saturating_sub(since) >= Duration::from_secs(60))
        {
            if self.rebuilds > 0 && self.rebuilds as f64 > PATH_REBUILDS_MOST * self.builds as f64 {
                said = Some(format!(
                    "path chunks forgotten are built again soon after, so the cap is too small for the worlds being played: rebuilt {} built {} within {:?} cap {most}",
                    self.rebuilds, self.builds, PATH_REBUILT_WITHIN
                ));
            }
            self.gone
                .retain(|_, at| now.saturating_sub(*at) <= PATH_REBUILT_WITHIN);
            (self.since, self.builds, self.rebuilds) = (Some(now), 0, 0);
        }
        self.builds += 1;
        if let Some(at) = self.gone.remove(&c)
            && now.saturating_sub(at) <= PATH_REBUILT_WITHIN
        {
            self.rebuilds += 1;
        }
        said
    }
}

#[cfg(test)]
mod tests;

//! Ported from the Go server's pathkept_test.go.

use std::sync::Mutex;

use super::*;

fn chunk(x: i64) -> Arc<PathChunk> {
    Arc::new(PathChunk::empty(PathChunkKey { x, z: 0 }))
}

fn key(x: i64) -> PathChunkKey {
    PathChunkKey { x, z: 0 }
}

/// One LRU keeps the chunks of every ground up to its cap, forgetting the least lately used of any of
/// them, where getting a chunk is using it, and keeping one again isn't keeping another.
#[test]
fn chunks_are_kept_up_to_one_cap() {
    let lru = Arc::new(ChunkLru::new(3));
    let (a, b) = (lru.chunks(), lru.chunks());
    a.put(chunk(1));
    b.put(chunk(1));
    a.put(chunk(2));
    assert!(a.get(key(1)).is_some(), "a's first chunk wasn't kept");
    a.put(chunk(2));
    b.put(chunk(2)); // over the cap: b's first is the least lately used
    assert!(b.get(key(1)).is_none(), "b's first chunk is kept, over the cap");
    for (of, x) in [(&a, 1), (&a, 2), (&b, 2)] {
        assert!(of.get(key(x)).is_some(), "chunk {x} isn't kept");
    }
    assert!(
        lru.len() == 3 && a.len() + b.len() == 3,
        "{} kept, {} and {} by ground",
        lru.len(),
        a.len(),
        b.len()
    );
}

/// A walker going back and forth over more chunks than the cap has them built again and again, and
/// the LRU logs an error saying so once a minute; under a cap that holds them, it doesn't, and a chunk
/// built again long after it was forgotten isn't a rebuild.
#[test]
fn rebuilding_forgotten_chunks_is_an_error() {
    let walk = |most: usize, puts: i64, every: Duration| -> Vec<String> {
        let at = Arc::new(Mutex::new(Duration::ZERO));
        let said = Arc::new(Mutex::new(Vec::new()));
        let mut lru = ChunkLru::new(most);
        let clock = at.clone();
        lru.now = Box::new(move || *clock.lock().unwrap());
        let heard = said.clone();
        lru.alarm = Box::new(move |s| heard.lock().unwrap().push(s.to_string()));
        let s = Arc::new(lru).chunks();
        for i in 0..puts {
            s.put(chunk(i % 4));
            *at.lock().unwrap() += every;
        }
        said.lock().unwrap().clone()
    };
    let said = walk(3, 150, Duration::from_secs(1));
    assert!(
        said.len() == 2 && said[1].contains("rebuilt 60 built 60") && said[0].ends_with("cap 3"),
        "over a small cap: {said:?}"
    );
    let said = walk(4, 150, Duration::from_secs(1));
    assert!(said.is_empty(), "under a cap that holds them: {said:?}");
    let said = walk(3, 40, PATH_REBUILT_WITHIN + Duration::from_secs(60));
    assert!(said.is_empty(), "built again long after: {said:?}");
}

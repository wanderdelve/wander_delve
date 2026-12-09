use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use wanderdelve_ground::{CELL_CORNERS, DrawnTile, TILE_CELLS};

use crate::ground::TileSource;
use crate::ground::loader::{Loaded, Loader};

/// Flat ground east of x = 0, read slowly, noting each tile read.
struct East {
    read: Mutex<Vec<(i64, i64)>>,
}

impl TileSource for East {
    fn tile(&self, tx: i64, tz: i64) -> Option<DrawnTile> {
        std::thread::sleep(Duration::from_millis(5));
        self.read.lock().unwrap().push((tx, tz));
        (tx >= 0).then(|| DrawnTile {
            heights: vec![tx as f32; CELL_CORNERS * CELL_CORNERS],
            terrain: vec![0; TILE_CELLS * TILE_CELLS],
            level: None,
            paint: None,
        })
    }
}

fn drain(loader: &Loader) -> Vec<Loaded> {
    let began = Instant::now();
    let mut out = Vec::new();
    while loader.busy() || out.is_empty() {
        assert!(began.elapsed() < Duration::from_secs(5), "the loader finishes");
        while let Some(loaded) = loader.next() {
            out.push(loaded);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    while let Some(loaded) = loader.next() {
        out.push(loaded);
    }
    out
}

#[test]
fn tiles_are_read_in_the_order_wanted_and_missing_ones_say_so() {
    let source = Arc::new(East {
        read: Mutex::new(Vec::new()),
    });
    let loader = Loader::new(source.clone());
    loader.want(&[(2, 0), (-1, 0), (0, 0)]);
    let loaded = drain(&loader);
    let tiles: Vec<_> = loaded.iter().map(|l| l.tile).collect();
    assert_eq!(tiles, [(2, 0), (-1, 0), (0, 0)]);
    assert!(loaded[1].ready.is_none());
    let ready = loaded[0].ready.as_ref().unwrap();
    assert_eq!(ready.heights[0], 2.0);
    assert_eq!(ready.rgba.len(), TILE_CELLS * TILE_CELLS * 4);
    assert_eq!(ready.bounds.node(0, 0, 0), (2.0, 2.0));
}

#[test]
fn tiles_no_longer_wanted_before_their_turn_are_never_read() {
    let source = Arc::new(East {
        read: Mutex::new(Vec::new()),
    });
    let loader = Loader::new(source.clone());
    let many: Vec<_> = (0..40).map(|tx| (tx, 0)).collect();
    loader.want(&many);
    loader.want(&[(100, 0)]);
    drain(&loader);
    let read = source.read.lock().unwrap();
    assert!(read.len() < 5, "{read:?}");
    assert_eq!(read.last(), Some(&(100, 0)));
}

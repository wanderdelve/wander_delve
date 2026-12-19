use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use wanderdelve_ground::{CELL_CORNERS, DrawnTile, TILE_CELLS};

use crate::ground::TileSource;
use crate::ground::loader::{Loaded, Loader};

/// How long to wait for the loader, which only a hang takes, however busy the machine.
const WAIT: Duration = Duration::from_secs(60);

/// Flat ground east of x = 0, read slowly, noting each tile read.
struct East {
    read: Mutex<Vec<(i64, i64)>>,
}

impl TileSource for East {
    fn tile(&self, tx: i64, tz: i64) -> Option<DrawnTile> {
        std::thread::sleep(Duration::from_millis(5));
        self.read.lock().unwrap().push((tx, tz));
        (tx >= 0).then(|| DrawnTile {
            biomes: wanderdelve_ground::Biomes::stock(),
            heights: vec![tx as f32; CELL_CORNERS * CELL_CORNERS],
            terrain: vec![0; TILE_CELLS * TILE_CELLS],
            level: None,
            kind: Vec::new(),
            flow: None,
            paint: None,
            mouth: None,
            road: None,
            ways: None,
        })
    }
}

fn drain(loader: &Loader) -> Vec<Loaded> {
    let began = Instant::now();
    let mut out = Vec::new();
    while loader.busy() || out.is_empty() {
        assert!(began.elapsed() < WAIT, "the loader finishes");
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
    let loader = Loader::new(source.clone(), None);
    loader.want(&[(2, 0), (-1, 0), (0, 0)]);
    let loaded = drain(&loader);
    let tiles: Vec<_> = loaded.iter().map(|l| l.tile).collect();
    assert_eq!(tiles, [(2, 0), (-1, 0), (0, 0)]);
    assert!(loaded[1].ready.is_none());
    let ready = loaded[0].ready.as_ref().unwrap();
    // Corner (0, 0), inside its border.
    assert_eq!(ready.heights[crate::ground::loader::BORDERED + 1], 2.0);
    assert_eq!(ready.heights.len(), crate::ground::loader::BORDERED.pow(2));
    assert_eq!(ready.rgba.len(), TILE_CELLS * TILE_CELLS * 4);
    assert_eq!(ready.bounds.node(0, 0, 0), (2.0, 2.0));
}

#[test]
fn tiles_no_longer_wanted_before_their_turn_are_never_read() {
    let source = Arc::new(East {
        read: Mutex::new(Vec::new()),
    });
    let loader = Loader::new(source.clone(), None);
    let many: Vec<_> = (0..40).map(|tx| (tx, 0)).collect();
    loader.want(&many);
    loader.want(&[(100, 0)]);
    drain(&loader);
    let read = source.read.lock().unwrap();
    // Read with their neighbours: those wanted first, at most, and the last wanted.
    assert!(!read.iter().any(|t| (10..40).contains(&t.0)), "{read:?}");
    assert!(read.contains(&(100, 0)));
}

#[test]
fn heights_are_bordered_by_the_neighbours_corners_or_their_own_edges() {
    use crate::ground::loader::{BORDERED, bordered};
    let side = CELL_CORNERS;
    let mine: Vec<f32> = (0..side * side).map(|k| (k % side) as f32).collect();
    // East of it, a tile 100 ft higher, whose west edge is this one's east edge.
    let east: Vec<f32> = (0..side * side).map(|k| 100.0 + (k % side) as f32).collect();
    let out = bordered(&mine, |di, dj| (di, dj).eq(&(1, 0)).then_some(east.as_slice()));
    let at = |i: usize, j: usize| out[j * BORDERED + i];
    assert_eq!(at(1, 1), 0.0);
    assert_eq!(at(side, 5), 64.0);
    assert_eq!(at(side + 1, 5), 101.0, "the east tile's corner 1 in");
    assert_eq!(at(0, 5), 0.0, "no tile west: its own edge");
    assert_eq!(at(5, 0), 4.0, "no tile north: its own edge");
}

#[test]
fn unpainted_tiles_take_paint_from_their_features_the_sea_off_the_tiles_making_shore() {
    let source = Arc::new(East {
        read: Mutex::new(Vec::new()),
    });
    let loader = Loader::new(source.clone(), None);
    loader.want(&[(0, 0)]);
    let ready = drain(&loader).remove(0).ready.unwrap();
    assert_ne!(
        &ready.maps.chunks[..4],
        [crate::ground::paint_maps::NONE; 4],
        "the near ground has looks to draw"
    );
    let rgb = |i: usize, j: usize| ready.rgba[(j * TILE_CELLS + i) * 4..][..3].to_vec();
    // Low ground beside the sea to the west is shore; further in it's the biome's flat ground.
    assert_ne!(rgb(0, 30), rgb(30, 30));
    assert_eq!(rgb(30, 30), rgb(40, 50));
}

/// Flat ground whose heights can be changed, by tile.
#[derive(Default)]
struct Changing {
    heights: Mutex<std::collections::HashMap<(i64, i64), f32>>,
}

impl TileSource for Changing {
    fn tile(&self, tx: i64, tz: i64) -> Option<DrawnTile> {
        let h = *self.heights.lock().unwrap().get(&(tx, tz)).unwrap_or(&0.0);
        Some(DrawnTile {
            biomes: wanderdelve_ground::Biomes::stock(),
            heights: vec![h; CELL_CORNERS * CELL_CORNERS],
            terrain: vec![0; TILE_CELLS * TILE_CELLS],
            level: None,
            kind: Vec::new(),
            flow: None,
            paint: None,
            mouth: None,
            road: None,
            ways: None,
        })
    }
}

#[test]
fn a_tile_forgotten_is_read_afresh_and_its_neighbours_with_it() {
    let source = Arc::new(Changing::default());
    let loader = Loader::new(source.clone(), None);
    loader.want(&[(0, 0), (1, 0)]);
    let first = drain(&loader);
    assert!(first.iter().all(|l| l.generation == 0));

    source.heights.lock().unwrap().insert((0, 0), 5.0);
    let fresh = loader.forget(&[(0, 0)]);
    assert_eq!(fresh, 1);
    loader.want(&[(0, 0), (1, 0)]);
    let again = drain(&loader);
    assert!(again.iter().all(|l| l.generation >= fresh));
    let own = again
        .iter()
        .find(|l| l.tile == (0, 0))
        .unwrap()
        .ready
        .as_ref()
        .unwrap();
    assert_eq!(own.heights[crate::ground::loader::BORDERED + 1], 5.0);
    let east = again
        .iter()
        .find(|l| l.tile == (1, 0))
        .unwrap()
        .ready
        .as_ref()
        .unwrap();
    // Its border to the west is the changed tile's edge.
    assert_eq!(east.heights[crate::ground::loader::BORDERED], 5.0);
}

#[test]
fn a_tile_read_and_not_taken_yet_isnt_read_again() {
    let source = Arc::new(East {
        read: Mutex::new(Vec::new()),
    });
    let loader = Loader::new(source.clone(), None);
    let count = || {
        let read = source.read.lock().unwrap();
        read.iter().filter(|t| **t == (4, 0)).count()
    };
    loader.want(&[(4, 0)]);
    let began = Instant::now();
    while source.read.lock().unwrap().len() < 9 {
        assert!(began.elapsed() < WAIT);
        std::thread::sleep(Duration::from_millis(1));
    }
    std::thread::sleep(Duration::from_millis(30));
    let once = count();
    for _ in 0..5 {
        loader.want(&[(4, 0)]);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!((count(), drain(&loader).len()), (once, 1));
}

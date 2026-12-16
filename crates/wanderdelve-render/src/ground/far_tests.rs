use std::sync::{Arc, Mutex};

use wanderdelve_ground::paint::Paint;
use wanderdelve_ground::{Biomes, CELL_CORNERS, DrawnTile, TILE_CELLS};

use super::TileSource;
use super::far::{CORNERS, Far, FarWorker, Place, SEA, SIDE, far_plate, far_tile};
use crate::looks::LOOKS;

/// A tile rising a foot a cell east, painted grass.
fn tile() -> DrawnTile {
    DrawnTile {
        biomes: Biomes::stock(),
        heights: (0..CELL_CORNERS * CELL_CORNERS)
            .map(|k| (k % CELL_CORNERS) as f32)
            .collect(),
        terrain: vec![0; TILE_CELLS * TILE_CELLS],
        level: None,
        kind: Vec::new(),
        flow: None,
        paint: Some(Paint::plain(LOOKS.id("grass").unwrap())),
        mouth: None,
        road: None,
        ways: None,
    }
}

fn opaque([r, g, b]: [u8; 3]) -> [u8; 4] {
    [r, g, b, 255]
}

#[test]
fn a_tile_from_afar_keeps_every_eighth_corner_in_its_parts_colours() {
    let far = far_tile(&tile());
    assert_eq!(
        far.heights[..CORNERS],
        [0., 8., 16., 24., 32., 40., 48., 56., 64.]
    );
    assert_eq!((far.low, far.high), (0.0, 64.0));
    let grass = opaque(LOOKS.rgb(LOOKS.id("grass").unwrap()));
    assert_eq!(far.colors, [grass; SIDE * SIDE]);
}

#[test]
fn a_tile_no_one_painted_is_coloured_by_its_biome() {
    let mut bare = tile();
    bare.heights.fill(50.0);
    bare.paint = None;
    let far = far_tile(&bare);
    let [r, g, b, a] = far.colors[0];
    assert!(
        g > r && g > b && a == 255,
        "plains are green: {:?}",
        far.colors[0]
    );
}

#[test]
fn water_shows_over_the_ground_in_its_own_colour() {
    let mut wet = tile();
    // A lake 20 ft up over the western eighth, whose ground is lower.
    let mut level = vec![f32::NAN; TILE_CELLS * TILE_CELLS];
    for (k, l) in level.iter_mut().enumerate() {
        if k % TILE_CELLS < 8 {
            *l = 20.0;
        }
    }
    wet.level = Some(level);
    wet.kind = vec![1; TILE_CELLS * TILE_CELLS];
    let far = far_tile(&wet);
    assert_eq!(
        far.heights[..4],
        [20., 20., 16., 24.],
        "its shore too, then dry ground"
    );
    assert_eq!(far.colors[0], [0x3a, 0x78, 0xb8, 255]);
    assert_eq!(far.colors[1], far_tile(&tile()).colors[1]);
    // The sea's as the open sea's plane is.
    wet.kind.fill(0);
    let sea = far_tile(&wet).colors[0];
    assert_eq!(sea, opaque(SEA));
    let [r, g, b] = SEA.map(|v| f64::from(v) / 255.0);
    let plane = format!("COLOR = vec3<f32>({r:.4}, {g:.4}, {b:.4})");
    assert!(include_str!("../passes/sea.wgsl").contains(&plane), "{plane}");
}

#[test]
fn a_plate_from_afar_has_a_part_a_tile_and_none_where_theres_no_ground() {
    let far = far_tile(&tile());
    let plate = far_plate(|i, _| (i < 4).then_some(&far)).unwrap();
    assert_eq!(plate.colors[3], far.colors[0]);
    assert_eq!(plate.colors[4], [0; 4]);
    assert_eq!(plate.heights[0], 0.0);
    assert_eq!(
        plate.heights[4], 64.0,
        "the east edge of the last tile with ground"
    );
    assert_eq!(plate.heights[5], 0.0);
    assert!(far_plate(|_, _| None).is_none());
}

/// Tiles `tile` all over two plates, raised by what's held.
struct Rising(Mutex<f32>);

impl TileSource for Rising {
    fn tile(&self, tx: i64, _tz: i64) -> Option<DrawnTile> {
        let mut tile = tile();
        let by = *self.0.lock().unwrap();
        tile.heights.iter_mut().for_each(|h| *h += by);
        (tx < 16).then_some(tile)
    }
}

/// All a worker makes till it's done.
fn made(worker: &FarWorker) -> Vec<(Place, Option<Box<Far>>)> {
    while worker.busy() {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    worker.done().collect()
}

#[test]
fn its_made_nearest_first_and_again_as_it_changes() {
    let source = Arc::new(Rising(Mutex::new(0.0)));
    let tiles: Vec<_> = (0..8).flat_map(|z| (0..24).map(move |x| (x, z))).collect();
    let worker = FarWorker::new(source.clone(), &tiles, (12, 0));
    let first = made(&worker);
    assert_eq!(first.len(), 24 * 8 + 3);
    assert_eq!(
        super::far::plate_of(match first[0].0 {
            Place::Tile(x, z) | Place::Plate(x, z) => (x, z),
        }),
        (1, 0)
    );
    let none = |p: Place| first.iter().find(|(place, _)| *place == p).unwrap().1.is_none();
    assert!(none(Place::Tile(16, 0)) && none(Place::Plate(2, 0)));
    assert!(!none(Place::Tile(15, 0)) && !none(Place::Plate(0, 0)));

    *source.0.lock().unwrap() = 10.0;
    worker.want(&[(9, 0)], (12, 0));
    let again = made(&worker);
    let places: Vec<_> = again.iter().map(|(place, _)| *place).collect();
    assert_eq!(places, [Place::Tile(9, 0), Place::Plate(1, 0)]);
    let plate = again[1].1.as_ref().unwrap();
    assert_eq!(plate.heights[1], 10.0, "the plate's made again with it");
}

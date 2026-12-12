use std::sync::Arc;

use wanderdelve_edit::terrain::Terrain;
use wanderdelve_render::ground::TileSource;
use wanderdelve_source::land::{Chunk, Ground};

use super::tiles::Tiles;

fn tiles() -> (Arc<Terrain>, Tiles) {
    let mut ground = Ground::default();
    ground.insert(0, 0, Chunk::flat(40));
    let terrain = Arc::new(Terrain::new(ground));
    (terrain.clone(), Tiles::of(terrain))
}

#[test]
fn its_tiles_are_the_terrains_heights_alone_and_it_says_which_changed() {
    let (terrain, tiles) = tiles();
    terrain.edit(|g| {
        g.set_height(65, 1, 100);
        vec![(65, 1)]
    });
    let tile = tiles.tile(1, 0).unwrap();
    assert_eq!(tile.heights[66], 25.0);
    assert!(tile.paint.is_none() && tile.level.is_none() && tile.road.is_none());
    assert!(tiles.tile(8, 0).is_none());
    assert_eq!(tiles.changed(), [(1, 0)]);
    assert_eq!(tiles.ground_height(0.0, 0.0), Some(10.0));
}

#[test]
fn drawing_makes_its_tiles_ready() {
    let (_, tiles) = tiles();
    let loader = wanderdelve_render::ground::loader::Loader::new(Arc::new(tiles));
    loader.want(&[(0, 0), (9, 9)]);
    let began = std::time::Instant::now();
    let mut loaded = Vec::new();
    while loaded.len() < 2 {
        assert!(
            began.elapsed() < std::time::Duration::from_secs(5),
            "the tiles are read"
        );
        loaded.extend(std::iter::from_fn(|| loader.next()));
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(loaded[0].ready.is_some());
    assert!(loaded[1].ready.is_none());
}

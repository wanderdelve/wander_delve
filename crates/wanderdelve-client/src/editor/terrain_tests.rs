use wanderdelve_render::ground::TileSource;
use wanderdelve_source::land::{Chunk, Ground};

use super::terrain::Terrain;

fn terrain() -> Terrain {
    let mut ground = Ground::default();
    ground.insert(0, 0, Chunk::flat(40));
    Terrain::new(ground)
}

#[test]
fn its_tiles_are_the_grounds_heights_alone_and_none_off_it() {
    let t = terrain();
    t.edit(|g| {
        g.set_height(65, 1, 100);
        vec![(65, 1)]
    });
    let tile = t.tile(1, 0).unwrap();
    assert_eq!(tile.heights[66], 25.0, "corner (1, 1) of tile (1, 0)");
    assert_eq!(tile.heights[0], 10.0);
    assert!(tile.paint.is_none() && tile.level.is_none() && tile.road.is_none());
    assert!(t.tile(8, 0).is_none(), "past the chunk");
    assert!(t.tile(-1, 0).is_none());
}

#[test]
fn it_says_once_which_tiles_changed() {
    let t = terrain();
    assert!(t.changed().is_empty());
    t.edit(|g| {
        g.set_height(64, 3, 100);
        g.set_height(130, 200, 100);
        vec![(64, 3), (130, 200)]
    });
    assert_eq!(t.changed(), [(1, 0), (2, 3)]);
    assert!(t.changed().is_empty());
}

#[test]
fn its_height_between_corners_is_their_blend() {
    let t = terrain();
    t.edit(|g| {
        g.set_height(1, 0, 80);
        vec![(1, 0)]
    });
    assert_eq!(t.ground_height(4.0, 0.0), Some(15.0));
    assert_eq!(t.ground_height(0.0, 0.0), Some(10.0));
    assert_eq!(t.ground_height(-4.0, 0.0), None);
}

#[test]
fn drawing_makes_its_tiles_ready() {
    let loader = wanderdelve_render::ground::loader::Loader::new(std::sync::Arc::new(terrain()));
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

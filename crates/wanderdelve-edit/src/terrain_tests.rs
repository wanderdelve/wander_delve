use wanderdelve_source::land::{Chunk, Ground};

use super::terrain::Terrain;

fn terrain() -> Terrain {
    let mut ground = Ground::default();
    ground.insert(0, 0, Chunk::flat(40));
    Terrain::new(ground)
}

#[test]
fn its_tiles_heights_are_the_grounds_in_feet_and_none_off_it() {
    let t = terrain();
    t.edit(|g| {
        g.set_height(65, 1, 100);
        vec![(65, 1)]
    });
    let heights = t.tile_heights(1, 0).unwrap();
    assert_eq!(heights[66], 25.0, "corner (1, 1) of tile (1, 0)");
    assert_eq!(heights[0], 10.0);
    assert!(t.tile_heights(8, 0).is_none(), "past the chunk");
    assert!(t.tile_heights(-1, 0).is_none());
}

#[test]
fn it_says_once_which_tiles_changed() {
    let t = terrain();
    assert!(t.take_changed().is_empty());
    t.edit(|g| {
        g.set_height(64, 3, 100);
        g.set_height(130, 200, 100);
        vec![(64, 3), (130, 200)]
    });
    assert_eq!(t.take_changed(), [(1, 0), (2, 3)]);
    assert!(t.take_changed().is_empty());
}

#[test]
fn its_height_between_corners_is_their_blend() {
    let t = terrain();
    t.edit(|g| {
        g.set_height(1, 0, 80);
        vec![(1, 0)]
    });
    assert_eq!(t.height_at(4.0, 0.0), Some(15.0));
    assert_eq!(t.height_at(0.0, 0.0), Some(10.0));
    assert_eq!(t.height_at(-4.0, 0.0), None);
    assert_eq!(t.bounds(), Some([0.0, 0.0, 4096.0, 4096.0]));
}

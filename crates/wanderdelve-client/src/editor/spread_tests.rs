use wanderdelve_edit::terrain::Terrain;
use wanderdelve_edit::walking::{Reached, Search, WalkSearch};
use wanderdelve_source::land::{Chunk, Ground};

use super::spread::Spread;

fn flat() -> Terrain {
    let mut ground = Ground::default();
    ground.insert(0, 0, Chunk::flat(40));
    Terrain::new(ground)
}

#[test]
fn it_colours_what_a_search_reaches_by_how_far_it_is() {
    let terrain = flat();
    let mut spread = Spread::new(1000.0);
    assert!(spread.is_empty() && spread.shapes().is_empty());
    let mut search = WalkSearch::new([400.0, 400.0], [1200.0, 400.0], 1000.0);
    while search.step(&terrain, 500, |r| spread.reach(&terrain, r)) == Search::Searching {}
    assert_eq!(search.state, Search::Found);
    // A short way's drawn a cell at a time.
    assert_eq!(spread.len(), search.reached);
    let shapes = spread.shapes();
    assert!(shapes.len() > 5, "{} colours", shapes.len());
}

#[test]
fn a_long_ways_drawn_in_bigger_blocks_and_swum_ground_has_its_own_colour() {
    let terrain = flat();
    let mut spread = Spread::new(5.0 * 5280.0);
    let at = |i, swum| Reached {
        cell: [i, 100],
        ft: 0.0,
        swum,
    };
    for i in 0..14 {
        spread.reach(&terrain, at(i, false));
    }
    assert_eq!(spread.len(), 1, "14 cells a block");
    spread.reach(&terrain, at(14, true));
    assert_eq!((spread.len(), spread.shapes().len()), (2, 2));
}

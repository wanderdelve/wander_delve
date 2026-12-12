//! A stock bridge, placed on the plate world's ground as /create places a template
//! (placedTemplate), turned, and walked: a search finds a way onto its floor that a fine flood fill
//! of steps a walker takes gets to, with room there for its body. Ported from the Go server's
//! pathtemplates_test.go; every stock bridge, both ways turned, is the integration test's.

use crate::moves::horizontal;
use crate::pathing::{PATH_FAR_FT, find_path};
use crate::testing::*;

#[test]
fn paths_onto_a_stock_bridge_turned() {
    let (g, anchor) = template_world("bstru018", 37.0);
    let from = ground_at(&g, anchor[0] - 45.0, anchor[2]);
    let mut decks: Vec<[f64; 3]> = flood(&g, from, anchor, 50.0)
        .into_iter()
        .filter(|&p| room_on(&g, p, 1.5))
        .collect();
    assert!(!decks.is_empty(), "the flood fill gets onto none of its floors");
    decks.sort_by(|a, b| horizontal(*a, from).total_cmp(&horizontal(*b, from)));
    // The nearest, the middle and the farthest of its floor.
    for to in [decks[0], decks[decks.len() / 2], decks[decks.len() - 1]] {
        let path = find_path(&g, from, to, 0.0, PATH_FAR_FT).unwrap_or_default();
        assert_eq!(
            path.last(),
            Some(&to),
            "no way to {to:?}, which the flood fill gets to"
        );
        walkable(&g, from, &path);
    }
}

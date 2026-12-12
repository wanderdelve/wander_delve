//! The stock bridges, placed on the plate world's ground as /create places a template
//! (placedTemplate), turned, and walked: a search finds a way onto each of their floors that a fine
//! flood fill of steps a walker takes gets to, with room there for its body. Ported from the Go
//! server's pathtemplates_test.go.

use wanderdelve_nav::testing::*;
use wanderdelve_nav::{PATH_FAR_FT, find_path, horizontal};

#[test]
fn paths_onto_every_stock_bridge() {
    for id in ["bstru018", "bstru095", "bstru096", "bstru097"] {
        for turn in [0.0, 37.0] {
            let (g, anchor) = template_world(id, turn);
            let from = ground_at(&g, anchor[0] - 45.0, anchor[2]);
            let mut decks: Vec<[f64; 3]> = flood(&g, from, anchor, 50.0)
                .into_iter()
                .filter(|&p| room_on(&g, p, 1.5))
                .collect();
            assert!(
                !decks.is_empty(),
                "{id} turned {turn}: the flood fill gets onto none of its floors"
            );
            decks.sort_by(|a, b| horizontal(*a, from).total_cmp(&horizontal(*b, from)));
            for k in 0..8 {
                let to = decks[k * (decks.len() - 1) / 7];
                let path = find_path(&g, from, to, 0.0, PATH_FAR_FT).unwrap_or_default();
                assert_eq!(
                    path.last(),
                    Some(&to),
                    "{id} turned {turn}: no way to {to:?}, which the flood fill gets to"
                );
                walkable(&g, from, &path);
            }
        }
    }
}

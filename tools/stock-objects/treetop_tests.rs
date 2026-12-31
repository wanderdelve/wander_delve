use super::treetop::build;
use crate::kit::{MOST_PIECES, Made};
use serde_json::{Map, Value};

fn find(name: &str) -> Made {
    build()
        .into_iter()
        .find(|m| m.name == name)
        .unwrap_or_else(|| panic!("no {name}"))
}

fn prepared(name: &str) -> Map<String, Value> {
    let mut d = find(name).definition().unwrap();
    wanderdelve_edit::catalog_objects::prepare_object(&mut d, None).unwrap();
    d
}

/// The highest any piece reaches.
fn top(name: &str) -> f64 {
    find(name)
        .pieces
        .iter()
        .map(|p| p.at[1] + p.size[1] / 2.)
        .fold(f64::MIN, f64::max)
}

#[test]
fn every_treetop_object_builds_tagged_elven_in_its_piece_limit() {
    let all = build();
    assert_eq!(all.len(), 29);
    for m in &all {
        let mut d = m.definition().unwrap_or_else(|e| panic!("{e}"));
        wanderdelve_edit::catalog_objects::prepare_object(&mut d, None)
            .unwrap_or_else(|e| panic!("{}: {e}", m.name));
        assert!(
            m.tags.contains(&"elven") && m.tags.contains(&"treehouse"),
            "{}",
            m.name
        );
        assert!(
            m.pieces.len() <= MOST_PIECES,
            "{} has {} pieces",
            m.name,
            m.pieces.len()
        );
    }
}

#[test]
fn decks_stand_on_their_tops_at_their_origin_and_reach_down_from_it() {
    for name in [
        "ring deck 1",
        "ring deck 2",
        "ring deck 3",
        "half deck 1",
        "half deck 2",
    ] {
        let m = find(name);
        // The boards are its first three pieces, flat round their middle, 0.45 ft thick.
        for board in &m.pieces[..3] {
            assert!(
                (board.at[1] + 0.225).abs() < 0.05,
                "{name}'s boards lie at {}",
                board.at[1]
            );
        }
        let rails = m.pieces[3..]
            .iter()
            .map(|p| p.at[1] + p.size[1] / 2.)
            .fold(f64::MIN, f64::max);
        assert!(rails < 5., "{name}'s rail tops at {rails}");
    }
    // Each ring deck is wider than the last, round a wider trunk.
    let wide = |name: &str| prepared(name)["footprint"].to_string();
    assert_ne!(wide("ring deck 1"), wide("ring deck 3"));
}

#[test]
fn a_tree_hut_stands_its_walls_and_roof_on_its_deck() {
    for (name, least) in [("tree hut 1", 16.), ("tree hut 2", 18.)] {
        let high = top(name);
        assert!(high > least && high < least + 10., "{name} tops at {high}");
    }
}

#[test]
fn the_lantern_hangs_below_its_origin_and_lights_and_the_ladder_repeats() {
    let lantern = find("bough lantern");
    assert!(lantern.pieces.iter().all(|p| p.at[1] + p.size[1] / 2. <= 0.01));
    assert!(lantern.fields.contains_key("light"));
    let ladder = prepared("elven rope ladder");
    assert!(ladder.contains_key("step") && ladder.contains_key("ladder"));
    assert!(prepared("canopy walk").contains_key("step"));
}

#[test]
fn a_deck_collar_hangs_its_ropes_straight_down_to_the_rim_under_a_roof() {
    for name in ["deck collar 1", "deck collar 4"] {
        let m = find(name);
        let low = m
            .pieces
            .iter()
            .map(|p| p.at[1] - p.size[1] / 2.)
            .fold(f64::MAX, f64::min);
        assert!(low > -0.3, "{name} reaches down to {low}");
        // The hangers, sixth, stand straight from the deck to the eave.
        let hangers = &m.pieces[5];
        assert!(
            hangers.size[1] > 10. && hangers.size[1] < 11.5,
            "{name}'s hangers are {} tall",
            hangers.size[1]
        );
        assert!(top(name) > 14., "{name}'s roof tops at {}", top(name));
    }
}

#[test]
fn elven_furniture_stands_as_high_as_stock_furniture() {
    for (name, high) in [("elven round table 1", 2.85), ("elven low table", 1.3)] {
        let top = find(name).pieces[0].at[1] + find(name).pieces[0].size[1] / 2.;
        assert!((top - high).abs() < 0.05, "{name}'s top is at {top}");
    }
    for name in ["elven chair", "elven bench"] {
        let seat = &find(name).pieces[0];
        assert!(
            (seat.at[1] - 1.5).abs() < 0.1,
            "{name}'s seat is at {}",
            seat.at[1]
        );
    }
    assert!(find("lantern post").fields.contains_key("light"));
}

#[test]
fn an_elven_jetty_repeats_a_section_at_a_time_its_deck_at_its_origin() {
    let d = prepared("elven jetty");
    assert_eq!(
        d["step"],
        serde_json::json!([super::treetop::JETTY_FT[0], 0.0, 0.0])
    );
    let pieces = d["pieces"].as_array().unwrap();
    assert!(
        pieces.iter().all(|p| p["repeat"] == "each"),
        "a piece doesn't repeat"
    );
    for name in ["elven jetty", "elven jetty head"] {
        let deck = &find(name).pieces[0];
        assert!(
            (deck.at[1] + deck.size[1] / 2.).abs() < 1e-9,
            "{name}'s deck isn't at its origin"
        );
        assert!(top(name) > 9.0, "{name}'s poles are short");
        assert!(prepared(name).contains_key("light"), "{name} gives no light");
    }
}

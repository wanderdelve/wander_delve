use super::sails::build;
use crate::kit::{MOST_PIECES, Made};

fn find(name: &str) -> Made {
    build()
        .into_iter()
        .find(|m| m.name == name)
        .unwrap_or_else(|| panic!("no {name}"))
}

/// The lowest and highest its cloth and rigging reach: its tube sets, whose boxes are their own.
fn reach(name: &str) -> [f64; 2] {
    let mut m = find(name);
    m.pieces.retain(|p| p.kind == "tubes");
    let low = m
        .pieces
        .iter()
        .map(|p| p.at[1] - p.size[1] / 2.)
        .fold(f64::MAX, f64::min);
    let high = m
        .pieces
        .iter()
        .map(|p| p.at[1] + p.size[1] / 2.)
        .fold(f64::MIN, f64::max);
    [low, high]
}

#[test]
fn every_sail_builds_in_its_piece_limit_its_cloth_band_and_spars_the_placements_to_colour() {
    let all = build();
    assert_eq!(all.len(), 13);
    for m in &all {
        let mut d = m.definition().unwrap_or_else(|e| panic!("{e}"));
        wanderdelve_edit::catalog_objects::prepare_object(&mut d, None)
            .unwrap_or_else(|e| panic!("{}: {e}", m.name));
        assert!(
            m.pieces.len() <= MOST_PIECES,
            "{} has {} pieces",
            m.name,
            m.pieces.len()
        );
        assert!(m.tags.contains(&"sail"), "{}", m.name);
        let palette = d["palette"].as_array().unwrap();
        assert!(palette[..3].iter().all(|p| p["param"] == true), "{}", m.name);
    }
}

#[test]
fn square_sails_hang_their_depth_below_their_yard_at_the_origin() {
    for (name, deep) in [
        ("square course 1", 14.),
        ("square course 3", 22.),
        ("square topsail 2", 18.),
    ] {
        let [low, high] = reach(name);
        // Only the lifts climb over the yard, halfway up toward the masthead.
        assert!(high < deep * 0.5 + 1., "{name} reaches {high} over its yard");
        // The sheets run on down from its clews.
        assert!(low < -deep + 1. && low > -deep - 5., "{name} hangs to {low}");
    }
    assert!(reach("square course 3")[0] < reach("square course 1")[0]);
}

#[test]
fn a_lateen_rises_aft_of_its_mast_and_a_jib_climbs_from_its_tack() {
    let [low, high] = reach("lateen sail 2");
    assert!(high > 10. && low < -10., "lateen reaches {low} to {high}");
    let [low, high] = reach("jib 2");
    assert!(low > -1. && high > 26., "jib reaches {low} to {high}");
    let [low, high] = reach("furled yard 1");
    assert!(low > -1. && high < 3., "furled yard reaches {low} to {high}");
}

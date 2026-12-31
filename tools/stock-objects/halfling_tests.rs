use super::halfling::build;
use crate::kit::MOST_PIECES;

#[test]
fn every_halfling_object_builds_in_its_piece_limit_its_first_paints_the_placements_to_colour() {
    let all = build();
    assert_eq!(all.len(), 4);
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
        assert!(m.tags.contains(&"halfling"), "{}", m.name);
        let palette = d["palette"].as_array().unwrap();
        assert!(palette[..2].iter().all(|p| p["param"] == true), "{}", m.name);
    }
}

#[test]
fn a_hill_doors_door_stands_on_its_origin_facing_out_and_its_bank_reaches_back() {
    for m in build().into_iter().filter(|m| m.name.starts_with("hill door")) {
        // The door is its sixth piece: a disc whose foot is at the ground, its face to +z.
        let door = &m.pieces[5];
        assert!(
            (door.at[1] - door.size[0] / 2.).abs() < 0.5,
            "{}'s door floats",
            m.name
        );
        assert!(door.at[2] > 0.0, "{}'s door is sunk in its bank", m.name);
        let back = m
            .pieces
            .iter()
            .map(|p| p.at[2] - p.size[2] / 2.)
            .fold(f64::MAX, f64::min);
        assert!(back < -10.0, "{}'s bank reaches back to {back}", m.name);
    }
}

#[test]
fn a_halfling_chimney_stands_squat_on_its_foot() {
    let m = build()
        .into_iter()
        .find(|m| m.name == "halfling chimney")
        .unwrap();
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
    assert!(low.abs() < 1e-9 && high < 5.5, "it runs {low} to {high}");
}

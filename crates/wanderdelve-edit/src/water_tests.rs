use wanderdelve_source::grid::Water;
use wanderdelve_source::land::{Chunk, Ground};

use crate::water::{Kind, drain, fill};

/// A chunk of ground flat at 10 ft with a basin dug 20 ft deep from cell (10, 10) to (13, 11),
/// its corners lowered so those cells' lowest corners are at -10 ft.
fn basin() -> Ground {
    let mut ground = Ground::default();
    ground.insert(0, 0, Chunk::flat(40));
    for gx in 11..=13 {
        for gz in 11..=11 {
            ground.set_height(gx, gz, -40);
        }
    }
    ground
}

/// The cells the changes leave wet, as (gx, gz).
fn wet(changes: &[((i64, i64), Water)]) -> Vec<(i64, i64)> {
    let mut cells = Vec::new();
    for &((sx, sz), w) in changes {
        for bit in 0..64 {
            if w.wet >> bit & 1 == 1 {
                cells.push((sx * 8 + bit % 8, sz * 8 + bit / 8));
            }
        }
    }
    cells.sort();
    cells
}

#[test]
fn a_fill_floods_the_basin_it_starts_in_and_stops_where_the_ground_rises() {
    let g = basin();
    let lake = fill(&g, [100.0, 90.0], 0.0, Kind::Lake).unwrap();
    // The cells touching the lowered corners (11..=13, 11) dip under 0 ft.
    let cells = wet(&lake);
    assert_eq!(cells.len(), 8, "{cells:?}");
    assert!(
        cells
            .iter()
            .all(|&(gx, gz)| (10..=13).contains(&gx) && (10..=11).contains(&gz))
    );
    assert!(lake.iter().all(|(_, w)| w.kind == 2 && w.level == 0));
    assert_eq!(fill(&g, [100.0, 90.0], 0.0, Kind::Pond).unwrap()[0].1.kind, 3);
}

#[test]
fn a_fill_is_refused_on_high_ground_off_the_ground_and_where_it_would_spill() {
    let g = basin();
    assert!(
        fill(&g, [400.0, 400.0], 0.0, Kind::Lake)
            .unwrap_err()
            .contains("above that level")
    );
    assert!(
        fill(&g, [-10.0, 0.0], 0.0, Kind::Lake)
            .unwrap_err()
            .contains("no ground")
    );
    assert!(
        fill(&g, [400.0, 400.0], 20.0, Kind::Lake)
            .unwrap_err()
            .contains("spill")
    );
    assert!(fill(&g, [100.0, 90.0], f64::NAN, Kind::Lake).is_err());
}

#[test]
fn water_at_another_level_in_the_same_square_is_refused_and_at_the_same_level_joins() {
    let mut g = basin();
    for (square, w) in fill(&g, [100.0, 90.0], 0.0, Kind::Lake).unwrap() {
        g.set_water(square.0, square.1, w);
    }
    let refused = fill(&g, [100.0, 90.0], -5.0, Kind::Lake).unwrap_err();
    assert!(refused.contains("already holds water at 0 ft"), "{refused}");
    assert!(
        fill(&g, [100.0, 90.0], 0.0, Kind::Lake).unwrap().is_empty(),
        "already filled"
    );
}

#[test]
fn a_drain_takes_away_the_water_joined_to_the_point() {
    let mut g = basin();
    for (square, w) in fill(&g, [100.0, 90.0], 0.0, Kind::Lake).unwrap() {
        g.set_water(square.0, square.1, w);
    }
    let drained = drain(&g, [84.0, 84.0]).unwrap();
    assert!(drained.iter().all(|(_, w)| *w == Water::default()), "{drained:?}");
    assert!(!drained.is_empty());
    assert!(drain(&g, [400.0, 400.0]).unwrap_err().contains("no water"));
}

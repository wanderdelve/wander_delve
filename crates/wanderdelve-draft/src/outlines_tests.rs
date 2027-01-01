use crate::outlines::{
    along_others, area_of, clip_outline, inside, on_outline, overlapping, snap_outline, trace_along,
};

#[test]
fn an_outline_is_cut_back_to_where_its_neighbours_end() {
    let west = square(0.0, 0.0, 100.0);
    let (left, cut) = clip_outline(&square(50.0, 0.0, 100.0), std::slice::from_ref(&west), "zone").unwrap();
    assert!(!cut);
    assert!((area_of(&left) - 5000.0).abs() < 1.0, "{left:?}");
    assert!(left.iter().all(|p| p[0] >= 100.0 - 1e-6));
    assert!(
        clip_outline(&square(10.0, 10.0, 50.0), std::slice::from_ref(&west), "zone")
            .unwrap_err()
            .contains("cover it all")
    );
    assert!(
        clip_outline(&square(-50.0, -50.0, 300.0), std::slice::from_ref(&west), "zone")
            .unwrap_err()
            .contains("close round")
    );
    // A bar across the middle cuts it in two: the larger part's kept.
    let bar = vec![[40.0, -10.0], [60.0, -10.0], [60.0, 110.0], [40.0, 110.0]];
    let (left, cut) = clip_outline(
        &[[0.0, 0.0], [200.0, 0.0], [200.0, 100.0], [0.0, 100.0]],
        &[bar],
        "zone",
    )
    .unwrap();
    assert!(cut && left.iter().all(|p| p[0] >= 60.0 - 1e-6));
}

#[test]
fn points_near_a_neighbour_snap_onto_it() {
    let west = square(0.0, 0.0, 100.0);
    let drawn = vec![[102.0, 1.0], [200.0, 0.0], [200.0, 100.0], [98.0, 60.0]];
    let snapped = snap_outline(&drawn, std::slice::from_ref(&west));
    assert_eq!(snapped[0], [100.0, 0.0], "onto its corner");
    assert_eq!(snapped[3], [100.0, 60.0], "onto its edge");
    assert_eq!(overlapping(&snapped, std::slice::from_ref(&west)), None);
    assert_eq!(
        overlapping(&square(50.0, 0.0, 100.0), std::slice::from_ref(&west)),
        Some(0)
    );
    let far = vec![[300.0, 0.0], [400.0, 0.0], [400.0, 100.0]];
    assert_eq!(snap_outline(&far, &[west]), far, "nothing near");
}

#[test]
fn spots_are_found_and_traced_round_an_outline() {
    let s = square(0.0, 0.0, 100.0);
    let on = on_outline(&s, [50.0, -5.0]);
    assert_eq!((on.segment, on.at, on.along, on.off), (0, [50.0, 0.0], 50.0, 5.0));
    assert!(inside(&s, [10.0, 10.0]) && !inside(&s, [110.0, 10.0]));
    // From the south edge to the east edge, the short way: round the southeast corner.
    assert_eq!(
        trace_along(&s, [50.0, 0.0], [100.0, 50.0]),
        vec![[100.0, 0.0], [100.0, 50.0]]
    );
    // From the south edge to the west edge: round the southwest corner, against the points.
    assert_eq!(
        trace_along(&s, [50.0, 0.0], [0.0, 50.0]),
        vec![[0.0, 0.0], [0.0, 50.0]]
    );
}

#[test]
fn an_edge_along_a_neighbour_is_found() {
    let west = square(0.0, 0.0, 100.0);
    let east = square(100.0, 0.0, 100.0);
    let along = along_others(&east, &[west, square(500.0, 0.0, 10.0)]);
    assert_eq!(along.len(), 1);
    assert_eq!(along[0].other, 0);
    assert!(!along[0].whole);
    assert_eq!(along[0].from[0], 100.0);
    assert_eq!(along[0].to[0], 100.0);
}

fn square(x: f64, z: f64, side: f64) -> Vec<[f64; 2]> {
    vec![[x, z], [x + side, z], [x + side, z + side], [x, z + side]]
}

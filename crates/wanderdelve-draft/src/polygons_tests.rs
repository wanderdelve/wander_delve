use crate::polygons::*;

fn square(x0: f64, z0: f64, side: f64) -> Vec<[f64; 2]> {
    vec![[x0, z0], [x0 + side, z0], [x0 + side, z0 + side], [x0, z0 + side]]
}

fn area(polygons: &[Polygon]) -> f64 {
    rings(polygons)
        .iter()
        .map(|r| twice_area(r) / 2.0)
        .sum::<f64>()
        .abs()
}

#[test]
fn a_cut_from_the_middle_leaves_a_hole_and_an_overlap_keeps_whats_shared() {
    let cut = difference(&[square(0.0, 0.0, 10.0)], &[square(4.0, 4.0, 2.0)]);
    assert_eq!(cut.len(), 1);
    assert_eq!(cut[0].len(), 2, "an outline and its hole");
    assert!((area(&cut) - 96.0).abs() < 1e-6, "{}", area(&cut));
    let shared = intersection(&[square(0.0, 0.0, 10.0)], &[square(5.0, 5.0, 10.0)]);
    assert!((area(&shared) - 25.0).abs() < 1e-6);
}

#[test]
fn a_point_is_in_a_ring_or_out_and_left_is_a_quarter_turn() {
    let ring = square(0.0, 0.0, 10.0);
    assert!(in_polygon(&ring, [5.0, 5.0]));
    assert!(!in_polygon(&ring, [15.0, 5.0]));
    assert_eq!(left_of([1.0, 0.0]), [0.0, -1.0]);
}

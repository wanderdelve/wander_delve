use wanderdelve_edit::ops::Op;
use wanderdelve_edit::ridge::Peak;

use super::ridge::{RISE_FT, Ridge, Side, along};

/// A line of three points along x, on ground at 10 ft: an end, a peak, an end.
fn line() -> Ridge {
    let mut r = Ridge::default();
    let a = r.add([0.0, 0.0], 10.0, None).unwrap();
    let b = r.add([400.0, 0.0], 10.0, Some(a)).unwrap();
    r.add([800.0, 0.0], 10.0, Some(b)).unwrap();
    r
}

#[test]
fn clicks_add_points_whose_ends_sit_on_the_ground_and_the_rest_rise() {
    let mut r = Ridge::default();
    r.add([0.0, 0.0], 10.0, None);
    r.add([400.0, 0.0], 20.0, Some(0));
    assert!(r.op().is_none(), "two points make no peak");
    assert_eq!((r.height(0), r.height(1)), (10.0, 20.0), "both ends");
    r.add([800.0, 0.0], 30.0, Some(1));
    assert_eq!(r.height(1), 20.0 + RISE_FT, "now a peak");
    assert_eq!(r.height(2), 30.0);
    let Some(Op::Ridge { points, .. }) = r.op() else {
        panic!("a ridge")
    };
    assert_eq!(points[0], Peak::end([0.0, 0.0]));
    assert_eq!(points[1].height, Some(120.0));
    assert_eq!(points[2].height, None);
}

#[test]
fn three_crests_at_most_meet_at_a_point() {
    let mut r = line();
    assert!(r.add([400.0, 400.0], 10.0, Some(1)).is_some());
    assert!(!r.can_branch(1));
    assert!(r.add([400.0, -400.0], 10.0, Some(1)).is_none());
    assert!(r.add([800.0, 400.0], 10.0, Some(2)).is_some(), "an end grows on");
}

#[test]
fn clicking_a_crest_splits_it_at_its_height_there() {
    let mut r = line();
    let i = r.split(0, 0.5, 10.0);
    assert_eq!(r.nodes[i].at, [200.0, 0.0]);
    assert_eq!(r.height(i), 60.0, "halfway from the ground to the peak");
    assert_eq!(r.crests_at(i), 2);
    assert_eq!(r.crests.len(), 3);
    assert!(r.op().is_some());
}

#[test]
fn dropping_a_point_on_a_neighbour_takes_it_away() {
    let mut r = line();
    let i = r.split(0, 0.5, 10.0);
    assert!(!r.merge(i, 2), "not joined");
    assert!(r.merge(i, 1));
    assert_eq!(r.nodes.len(), 3);
    assert_eq!(r.crests.len(), 2);
    assert!(r.op().is_some());
    // Taking the peak into an end leaves two points and no ridge.
    assert!(r.merge(1, 0));
    assert!(r.op().is_none());
    assert_eq!(r.crests.len(), 1);
}

#[test]
fn a_point_stays_above_the_ground() {
    let mut r = line();
    r.set_height(1, 0.0);
    assert_eq!(r.height(1), 11.0);
    r.place(1, [400.0, 50.0], 300.0);
    assert_eq!(r.height(1), 301.0);
}

#[test]
fn side_handles_sit_at_the_foot_and_set_the_angle_dragged_to() {
    let mut r = line();
    // 80 ft along from the peak, the crest's 110 - 100/5 = 90 ft: 80 ft over the ground.
    let (spot, h) = r.handle_spot(0, 1);
    assert_eq!(spot, [320.0, 0.0]);
    assert!((h - 90.0).abs() < 1e-9);
    let foot = r.side_handle(0, 1, Side::Left, |_| 10.0);
    assert!(
        (foot[1] + 80.0 / 60f64.to_radians().tan()).abs() < 1e-6,
        "{foot:?}"
    );
    assert_eq!(foot[0], 320.0);
    // Dragged out to 80 ft from the crest: 45°.
    let angle = r.angle_to(0, 1, Side::Left, [320.0, -80.0], 10.0);
    assert!((angle - 45.0).abs() < 1e-9);
    r.set_side(0, 1, Side::Left, angle);
    assert_eq!(r.sides_at(0, 1), [45.0, 60.0]);
    assert_eq!(r.sides_at(0, 0), [60.0, 60.0], "the other end's its own");
}

#[test]
fn the_operation_lays_the_tree_out_with_sides_seen_from_where_each_joins() {
    let mut r = line();
    // A branch off the peak, and the first crest's left side at the peak 30°.
    let d = r.add([400.0, 400.0], 10.0, Some(1)).unwrap();
    r.set_side(0, 1, Side::Left, 30.0);
    // A crest drawn toward point 1 from a new point, so it runs the other way.
    r.crests[2] = super::ridge::Crest {
        a: d,
        b: 1,
        at_a: [50.0, 40.0],
        at_b: [70.0, 80.0],
    };
    let Some(Op::Ridge { points, .. }) = r.op() else {
        panic!("a ridge")
    };
    assert_eq!(points.len(), 4);
    assert_eq!(points[1].joins, Some(1));
    assert_eq!(points[1].from_sides, Some([60.0, 60.0]));
    assert_eq!(points[1].sides, Some([30.0, 60.0]));
    let branch = points.iter().find(|p| p.at == [400.0, 400.0]).unwrap();
    assert_eq!(branch.joins, Some(2));
    // Seen from point 1, the crest's left and right swap.
    assert_eq!(branch.from_sides, Some([80.0, 70.0]));
    assert_eq!(branch.sides, Some([40.0, 50.0]));
    assert!(r.op().unwrap().check().is_ok());
}

#[test]
fn along_finds_the_nearest_place_on_a_line() {
    assert_eq!(along([0.0, 0.0], [100.0, 0.0], [25.0, 10.0]), (0.25, 10.0));
    assert_eq!(along([0.0, 0.0], [100.0, 0.0], [-30.0, 40.0]), (0.0, 50.0));
}

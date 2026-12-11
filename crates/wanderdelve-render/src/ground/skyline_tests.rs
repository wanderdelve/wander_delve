use crate::ground::skyline::{Skyline, bands_ft};

#[test]
fn bands_double_from_where_the_ground_stops() {
    assert_eq!(bands_ft(1500.0), [1500.0, 3000.0, 6000.0, 12000.0, 24000.0]);
}

#[test]
fn the_skyline_is_worked_out_again_only_once_the_eye_has_moved_far_enough() {
    let platters = crate::testworld::fixture_ground().platters().unwrap();
    let mut skyline = Skyline::new(platters);
    let faces = skyline.update([-2500.0, 40.0, 6400.0], 1500.0).unwrap();
    assert!(!faces.is_empty());
    assert!(faces.len().is_multiple_of(3));
    // The nearest band's redone after 50 ft, no sooner.
    assert!(skyline.update([-2480.0, 40.0, 6400.0], 1500.0).is_none());
    assert!(skyline.update([-2440.0, 40.0, 6400.0], 1500.0).is_some());
    // A new sight redoes them all.
    assert!(skyline.update([-2440.0, 40.0, 6400.0], 2500.0).is_some());
}

#[test]
fn no_platters_no_skyline() {
    let mut skyline = Skyline::new(Vec::new());
    let faces = skyline.update([0.0, 0.0, 0.0], 1500.0).unwrap();
    assert!(faces.is_empty());
}

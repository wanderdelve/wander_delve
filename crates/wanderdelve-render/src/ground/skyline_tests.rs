use crate::ground::skyline::{BANDS, BINS, Grid, Skyline, bands_ft, horizon_profiles};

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

/// The nearest band's outline from the origin of a wall of land along z = 1000, its points
/// `heights` high and 128 ft apart, the middle one due south.
fn wall(heights: &[f32]) -> Vec<f32> {
    let middle = (heights.len() / 2) as f32;
    let grid = Grid {
        positions: (0..heights.len())
            .map(|k| [(k as f32 - middle) * 128.0, heights[k], 1000.0])
            .collect(),
        edges: (1..heights.len() as u32).map(|k| [k - 1, k]).collect(),
    };
    let profiles = horizon_profiles(&[&grid], [0.0; 3], &bands_ft(750.0), &[true; BANDS]);
    profiles.slope[..BINS].to_vec()
}

#[test]
fn an_outline_follows_the_slopes_between_points() {
    // A peak due south, 400 ft up, its sides falling to nothing 256 ft either way: across where
    // directions start again from 0.
    let slope = wall(&[0.0, 200.0, 400.0, 200.0, 0.0]);
    let reach = (0.256f64.atan() / std::f64::consts::TAU * BINS as f64) as usize;
    for k in 0..reach {
        let angle = (k as f64 + 0.5) / BINS as f64 * std::f64::consts::TAU;
        // Where that direction meets the wall, and how high it is there.
        let x = 1000.0 * angle.tan();
        let rise = (400.0 - x / 128.0 * 200.0) / x.hypot(1000.0);
        for at in [k, BINS - 1 - k] {
            assert!(
                (f64::from(slope[at]) - rise).abs() < 1e-4,
                "{at}: {} vs {rise}",
                slope[at]
            );
        }
    }
    // And nothing past its ends.
    assert!(
        slope[reach + 2..BINS - reach - 2]
            .iter()
            .all(|s| *s == f32::NEG_INFINITY)
    );
}

#[test]
fn land_nearer_than_the_outlines_start_is_left_out() {
    let grid = Grid {
        positions: vec![[0.0, 500.0, 600.0], [10.0, 100.0, 1000.0]],
        edges: vec![[0, 1]],
    };
    let profiles = horizon_profiles(&[&grid], [0.0; 3], &bands_ft(750.0), &[true; BANDS]);
    assert!(profiles.slope.iter().all(|s| *s <= 350.0 / 750.0));
    assert!(profiles.far.iter().all(|d| *d == 0.0 || *d >= 750.0));
    assert!(profiles.far.iter().any(|d| *d > 0.0));
}

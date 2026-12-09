use std::sync::Arc;

use serde_json::Value;
use wanderdelve_ground::platter::{Platter, platter_of, read_platter};

use crate::ground::skyline::{
    BANDS, BINS, Skyline, bands_ft, far_grid, horizon_profiles, inside_near, near_grid, profile_faces,
};

fn fixture() -> (Platter, Value) {
    let platter = read_platter(include_bytes!("../../../../testdata/platter/-1_0.platter")).unwrap();
    let expected = serde_json::from_str(include_str!("../../../../testdata/skyline/expected.json")).unwrap();
    (platter, expected)
}

fn points(v: &Value) -> Vec<[f32; 3]> {
    let flat: Vec<f32> = serde_json::from_value(v.clone()).unwrap();
    flat.chunks(3).map(|c| [c[0], c[1], c[2]]).collect()
}

#[test]
fn grids_and_outlines_come_out_as_the_old_clients() {
    let (platter, expected) = fixture();
    let eye: [f64; 3] = serde_json::from_value(expected["eye"].clone()).unwrap();
    let centre = ((eye[0] / 512.0).floor() as i64, (eye[2] / 512.0).floor() as i64);
    let reach = 6;
    let read = |tx: i64, tz: i64| {
        let (at, index) = platter_of(tx, tz);
        (at == (-1, 0)).then(|| platter.tiles.get(&index)).flatten()
    };
    let near = near_grid(read, centre, reach);
    let far = far_grid(&[((-1, 0), &platter)], inside_near(centre, reach));
    assert_eq!(near.positions, points(&expected["near"]));
    assert_eq!(far.positions, points(&expected["far"]));

    let bands = bands_ft(1500.0);
    let profiles = horizon_profiles(&[&near, &far], eye, &bands, &[true; BANDS]);
    let slope = expected["slope"].as_array().unwrap();
    let height = expected["height"].as_array().unwrap();
    assert_eq!(profiles.slope.len(), BANDS * BINS);
    for k in 0..BANDS * BINS {
        match slope[k].as_f64() {
            None => assert_eq!(profiles.slope[k], f32::NEG_INFINITY, "bin {k}"),
            Some(want) => {
                assert!((profiles.slope[k] as f64 - want).abs() < 1e-5, "bin {k}");
                let h = eye[1] + profiles.slope[k] as f64 * profiles.far[k] as f64;
                assert!((h - height[k].as_f64().unwrap()).abs() < 0.01, "bin {k}");
            }
        }
    }
    let faces = profile_faces(&profiles, eye, &[true; BANDS]);
    assert_eq!(faces.len() as u64, expected["faces"].as_u64().unwrap());
}

#[test]
fn bands_double_from_where_the_ground_stops() {
    assert_eq!(bands_ft(1500.0), [1500.0, 3000.0, 6000.0, 12000.0, 24000.0]);
}

#[test]
fn the_skyline_is_worked_out_again_only_once_the_eye_has_moved_far_enough() {
    let (platter, _) = fixture();
    let platter = Arc::new(platter);
    let read = |px: i64, pz: i64| ((px, pz) == (-1, 0)).then(|| platter.clone());
    let mut skyline = Skyline::default();
    let faces = skyline.update([-2500.0, 40.0, 6400.0], 1500.0, &read).unwrap();
    assert!(!faces.is_empty());
    assert!(faces.len().is_multiple_of(3));
    // The nearest band's redone after 50 ft, no sooner.
    assert!(skyline.update([-2480.0, 40.0, 6400.0], 1500.0, &read).is_none());
    assert!(skyline.update([-2440.0, 40.0, 6400.0], 1500.0, &read).is_some());
    // A new sight redoes them all.
    assert!(skyline.update([-2440.0, 40.0, 6400.0], 2500.0, &read).is_some());
}

#[test]
fn no_platters_no_skyline() {
    let mut skyline = Skyline::default();
    let faces = skyline.update([0.0, 0.0, 0.0], 1500.0, &|_, _| None).unwrap();
    assert!(faces.is_empty());
}

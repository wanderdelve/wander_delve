use crate::outlines::{area_of, inside};
use crate::regions::{
    Regions, add_boundary, douglas_peucker, grow_regions, longest_neighbour, move_boundary, regions_trouble,
    remove_boundary,
};

fn square(x: f64, z: f64, side: f64) -> Vec<[f64; 2]> {
    vec![[x, z], [x + side, z], [x + side, z + side], [x, z + side]]
}

fn flat(_: f64, _: f64) -> (f64, bool) {
    (0.0, false)
}

fn two(sample: &dyn Fn(f64, f64) -> (f64, bool)) -> (Vec<[f64; 2]>, Regions) {
    let zone = square(0.0, 0.0, 1200.0);
    let locations = vec![
        ("west".to_string(), square(150.0, 550.0, 100.0)),
        ("east".to_string(), square(950.0, 550.0, 100.0)),
    ];
    let grown = grow_regions(&zone, &locations, sample);
    (zone, grown)
}

#[test]
fn regions_cover_their_zone_hold_their_locations_and_share_their_boundary() {
    let (zone, grown) = two(&flat);
    assert_eq!(grown.len(), 2);
    let total: f64 = grown.values().map(|r| area_of(r)).sum();
    assert!((total - area_of(&zone)).abs() < area_of(&zone) * 0.01, "{total}");
    let entries: Vec<_> = grown
        .iter()
        .map(|(id, r)| {
            let own = if id == "west" {
                square(150.0, 550.0, 100.0)
            } else {
                square(950.0, 550.0, 100.0)
            };
            (id.clone(), own, r.clone())
        })
        .collect();
    assert_eq!(regions_trouble(&entries), None);
    assert!(inside(&grown["west"], [200.0, 600.0]) && inside(&grown["east"], [1000.0, 600.0]));
    let shared = grown["west"].iter().filter(|p| grown["east"].contains(p)).count();
    assert!(shared >= 2, "they share their boundary's points");
    let east_edge = grown["west"].iter().map(|p| p[0]).fold(0.0, f64::max);
    assert!(
        (east_edge - 600.0).abs() < 60.0,
        "halfway on the flat: {east_edge}"
    );
}

#[test]
fn boundaries_settle_on_ridges() {
    // A ridge at x = 850, nearer the east location.
    let ridge = |x: f64, _: f64| ((200.0 - (x - 850.0).abs()).max(0.0), false);
    let (_, grown) = two(&ridge);
    let edge = grown["west"].iter().map(|p| p[0]).fold(0.0, f64::max);
    assert!(edge > 700.0, "the west reaches up to the ridge: {edge}");
}

#[test]
fn boundary_points_are_moved_added_and_taken_away_in_every_region_that_has_them() {
    let zone = square(0.0, 0.0, 200.0);
    let mut regions = Regions::new();
    regions.insert(
        "a".into(),
        vec![[0.0, 0.0], [100.0, 0.0], [100.0, 200.0], [0.0, 200.0]],
    );
    regions.insert(
        "b".into(),
        vec![[100.0, 0.0], [200.0, 0.0], [200.0, 200.0], [100.0, 200.0]],
    );
    // The shared edge gets a point in the middle, in both.
    let added = add_boundary(&regions, [100.0, 0.0], [100.0, 200.0], [100.0, 100.0]).unwrap();
    assert_eq!(added.len(), 2);
    regions.extend(added);
    let moved = move_boundary(&zone, &regions, [100.0, 100.0], [120.0, 100.0]).unwrap();
    assert!(moved.values().all(|r| r.contains(&[120.0, 100.0])));
    assert!(
        move_boundary(&zone, &regions, [100.0, 0.0], [110.0, 0.0])
            .unwrap_err()
            .contains("zone's edge")
    );
    assert!(
        move_boundary(&zone, &regions, [100.0, 100.0], [300.0, 100.0])
            .unwrap_err()
            .contains("inside")
    );
    assert!(move_boundary(&zone, &regions, [50.0, 50.0], [60.0, 50.0]).is_err());
    let taken = remove_boundary(&zone, &regions, [100.0, 100.0]).unwrap();
    assert!(taken.values().all(|r| r.len() == 4));
    assert_eq!(longest_neighbour(&regions, "a").as_deref(), Some("b"));
    // Overlapping regions are trouble.
    let entries = vec![
        ("A".to_string(), Vec::new(), square(0.0, 0.0, 120.0)),
        ("B".to_string(), Vec::new(), square(100.0, 0.0, 100.0)),
    ];
    assert_eq!(regions_trouble(&entries).as_deref(), Some("two regions overlap"));
}

#[test]
fn lines_are_simplified_keeping_their_ends() {
    let line = vec![[0.0, 0.0], [10.0, 0.5], [20.0, 0.0], [30.0, 10.0]];
    assert_eq!(
        douglas_peucker(&line, 1.0),
        vec![[0.0, 0.0], [20.0, 0.0], [30.0, 10.0]]
    );
}

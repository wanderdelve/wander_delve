use super::*;
use crate::Camera;

/// Every tile and plate of plates (0, 0) and (0, -8), flat at sea level.
fn kept() -> HashMap<Place, Kept> {
    let mut out = HashMap::new();
    for pz in [0, -8] {
        let mut keep = |place| {
            let index = out.len() as u32;
            out.insert(
                place,
                Kept {
                    index,
                    low: 0.0,
                    high: 0.0,
                },
            );
        };
        keep(Place::Plate(0, pz));
        for k in 0..64 {
            keep(Place::Tile(k % 8, pz * 8 + k / 8));
        }
    }
    out
}

/// What's drawn from the middle of plate (0, 0), 500 ft up, looking `heading`.
fn drawn(heading: f32, full: &[(i64, i64)]) -> Vec<Instance> {
    let camera = Camera {
        at: Vec3::new(2048.0, 500.0, 2048.0),
        heading,
        tilt: -10.0,
        fov: 60.0,
        aspect: 1.5,
    };
    let frustum = Frustum::of(camera.view_projection());
    chosen(&kept(), &full.iter().copied().collect(), camera.at, &frustum)
}

#[test]
fn near_plates_are_drawn_a_tile_at_a_time_and_far_ones_whole() {
    let north = drawn(180.0, &[]);
    let whole: Vec<_> = north.iter().filter(|i| i.part_ft == 512.0).collect();
    assert_eq!(whole.len(), 1);
    assert_eq!(whole[0].origin, [0.0, -32768.0]);
    let tiles = north.iter().filter(|i| i.part_ft == 64.0).count();
    assert!(
        (8..40).contains(&tiles),
        "those of the near plate in sight, {tiles}"
    );
    let south = drawn(0.0, &[]);
    assert!(south.iter().all(|i| i.part_ft == 64.0), "the far one's behind");
}

#[test]
fn tiles_drawn_in_full_are_left_out() {
    let has = |drawn: &[Instance], origin| drawn.iter().any(|i| i.origin == origin);
    assert!(has(&drawn(180.0, &[]), [2048.0, 0.0]));
    assert!(!has(&drawn(180.0, &[(4, 0)]), [2048.0, 0.0]));
    // Even where its plate's far, and the rest of that plate's still drawn.
    let far = drawn(180.0, &[(0, -64)]);
    assert!(!has(&far, [0.0, -32768.0]));
    assert!(has(&far, [512.0, -32768.0]));
}

#[test]
fn ground_added_takes_the_next_places_and_whats_there_keeps_its_own() {
    let mut places = HashMap::new();
    let first = give_places(&mut places, vec![(9, 0), (0, 0), (1, 0)], (0, 0), 100);
    assert_eq!(first, [(0, 0), (1, 0), (9, 0)], "nearest first");
    assert_eq!(places.len(), 5, "and their two plates");
    let before = places.clone();
    let tiles = vec![(0, 0), (1, 0), (2, 0), (9, 0)];
    assert_eq!(give_places(&mut places, tiles, (0, 0), 100), [(2, 0)]);
    assert!(before.iter().all(|(place, at)| places[place] == *at));
    assert_eq!(places[&Place::Tile(2, 0)], 5);
    // Past the most there's room for, the furthest go without.
    give_places(&mut places, vec![(30, 0), (3, 0)], (0, 0), 8);
    assert!(places.contains_key(&Place::Tile(3, 0)) && !places.contains_key(&Place::Tile(30, 0)));
}

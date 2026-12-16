//! The old editor's cases for its path tool (`create/walk.test.js`), on ground of our own.

use wanderdelve_source::grid::Water;
use wanderdelve_source::land::{Chunk, Ground};

use super::*;

/// Ground of `wide` chunks by one, its corners `height(x, z)` ft high, with lake water at
/// `water(x, z)` ft over the 64 ft squares that have it.
fn ground(wide: i32, height: impl Fn(f64, f64) -> f64, water: impl Fn(f64, f64) -> Option<f64>) -> Terrain {
    use wanderdelve_source::grid::{CELLS, CORNERS, SMALL};
    let mut g = Ground::default();
    let size = CELLS as f64 * CELL_FT;
    let small = size / SMALL as f64;
    for cx in 0..wide {
        let mut chunk = Chunk::flat(0);
        let west = f64::from(cx) * size;
        for k in 0..CORNERS * CORNERS {
            let (x, z) = ((k % CORNERS) as f64 * CELL_FT, (k / CORNERS) as f64 * CELL_FT);
            chunk.heights.set(k, (height(west + x, z) * 4.0).round() as i32);
        }
        for k in 0..SMALL * SMALL {
            let (x, z) = ((k % SMALL) as f64 * small, (k / SMALL) as f64 * small);
            if let Some(level) = water(west + x, z) {
                let lake = Water {
                    kind: 2,
                    level: (level * 4.0) as _,
                    wet: u64::MAX,
                };
                chunk.water.set(k, lake);
            }
        }
        g.insert(cx, 0, chunk);
    }
    Terrain::new(g)
}

fn run(terrain: &Terrain, from: [f64; 2], to: [f64; 2], most: f64) -> (Search, Option<Way>) {
    let mut s = WalkSearch::new(from, to, most);
    while s.step(terrain, 1000, |_| {}) == Search::Searching {}
    (s.state, s.way)
}

#[test]
fn it_goes_straight_across_flat_ground_telling_each_cell_it_reaches() {
    let flat = ground(1, |_, _| 10.0, |_, _| None);
    let mut s = WalkSearch::new([10.0, 10.0], [410.0, 10.0], 1000.0);
    let mut reached = Vec::new();
    while s.step(&flat, 7, |r| reached.push(r)) == Search::Searching {}
    let way = s.way.clone().unwrap();
    assert_eq!((way.ft, way.swum, way.points.len()), (400.0, 0.0, 2));
    assert_eq!(
        (reached[0].cell, reached[0].ft, reached[0].swum),
        ([1, 1], 0.0, false)
    );
    assert_eq!(reached.last().unwrap().ft, 400.0);
    assert_eq!(reached.len(), s.reached);
    assert_eq!(s.step(&flat, 1, |_| panic!("it's done")), Search::Found);
    let (state, way) = run(&flat, [10.0, 10.0], [12.0, 12.0], 1000.0);
    assert_eq!((state, way.unwrap().ft), (Search::Found, 0.0), "there already");
}

#[test]
fn it_goes_through_a_gap_in_a_wall_and_not_at_all_without_one_near() {
    let walled = |gap: bool| {
        let wall = move |x: f64, z: f64| {
            let here = (x - 300.0).abs() < 20.0 && !(gap && z > 380.0 && z < 440.0);
            if here { 110.0 } else { 10.0 }
        };
        ground(1, wall, |_, _| None)
    };
    let (state, way) = run(&walled(true), [100.0, 100.0], [500.0, 100.0], 2000.0);
    assert_eq!(state, Search::Found);
    let way = way.unwrap();
    assert!(way.ft > 600.0, "{}", way.ft);
    for p in way.points.iter().filter(|p| (p.at[0] - 300.0).abs() < 20.0) {
        assert!(p.at[1] > 380.0 && p.at[1] < 440.0, "{p:?}");
    }
    let shut = run(&walled(false), [100.0, 400.0], [500.0, 400.0], 600.0);
    assert_eq!(shut, (Search::None, None));
    assert_eq!(
        run(&walled(true), [100.0, 100.0], [500.0, 100.0], 500.0).0,
        Search::None
    );
}

#[test]
fn it_climbs_a_gentle_slope_and_not_a_steep_one_even_slanting_across_it() {
    let ramp = |rise: f64| {
        ground(
            1,
            move |x, _| 10.0 + ((x - 100.0) * rise).clamp(0.0, 200.0),
            |_, _| None,
        )
    };
    let way = |rise| run(&ramp(rise), [50.0, 2000.0], [600.0, 2000.0], 1500.0).0;
    assert_eq!(way(1.0), Search::Found);
    assert_eq!(way(1.5), Search::None, "56 degrees");
}

#[test]
fn it_swims_deep_water_but_not_up_a_falls_or_out_at_a_high_bank() {
    // A channel 20 ft deep from x 192 to 320, its banks at its level.
    let in_channel = |x: f64| (192.0..320.0).contains(&x);
    let water = move |x: f64, _: f64| in_channel(x).then_some(20.0);
    let dug = move |x: f64, _: f64| if x > 192.0 && x < 320.0 { 0.0 } else { 20.0 };
    let (state, way) = run(&ground(1, dug, water), [100.0, 2000.0], [400.0, 2000.0], 1000.0);
    assert_eq!(state, Search::Found);
    let way = way.unwrap();
    assert!((90.0..130.0).contains(&way.swum), "{}", way.swum);
    assert!(way.points.iter().any(|p| p.swum) && !way.points[0].swum);
    // The far bank 40 ft over the water.
    let high = move |x: f64, z: f64| if x >= 320.0 { 60.0 } else { dug(x, z) };
    assert_eq!(
        run(&ground(1, high, water), [100.0, 2000.0], [400.0, 2000.0], 1000.0).0,
        Search::None
    );
    // Water at 60 ft west of x 320 and 20 ft past it.
    let level = |x: f64, _: f64| Some(if x < 320.0 { 60.0 } else { 20.0 });
    let falls = ground(1, |_, _| 0.0, level);
    let (up, down) = ([600.0, 2000.0], [100.0, 2000.0]);
    assert_eq!(run(&falls, down, up, 800.0).0, Search::Found, "down it");
    assert_eq!(run(&falls, up, down, 800.0).0, Search::None, "not up it");
}

#[test]
fn off_the_ground_is_open_sea() {
    // Two shores with a wall between that only the sea goes round.
    let wall = |x: f64, _: f64| if (x - 300.0).abs() < 20.0 { 100.0 } else { 1.0 };
    let (state, way) = run(
        &ground(1, wall, |_, _| None),
        [100.0, 40.0],
        [500.0, 40.0],
        1000.0,
    );
    assert_eq!(state, Search::Found);
    assert!(way.unwrap().points.iter().any(|p| p.swum && p.at[1] < 0.0));
}

#[test]
fn a_land_says_where_theres_no_ground_and_what_it_found() {
    let dir = crate::cli_tests::hills();
    let e = Editing::open(dir.path(), None).unwrap();
    let (state, way) = e.walk([100.0, 100.0], [900.0, 100.0], MOST_FT).unwrap();
    assert_eq!((state, way.unwrap().ft), (Search::Found, 800.0));
    let err = e.walk([100.0, 100.0], [-900.0, 100.0], MOST_FT).unwrap_err();
    assert!(err.contains("no ground"), "{err}");
    assert!(e.walk([100.0, 100.0], [200.0, 100.0], 0.0).is_err());
}

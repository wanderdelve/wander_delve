use wanderdelve_source::land::{Chunk, Ground};

use super::terrain::{Draws, Terrain};

fn terrain() -> Terrain {
    let mut ground = Ground::default();
    ground.insert(0, 0, Chunk::flat(40));
    Terrain::new(ground)
}

#[test]
fn its_tiles_heights_are_the_grounds_in_feet_and_none_off_it() {
    let t = terrain();
    t.edit(|g| {
        g.set_height(65, 1, 100);
        vec![(65, 1)]
    });
    let heights = t.tile_heights(1, 0).unwrap();
    assert_eq!(heights[66], 25.0, "corner (1, 1) of tile (1, 0)");
    assert_eq!(heights[0], 10.0);
    assert!(t.tile_heights(8, 0).is_none(), "past the chunk");
    assert!(t.tile_heights(-1, 0).is_none());
}

#[test]
fn it_says_once_which_tiles_changed() {
    let t = terrain();
    assert!(t.take_changed().is_empty());
    t.edit(|g| {
        g.set_height(64, 3, 100);
        g.set_height(130, 200, 100);
        vec![(64, 3), (130, 200)]
    });
    // The first corner's on the edge tiles (0, 0) and (1, 0) share.
    assert_eq!(t.take_changed(), [(0, 0), (1, 0), (2, 3)]);
    assert!(t.take_changed().is_empty());
}

#[test]
fn its_height_between_corners_is_on_the_face_its_over_as_the_game_has_it() {
    let t = terrain();
    t.edit(|g| {
        g.set_height(1, 0, 80);
        vec![(1, 0)]
    });
    assert_eq!(t.height_at(4.0, 0.0), Some(15.0));
    assert_eq!(t.height_at(0.0, 0.0), Some(10.0));
    // Cell (0, 0) splits from its northwest corner to its southeast, so its middle is on that
    // diagonal, at 10 ft, not lifted by the northeast corner as a blend of all four would be.
    assert_eq!(t.height_at(4.0, 4.0), Some(10.0));
    assert_eq!(t.height_at(6.0, 2.0), Some(15.0));
    assert_eq!(t.height_at(-4.0, 0.0), None);
    assert_eq!(t.bounds(), Some([0.0, 0.0, 4096.0, 4096.0]));
}

#[test]
fn its_water_is_the_level_over_each_wet_cell() {
    let t = terrain();
    t.edit(|g| {
        g.change(0, 0, wanderdelve_source::grid::Layer::Water, |c| {
            // The 64 ft chunk at (1, 0) holds water 30 ft up over its cell (2, 3).
            let wet = 1 << (3 * 8 + 2);
            c.water.set(
                1,
                wanderdelve_source::grid::Water {
                    kind: 2,
                    level: 120,
                    wet,
                },
            );
        });
        Vec::new()
    });
    assert_eq!(t.water_at(64.0 + 2.0 * 8.0 + 1.0, 3.0 * 8.0 + 1.0), Some(30.0));
    assert_eq!(
        t.water_at(64.0 + 3.0 * 8.0 + 1.0, 3.0 * 8.0 + 1.0),
        None,
        "the next cell is dry"
    );
    assert_eq!(t.water_at(1.0, 1.0), None);
    assert_eq!(t.water_at(-1.0, 1.0), None);
}

#[test]
fn a_cells_steepness_is_its_steeper_face_in_degrees() {
    let t = terrain();
    assert_eq!(t.steepness(5, 5), Some(0.0));
    // Its east edge up 8 ft: both its faces rise 8 ft over 8, 45°.
    t.edit(|g| {
        g.set_height(6, 5, 72);
        g.set_height(6, 6, 72);
        Vec::new()
    });
    assert!((t.steepness(5, 5).unwrap() - 45.0).abs() < 1e-9);
    // One corner up 8 ft: the face under it rises along both its edges, 54.7°.
    assert!((t.steepness(6, 4).unwrap() - 2f64.sqrt().atan().to_degrees()).abs() < 1e-9);
    assert_eq!(t.steepness(-1, 0), None);
}

#[test]
fn it_finds_the_cells_too_steep_in_an_area_and_counts_its_edits() {
    let t = terrain();
    assert_eq!(t.edits(), 0);
    assert!(t.too_steep(0, 0, 20, 20, 50.0).is_empty());
    t.edit(|g| {
        g.set_height(10, 10, 400);
        Vec::new()
    });
    assert_eq!(t.edits(), 1);
    let steep = t.too_steep(0, 0, 20, 20, 50.0);
    let cells: Vec<_> = steep.iter().map(|c| c.0).collect();
    assert_eq!(
        cells,
        [(9, 9), (10, 9), (9, 10), (10, 10)],
        "the four round the raised corner"
    );
    assert_eq!(steep[0].1, [10.0, 10.0, 10.0, 100.0]);
    assert!(t.too_steep(-5, -5, -1, -1, 50.0).is_empty(), "off the ground");
}

#[test]
fn a_tiles_water_is_each_wet_cells_level_and_type() {
    let t = terrain();
    assert_eq!(t.tile_water(0, 0), None, "dry");
    t.edit(|g| {
        // Square (9, 1) is in tile (1, 0): its cell (2, 3) wet, a pond at 30 ft.
        g.set_water(
            9,
            1,
            wanderdelve_source::grid::Water {
                kind: 3,
                level: 120,
                wet: 1 << (3 * 8 + 2),
            },
        );
        Vec::new()
    });
    let (level, kind) = t.tile_water(1, 0).unwrap();
    let cell = (8 + 3) * 64 + 8 + 2;
    assert_eq!((level[cell], kind[cell]), (30.0, 2));
    assert_eq!(level.iter().filter(|l| !l.is_nan()).count(), 1);
    assert_eq!(t.tile_water(0, 0), None);
    assert_eq!(t.tile_water(-1, 0), None);
}

#[test]
fn a_tiles_flow_is_each_cells_way_and_speed() {
    use wanderdelve_ground::plate::flow_code;
    let t = terrain();
    assert_eq!(t.tile_flow(1, 0), None, "still");
    t.edit(|g| {
        let mut runs = [0; 64];
        runs[3 * 8 + 2] = flow_code(0.0, 4.0);
        g.set_flows(9, 1, Some(runs));
        Vec::new()
    });
    let flow = t.tile_flow(1, 0).unwrap();
    let cell = (8 + 3) * 64 + 8 + 2;
    assert!(flow[2 * cell].abs() < 1e-5 && (flow[2 * cell + 1] - 4.0).abs() < 1e-5);
    assert_eq!(flow.iter().filter(|v| v.abs() > 1e-5).count(), 1);
    assert_eq!(flow_code(0.1, 0.0), 0, "too slow to keep");
    assert_eq!(flow_code(99.0, -0.001), 63, "held to the fastest, east");
}

#[test]
fn its_tiles_cells_are_the_grounds_terrain_and_all_can_be_drawn_again() {
    let t = terrain();
    t.edit(|g| {
        g.set_terrain(65, 2, 48);
        vec![(65, 2)]
    });
    t.take_changed();
    let cells = t.tile_terrain(1, 0).unwrap();
    assert_eq!((cells[2 * 64 + 1], cells[0]), (48, 0));
    assert!(t.tile_terrain(8, 0).is_none());
    let edits = t.edits();
    t.touch_all();
    assert_eq!(t.take_changed().len(), 64);
    assert!(t.edits() > edits);
}

#[test]
fn each_that_draws_hears_of_the_changes_on_its_own() {
    let t = terrain();
    for by in Draws::ALL {
        t.take_changed_for(by);
    }
    t.edit(|g| {
        g.set_height(70, 70, 100);
        vec![(70, 70)]
    });
    for by in Draws::ALL {
        assert_eq!(t.take_changed_for(by), [(1, 1)], "{by:?}");
        assert!(t.take_changed_for(by).is_empty());
    }
}

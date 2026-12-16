#[test]
fn a_drawn_tile_has_the_heights_the_game_walks_on() {
    let ground = crate::testworld::fixture_ground();
    let tile = ground
        .drawn_tile(0, 0)
        .unwrap()
        .expect("the fixture has tile 0, 0");
    assert_eq!(tile.heights.len(), crate::CELL_CORNERS * crate::CELL_CORNERS);
    assert_eq!(tile.terrain.len(), crate::TILE_CELLS * crate::TILE_CELLS);
    assert!(ground.tiles().contains(&(0, 0)));
    // The fixture's plates are from before paint.
    assert_eq!(tile.paint, None);
    let corner = f64::from(tile.heights[3 * crate::CELL_CORNERS + 5]);
    let walked = ground
        .height_at(5.0 * crate::CELL_FT, 3.0 * crate::CELL_FT)
        .unwrap()
        .unwrap();
    assert!((corner - walked).abs() < 1e-3, "{corner} vs {walked}");
    assert!(ground.drawn_tile(500, 500).unwrap().is_none());
}

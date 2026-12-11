use crate::platter::{platter_of, platter_of_plate};

#[test]
fn tiles_and_plates_find_their_platter() {
    assert_eq!(platter_of(0, 0), ((0, 0), 0));
    assert_eq!(platter_of(-1, 0), ((-1, 0), 63));
    assert_eq!(platter_of(65, 66), ((1, 1), 2 * 64 + 1));
    assert_eq!(platter_of_plate(-1, 9), ((-1, 1), 8 + 7));
}

/// A tile at 10 ft, the corners of its part 0 (its first 8 x 8 cells) a cliff 20 ft a cell up
/// eastward, and its part 63 under water at 12.3 ft.
fn tile() -> crate::plate::Tile {
    use crate::plate::{CELL_CORNERS, TILE_CELLS};
    let mut heights = vec![10.0f32; CELL_CORNERS * CELL_CORNERS];
    for j in 0..=8 {
        for i in 0..=8 {
            heights[j * CELL_CORNERS + i] = 10.0 + 20.0 * i as f32;
        }
    }
    let mut level = vec![f32::NAN; TILE_CELLS * TILE_CELLS];
    for j in 56..64 {
        for i in 56..64 {
            level[j * TILE_CELLS + i] = 12.3;
        }
    }
    crate::plate::Tile {
        heights,
        level: Some(level),
        ..Default::default()
    }
}

#[test]
fn a_tile_rendition_keeps_its_corners_peaks_water_and_steep_parts() {
    let r = crate::platter::tile_rendition(&tile());
    assert_eq!(r.heights.len(), 81);
    assert_eq!((r.heights[0], r.heights[1], r.heights[2]), (10.0, 170.0, 10.0));
    let peak = r.peak.unwrap();
    assert_eq!(
        (peak[0], peak[1], peak[63]),
        (170.0, 170.0, 10.0),
        "a corner on an edge is in both parts"
    );
    let water = r.water.unwrap();
    assert_eq!((water[63], water[0]), (Some(12.25), None), "to a quarter foot");
    let steep = r.steep.unwrap();
    assert_eq!(
        (steep[0], steep[1], steep[2]),
        (63, 8, 0),
        "and its drop back down"
    );
    let dry = crate::plate::Tile {
        level: None,
        heights: vec![1.0; 65 * 65],
        ..Default::default()
    };
    let flat = crate::platter::tile_rendition(&dry);
    assert!(flat.water.is_none() && flat.steep.is_none());
}

#[test]
fn a_plate_rendition_is_its_tiles_met_at_their_corners() {
    let r = crate::platter::tile_rendition(&tile());
    let plate = crate::platter::plate_rendition(|i, j| ((i, j) == (0, 0)).then_some(&r)).unwrap();
    assert_eq!(plate.heights[0], 10.0, "tile 0's northwest corner");
    assert_eq!(plate.heights[1], 10.0, "tile 0's northeast corner");
    assert_eq!(plate.heights[2], -100.0, "no tile: the sea floor");
    let peak = plate.peak.unwrap();
    assert_eq!((peak[0], peak[1]), (170.0, -100.0));
    assert!(crate::platter::plate_rendition(|_, _| None).is_none());
}

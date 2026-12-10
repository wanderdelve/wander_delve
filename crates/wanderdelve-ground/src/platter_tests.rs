use serde_json::Value;

use crate::platter::{platter_of, platter_of_plate, read_platter};

#[test]
fn renditions_read_as_the_old_client_reads_them() {
    let platter = read_platter(include_bytes!("../../../testdata/platter/-1_0.platter")).unwrap();
    let expected: Value =
        serde_json::from_str(include_str!("../../../testdata/platter/expected.json")).unwrap();
    for (key, map) in [("tiles", &platter.tiles), ("plates", &platter.plates)] {
        let want = expected[key].as_array().unwrap();
        assert_eq!(map.len(), want.len(), "{key}");
        for entry in want {
            let index = entry[0].as_u64().unwrap() as usize;
            let heights: Vec<f32> = serde_json::from_value(entry[1].clone()).unwrap();
            let peak: Option<Vec<f32>> = serde_json::from_value(entry[2].clone()).unwrap();
            let got = &map[&index];
            assert_eq!(got.heights, heights, "{key} {index}");
            assert_eq!(got.peak, peak, "{key} {index}");
        }
    }
}

#[test]
fn tiles_keep_their_parts_water_and_steepness() {
    let platter = read_platter(include_bytes!("../../../testdata/platter/-1_0.platter")).unwrap();
    let water = platter.tiles[&703].water.as_ref().unwrap();
    assert_eq!(water.len(), 64);
    assert_eq!(water[0], Some(0.0), "the sea, at 0 ft");
    assert!(platter.tiles.values().all(|t| t.water.is_some()));
    assert!(platter.plates.values().all(|p| p.water.is_none()));

    // A tile with the fixture's heights, its last part wet at 1 ft, and its first two all steep.
    let fixture = std::str::from_utf8(include_bytes!("../../../testdata/platter/-1_0.platter")).unwrap();
    let heights = fixture.lines().find(|l| l.starts_with("t 703 ")).unwrap();
    let text = format!(
        "platter 8 0 0\n{}\ntw 703 {}IAE{}\nts 703 //{}\n",
        heights,
        "~~~".repeat(63),
        "A".repeat(64),
        "A".repeat(62),
    );
    let t = &read_platter(text.as_bytes()).unwrap().tiles[&703];
    assert_eq!(t.water.as_ref().unwrap()[0], None);
    assert_eq!(t.water.as_ref().unwrap()[63], Some(1.0));
    assert_eq!(&t.steep.as_ref().unwrap()[..3], &[63, 63, 0]);
}

#[test]
fn tiles_and_plates_find_their_platter() {
    assert_eq!(platter_of(0, 0), ((0, 0), 0));
    assert_eq!(platter_of(-1, 0), ((-1, 0), 63));
    assert_eq!(platter_of(65, 66), ((1, 1), 2 * 64 + 1));
    assert_eq!(platter_of_plate(-1, 9), ((-1, 1), 8 + 7));
}

#[test]
fn other_files_and_versions_are_refused() {
    assert!(read_platter(b"plate 1\n").is_err());
    assert!(read_platter(b"platter 4 0 0\n").is_err());
    assert!(read_platter(b"platter 8 0 0\nzz 1 x\n").is_err());
}

#[test]
fn the_ground_reads_a_continents_platters_and_none_where_theres_no_file() {
    let mut files = std::collections::BTreeMap::new();
    files.insert("world.json".to_string(), br#"{"name": "platters"}"#.to_vec());
    files.insert(
        "places/continents/main/platters/-1_0.platter".to_string(),
        include_bytes!("../../../testdata/platter/-1_0.platter").to_vec(),
    );
    let (_dir, ground) = crate::testworld::ground_of(&files);
    let platter = ground.platter(-1, 0).unwrap().unwrap();
    assert!(platter.tiles.contains_key(&703));
    assert!(ground.platter(0, 0).unwrap().is_none());
    let all = ground.platters().unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].0, (-1, 0));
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

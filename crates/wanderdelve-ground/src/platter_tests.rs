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

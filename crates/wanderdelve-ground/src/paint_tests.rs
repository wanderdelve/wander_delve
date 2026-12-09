use serde_json::Value;

use crate::paint::{Paint, SPOTS};

/// A real tile's paint, and what the old client's reader makes of it (testdata/paint/README.md).
fn fixture() -> (Paint, Value) {
    let lines: Vec<&str> = include_str!("../../../testdata/paint/tile.txt").lines().collect();
    let expected: Value =
        serde_json::from_str(include_str!("../../../testdata/paint/expected.json")).unwrap();
    let of = |tag: &str| -> Vec<&str> { lines.iter().copied().filter(|l| l.starts_with(tag)).collect() };
    let map = expected["m"].as_str().unwrap();
    let paint = Paint::read(of("g ")[0], &of("p "), &[map]).unwrap();
    (paint, expected)
}

#[test]
fn a_tiles_paint_reads_as_the_old_client_reads_it() {
    let (paint, expected) = fixture();
    for (c, (chunk, want)) in paint
        .chunks
        .iter()
        .zip(expected["chunks"].as_array().unwrap())
        .enumerate()
    {
        let looks: Vec<u16> = serde_json::from_value(want[0].clone()).unwrap();
        let patches: Vec<u8> = serde_json::from_value(want[1].clone()).unwrap();
        let sum: u64 = chunk.weights.iter().flatten().map(|&w| u64::from(w)).sum();
        assert_eq!(chunk.looks, looks, "chunk {c}");
        assert_eq!(chunk.patches.to_vec(), patches, "chunk {c}");
        assert_eq!(sum, want[2].as_u64().unwrap(), "chunk {c}");
        let some = &expected["w5"][c];
        if !some.is_null() {
            assert_eq!(
                u64::from(chunk.weight(0, 0, 1)),
                some[0].as_u64().unwrap(),
                "chunk {c}"
            );
            assert_eq!(
                u64::from(chunk.weight(4, 4, 2)),
                some[1].as_u64().unwrap(),
                "chunk {c}"
            );
            assert_eq!(
                u64::from(chunk.weight(8, 8, 1)),
                some[2].as_u64().unwrap(),
                "chunk {c}"
            );
        }
    }
    let map: Vec<u8> = serde_json::from_value(expected["map"].clone()).unwrap();
    assert_eq!(paint.maps[&64].to_vec(), map);
    assert_eq!(map.len(), SPOTS * SPOTS * 3);
}

#[test]
fn broken_paint_says_so() {
    assert!(Paint::read::<&str>("g AE", &[], &[]).is_err());
    // A chunk with five looks.
    assert!(Paint::read::<&str>("g AEAG FAAAAA", &[], &[]).is_err());
    // A chunk naming a look past the palette.
    assert!(Paint::read::<&str>("g AE BB", &[], &[]).is_err());
    assert_eq!(Paint::read::<&str>("g AE BA", &[], &[]).unwrap(), Paint::plain(4));
}

#[test]
fn a_drawn_tile_has_the_heights_the_game_walks_on() {
    let ground = crate::testworld::fixture_ground();
    let tile = ground
        .drawn_tile(0, 0)
        .unwrap()
        .expect("the fixture has tile 0, 0");
    assert_eq!(tile.heights.len(), crate::CELL_CORNERS * crate::CELL_CORNERS);
    assert_eq!(tile.terrain.len(), crate::TILE_CELLS * crate::TILE_CELLS);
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

use serde_json::Value;
use wanderdelve_ground::paint::Paint;

use crate::ground::paint_maps::{NONE, painted, unpainted};

fn fixture() -> (Paint, Value) {
    let lines: Vec<&str> = include_str!("../../../../testdata/paint/tile.txt")
        .lines()
        .collect();
    let expected: Value =
        serde_json::from_str(include_str!("../../../../testdata/paint/expected.json")).unwrap();
    let of = |tag: &str| -> Vec<&str> { lines.iter().copied().filter(|l| l.starts_with(tag)).collect() };
    let paint = Paint::read(of("g ")[0], &of("p "), &[expected["m"].as_str().unwrap()]).unwrap();
    (paint, expected)
}

#[test]
fn chunks_hold_their_looks_and_patches_as_the_old_client_gives_them() {
    let (paint, expected) = fixture();
    let want: Vec<u8> = serde_json::from_value(expected["paintChunks"].clone()).unwrap();
    assert_eq!(painted(&paint, |_, _| None).chunks, want);
}

#[test]
fn weights_every_two_feet_are_the_old_clients_sealed_at_chunk_edges() {
    let (paint, expected) = fixture();
    let weights = painted(&paint, |_, _| None).weights;
    for want in expected["paintWeights"].as_array().unwrap() {
        let k = want[0].as_u64().unwrap() as usize;
        let rgba: [u8; 4] = serde_json::from_value(want[1].clone()).unwrap();
        let got = &weights[k * 4..k * 4 + 4];
        for c in 0..4 {
            assert!(got[c].abs_diff(rgba[c]) <= 1, "texel {k}: {got:?} vs {rgba:?}");
        }
    }
}

#[test]
fn unpainted_tiles_have_no_looks() {
    let maps = unpainted();
    assert_eq!(&maps.chunks[..4], [NONE; 4]);
    assert!(maps.weights.iter().all(|&w| w == 0));
}

#[test]
fn edges_between_tiles_are_sealed_with_the_neighbours_paint() {
    let (paint, _) = fixture();
    let alone = painted(&paint, |_, _| None);
    let joined = painted(&paint, |di, dj| (di, dj).eq(&(1, 0)).then_some(&paint));
    // The tile's east edge changes, as the tile beside it now shares it; its west edge doesn't.
    let texel = |maps: &crate::ground::paint_maps::PaintMaps, i: usize, j: usize| {
        let k = (j * crate::ground::paint_maps::SPOTS_SIDE + i) * 4;
        maps.weights[k..k + 4].to_vec()
    };
    let side = crate::ground::paint_maps::SPOTS_SIDE;
    let east_differs = (0..side).any(|j| texel(&alone, side - 1, j) != texel(&joined, side - 1, j));
    assert!(east_differs);
    assert!((0..side).all(|j| texel(&alone, 0, j) == texel(&joined, 0, j)));
}

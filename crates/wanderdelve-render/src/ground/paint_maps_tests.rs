use serde_json::Value;

use crate::ground::paint_maps::{SPOTS_SIDE, painted};

fn fixture() -> (wanderdelve_ground::paint::Paint, Value) {
    let expected: Value =
        serde_json::from_str(include_str!("../../../../testdata/paint/expected.json")).unwrap();
    let paint = crate::testworld::fixture_paint();
    (paint, expected)
}

#[test]
fn chunks_hold_their_looks_and_patches_as_the_old_client_gives_them() {
    let (paint, expected) = fixture();
    let want: Vec<u8> = serde_json::from_value(expected["paintChunks"].clone()).unwrap();
    assert_eq!(painted(&paint, |_, _| None).chunks, want);
}

/// The fixture's spots, east and south, by a chunk's edge where neither chunk shows a look they
/// share: they fade to one, where the old client left a hard line.
const FADED: [(usize, usize); 8] = [
    (106, 161),
    (126, 217),
    (161, 121),
    (62, 193),
    (63, 157),
    (64, 218),
    (67, 207),
    (98, 158),
];

#[test]
fn weights_every_two_feet_are_the_old_clients_sealed_at_chunk_edges() {
    let (paint, expected) = fixture();
    let weights = painted(&paint, |_, _| None).weights;
    for want in expected["paintWeights"].as_array().unwrap() {
        let k = want[0].as_u64().unwrap() as usize;
        let rgba: [u8; 4] = serde_json::from_value(want[1].clone()).unwrap();
        let got = &weights[k * 4..k * 4 + 4];
        let same = (0..4).all(|c| got[c].abs_diff(rgba[c]) <= 1);
        let faded = FADED.contains(&(k % SPOTS_SIDE, k / SPOTS_SIDE));
        assert!(same != faded, "texel {k}: {got:?} vs {rgba:?}");
    }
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

#[test]
fn an_edge_where_no_shared_look_shows_fades_to_one_from_both_sides() {
    use wanderdelve_ground::paint::{Chunk, POINTS, Paint, WEIGHT_STEPS};
    // Litter under dirt beside litter under mud, the dirt and mud covering it all.
    let covered = |over: u16| Paint {
        chunks: (0..64)
            .map(|_| Chunk {
                looks: vec![10, over],
                patches: [0; 3],
                weights: Some([WEIGHT_STEPS, 0, 0].repeat(POINTS * POINTS)),
            })
            .collect(),
        maps: Default::default(),
    };
    let (dirt, mud) = (covered(2), covered(7));
    let west = painted(&dirt, |di, dj| (di, dj).eq(&(1, 0)).then_some(&mud));
    let east = painted(&mud, |di, dj| (di, dj).eq(&(-1, 0)).then_some(&dirt));
    let over =
        |maps: &crate::ground::paint_maps::PaintMaps, i: usize| maps.weights[(100 * SPOTS_SIDE + i) * 4];
    assert_eq!(
        (over(&west, SPOTS_SIDE - 1), over(&east, 0)),
        (0, 0),
        "litter at the edge"
    );
    assert_eq!(
        (over(&west, SPOTS_SIDE - 8), over(&east, 7)),
        (255, 255),
        "its own 8 ft in"
    );
}

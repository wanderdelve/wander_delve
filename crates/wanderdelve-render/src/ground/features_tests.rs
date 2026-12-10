use wanderdelve_ground::{BIOMES, CELL_CORNERS, DrawnTile, TILE_CELLS};

use super::features::cell_looks;
use crate::clutter::cells::near_water;

/// The old client's paint for a made-up tile (`testdata/paint/features.json`, written by the
/// cluster's `tmp/stock-packages/paint.mjs`).
fn theirs() -> serde_json::Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/paint/features.json");
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// The made-up tile, as the script makes it: every terrain in blocks, slopes from flat to too
/// steep, a lake of each water type and water dotted about.
fn tile() -> DrawnTile {
    let n = TILE_CELLS;
    let mut heights = vec![0f32; CELL_CORNERS * CELL_CORNERS];
    for j in 0..CELL_CORNERS {
        for i in 0..CELL_CORNERS {
            let (x, z) = (i as f64, j as f64);
            let h = 10.0
                + 6.0 * (x * 0.3).sin()
                + 4.0 * (z * 0.21).cos()
                + if i > 40 { (x - 40.0) * 4.0 } else { 0.0 }
                + if j > 50 { (z - 50.0) * 12.0 } else { 0.0 };
            heights[j * CELL_CORNERS + i] = h as f32;
        }
    }
    let terrains = BIOMES.names.len();
    let (mut terrain, mut level, mut kind) = (vec![0u8; n * n], vec![f32::NAN; n * n], vec![0u8; n * n]);
    for j in 0..n {
        for i in 0..n {
            let k = j * n + i;
            terrain[k] = ((i / 5 + (j / 7) * 3) % terrains) as u8;
            if ((8..20).contains(&i) && (8..18).contains(&j)) || (i * 3 + j) % 37 == 0 {
                level[k] = 14.0 + (j % 3) as f32;
                kind[k] = ((i / 4) % 5) as u8;
            }
        }
    }
    DrawnTile {
        heights,
        terrain,
        level: Some(level),
        kind,
        flow: None,
        paint: None,
        mouth: None,
    }
}

/// The water near each of the tile's cells, from its own water alone, as the script finds it.
fn near(tile: &DrawnTile) -> [Vec<f32>; 3] {
    let n = TILE_CELLS as i64;
    let level = tile.level.clone().unwrap();
    near_water(tile, |i, j| {
        if i < 0 || j < 0 || i >= n || j >= n {
            return None;
        }
        let k = (j * n + i) as usize;
        (!level[k].is_nan()).then(|| (level[k], tile.kind[k]))
    })
}

fn numbers(v: &serde_json::Value) -> Vec<u64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_u64().unwrap())
        .collect()
}

#[test]
fn cells_take_the_looks_their_class_gives_them_as_the_old_client_has_it() {
    let tile = tile();
    let [near, runs, _] = near(&tile);
    let ours = cell_looks(&tile, &near, &runs);
    let theirs = theirs();
    let cells = &theirs["cells"];
    for (what, ours, theirs) in [
        (
            "looks",
            ours.looks.iter().map(|&v| u64::from(v)).collect::<Vec<_>>(),
            numbers(&cells["looks"]),
        ),
        (
            "patches",
            ours.patches.iter().map(|&v| u64::from(v)).collect(),
            numbers(&cells["patches"]),
        ),
        (
            "shares",
            ours.shares.iter().map(|&v| u64::from(v)).collect(),
            numbers(&cells["shares"]),
        ),
    ] {
        let wrong: Vec<usize> = (0..ours.len()).filter(|&k| ours[k] != theirs[k]).collect();
        assert!(
            wrong.is_empty(),
            "{what}: {} cells differ, first {:?}: ours {} theirs {}",
            wrong.len(),
            wrong.first().map(|k| (k % TILE_CELLS, k / TILE_CELLS)),
            ours[wrong[0]],
            theirs[wrong[0]]
        );
    }
}

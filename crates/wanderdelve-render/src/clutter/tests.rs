use super::place::{Cell, Water, tile_clutter};

/// The made-up tile the old client's tileClutter was run on (the cluster's
/// `tmp/stock-packages/clutter.mjs`): every terrain in turn, slopes flat to steep, and water of
/// each kind.
fn cell_at(i: usize, j: usize) -> Cell {
    let (fi, fj) = (i as f64, j as f64);
    let height = 10.0 + 6.0 * (fi * 0.3).sin() + 4.0 * (fj * 0.21).cos();
    let terrains = wanderdelve_ground::BIOMES.names.len();
    let water = match (i * 3 + j) % 9 {
        0 => Some(Water {
            wet: true,
            level: height + (j % 8) as f64,
            kind: Some((j % 5) as u8),
            running: j % 5 == 4,
            sea: false,
        }),
        1 => Some(Water {
            wet: false,
            level: height - (i % 5) as f64,
            kind: None,
            running: i.is_multiple_of(2),
            sea: j.is_multiple_of(3),
        }),
        _ => None,
    };
    Cell {
        height,
        slope: ((i * 7 + j * 3) % 61) as f64,
        biome: (i + j * 5) % terrains,
        water,
    }
}

fn height_at(x: f64, z: f64) -> f64 {
    10.0 + 3.0 * (x * 0.05).sin() + 2.0 * (z * 0.07).cos()
}

#[test]
fn clutter_grows_where_the_old_client_grows_it() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/clutter/tile.json");
    let theirs: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let ours = tile_clutter(1, -2, cell_at, height_at);
    assert_eq!(ours.len() as u64, theirs["count"].as_u64().unwrap());
    let mut counts = std::collections::BTreeMap::<&str, u64>::new();
    for c in &ours {
        *counts.entry(c.kind).or_default() += 1;
    }
    for (kind, count) in theirs["counts"].as_object().unwrap() {
        assert_eq!(
            counts.get(kind.as_str()),
            Some(&count.as_u64().unwrap()),
            "{kind}"
        );
    }
    let every = theirs["every"].as_u64().unwrap() as usize;
    let close = |a: f64, b: &serde_json::Value, what: &str| {
        assert!((a - b.as_f64().unwrap()).abs() < 1e-5, "{what}: {a} against {b}");
    };
    for (n, t) in theirs["instances"].as_array().unwrap().iter().enumerate() {
        let c = &ours[n * every];
        assert_eq!(c.kind, t[0].as_str().unwrap());
        for (k, v) in [c.x, c.y, c.z, c.yaw, c.scale].into_iter().enumerate() {
            close(v, &t[k + 1], c.kind);
        }
        for (k, v) in c.normal.into_iter().enumerate() {
            close(v, &t[6][k], "normal");
        }
        let colors = t[7].as_array().unwrap();
        assert_eq!(c.colors.len(), colors.len());
        for (ours, theirs) in c.colors.iter().zip(colors) {
            match ours {
                Some(rgb) => (0..3).for_each(|k| close(rgb[k], &theirs[k], "colour")),
                None => assert!(theirs.is_null(), "{}: a part left out", c.kind),
            }
        }
    }
}

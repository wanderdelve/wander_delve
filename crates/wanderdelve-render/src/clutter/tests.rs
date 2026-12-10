use super::place::{Cell, Water, tile_clutter};

/// The made-up tile the old client's tileClutter was run on (the cluster's
/// `tmp/stock-packages/clutter.mjs`): every terrain in turn, slopes flat to steep, and water of
/// each kind.
fn cell_at(i: usize, j: usize) -> Cell {
    let (fi, fj) = (i as f64, j as f64);
    let height = 10.0 + 6.0 * (fi * 0.3).sin() + 4.0 * (fj * 0.21).cos();
    let terrains = wanderdelve_ground::Biomes::stock().terrains.len();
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
    let ours = tile_clutter(1, -2, &wanderdelve_ground::Biomes::stock(), cell_at, height_at);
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

#[test]
fn every_kinds_shapes_are_made_about_a_foot_big() {
    use super::shapes::variants;
    for (name, kind) in super::KINDS.iter() {
        for part in &kind.parts {
            let shapes = variants(&part.shape);
            assert!(!shapes.is_empty(), "{name}'s {}", part.shape);
            for shape in shapes {
                assert_eq!(shape.positions.len() % 3, 0);
                assert_eq!(shape.normals.len(), shape.positions.len());
                for (p, n) in shape.positions.iter().zip(&shape.normals) {
                    assert!(p.iter().all(|v| v.abs() <= 1.2), "{}: {p:?}", part.shape);
                    assert!(p[1] >= -0.6, "{} stands about on the ground: {p:?}", part.shape);
                    let length = n.iter().map(|v| v * v).sum::<f32>().sqrt();
                    // A blade's tip has no area, and no normal.
                    assert!(
                        (length - 1.0).abs() < 1e-4 || length == 0.0,
                        "{}: normal {n:?}",
                        part.shape
                    );
                }
            }
        }
    }
    // Nine blades of two segments, two triangles each.
    assert_eq!(variants("tuft")[0].positions.len(), 9 * 2 * 2 * 3);
    assert_eq!(variants("fern").len(), 4);
    let lily = &variants("lily")[0];
    assert!(lily.normals.iter().all(|n| n[1] > 0.99), "a lily pad faces up");
    let patch = &variants("patch")[0];
    assert!(patch.normals.iter().all(|n| n[1] > 0.99), "a patch faces up");
    // Vines are drawn upward, to hang as they're turned: a strand runs 1 ft up, and a loop hangs
    // between two points 1 ft apart.
    let extent = |shape: &super::shapes::Shape, k: usize| {
        let v = shape.positions.iter().map(|p| p[k]);
        (
            v.clone().fold(f32::INFINITY, f32::min),
            v.fold(f32::NEG_INFINITY, f32::max),
        )
    };
    for strand in variants("vine") {
        let (lo, hi) = extent(&strand, 1);
        assert!(
            lo > -0.1 && (0.95..1.1).contains(&hi),
            "a strand runs from {lo} to {hi}"
        );
    }
    let loops = variants("vineLoop");
    assert_eq!(loops.len(), 3);
    for (a, b) in loops.iter().zip(loops.iter().skip(1)) {
        assert_ne!(a, b, "each variant is its own");
    }
    let (lo, hi) = extent(&loops[0], 0);
    assert!(
        (-0.6..-0.45).contains(&lo) && (0.45..0.6).contains(&hi),
        "a loop spans {lo} to {hi}"
    );
}

#[test]
fn the_frond_picture_has_a_stem_and_leaflets_on_clear() {
    use super::shapes::{FROND_H, FROND_W, frond_picture};
    let pixels = frond_picture();
    let alpha = |x: u32, y: u32| pixels[((y * FROND_W + x) * 4 + 3) as usize];
    assert_eq!(alpha(FROND_W / 2, FROND_H - 1), 255, "the stem's foot");
    assert_eq!(alpha(0, 0), 0, "clear in the corner");
    let covered = pixels.chunks(4).filter(|p| p[3] == 255).count() as f64;
    let share = covered / f64::from(FROND_W * FROND_H);
    assert!((0.2..0.8).contains(&share), "leaflets cover {share}");
}

/// A flat dry tile 10 ft up, all of terrain 0.
fn dry_tile() -> wanderdelve_ground::DrawnTile {
    use wanderdelve_ground::{CELL_CORNERS, TILE_CELLS};
    wanderdelve_ground::DrawnTile {
        biomes: wanderdelve_ground::Biomes::stock(),
        heights: vec![10.0; CELL_CORNERS * CELL_CORNERS],
        terrain: vec![0; TILE_CELLS * TILE_CELLS],
        level: None,
        kind: Vec::new(),
        flow: None,
        paint: None,
        mouth: None,
        road: None,
    }
}

#[test]
fn a_dry_cell_knows_the_highest_water_within_two_cells() {
    use super::cells::{cell, near_water};
    let tile = dry_tile();
    // A river runs down the tile's east edge, just off it, at 9 ft; the sea lies to the north.
    let near = near_water(&tile, |i, j| match (i, j) {
        (64, _) => Some((9.0, 4)),
        (_, -1) => Some((0.0, 0)),
        _ => None,
    });
    let at = |i: usize, j: usize| cell(&tile, &near, i, j);
    assert_eq!(at(30, 30).water, None, "far from both");
    let bank = at(62, 30).water.unwrap();
    assert!(!bank.wet && bank.running && !bank.sea);
    assert_eq!(bank.level, 9.0);
    assert_eq!(at(61, 30).water, None, "three cells off");
    let shore = at(30, 0).water.unwrap();
    assert!(shore.sea && !shore.running && shore.level == 0.0);
    let c = at(5, 5);
    assert_eq!((c.height, c.slope, c.biome), (10.0, 0.0, 0));
}

#[test]
fn slopes_are_in_degrees() {
    let s = super::cells::slope_of(0.0, 8.0, 0.0, 8.0, 8.0);
    assert!((s - 45.0).abs() < 1e-9);
}

#[test]
fn level_slabs_cover_the_cells_they_lie_over_as_the_old_client_has_them() {
    let theirs: serde_json::Value = serde_json::from_slice(
        &std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/covers.json"))
            .unwrap(),
    )
    .unwrap();
    let slabs: Vec<wanderdelve_ground::Slab> = theirs["slabs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| wanderdelve_ground::Slab::read(s.clone()).unwrap())
        .collect();
    for tz in -1..=2 {
        for tx in -1..=4 {
            let covers = super::covers::covers_over(&slabs, tx, tz);
            let mut ours: Vec<usize> = super::covers::covered_cells(&covers, tx, tz)
                .into_iter()
                .collect();
            ours.sort();
            let want: Vec<usize> = theirs["tiles"]
                .get(format!("{tx},{tz}"))
                .map(|v| serde_json::from_value(v.clone()).unwrap())
                .unwrap_or_default();
            assert_eq!(ours, want, "tile {tx}, {tz}");
        }
    }
}

#[test]
fn clutter_grows_round_cave_mouths_as_the_old_client_grows_it() {
    let theirs: serde_json::Value = serde_json::from_slice(
        &std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/mouth-clutter.json"))
            .unwrap(),
    )
    .unwrap();
    let floats = |v: &serde_json::Value| -> Vec<f64> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_f64().unwrap())
            .collect()
    };
    let ints = |v: &serde_json::Value| -> Vec<u32> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_u64().unwrap() as u32)
            .collect()
    };
    let (gp, gi) = (
        floats(&theirs["ground"]["positions"]),
        ints(&theirs["ground"]["indices"]),
    );
    let (rp, ri) = (
        floats(&theirs["rock"]["positions"]),
        ints(&theirs["rock"]["indices"]),
    );
    let lips: Vec<[f64; 3]> = floats(&theirs["lips"])
        .chunks(3)
        .map(|c| [c[0], c[1], c[2]])
        .collect();
    let ox = 512.0;
    let rock_at = |x: f64, z: f64| x - ox > 112.0 && z < 88.0;
    for case in theirs["cases"].as_array().unwrap() {
        let entrances: Vec<wanderdelve_ground::CaveEntrance> =
            serde_json::from_value(case["entrances"].clone()).unwrap();
        let named: Vec<&'static str> = match case["tags"].as_array() {
            Some(tags) => tags
                .iter()
                .map(|t| {
                    if t == "forest" {
                        "forest"
                    } else if t == "swamp" {
                        "swamp"
                    } else if t == "plains" {
                        "plains"
                    } else {
                        "rocky"
                    }
                })
                .collect(),
            None => Vec::new(),
        };
        let split = case["tags"] == "split";
        let tags_at = |x: f64, _z: f64| -> Vec<String> {
            if !split {
                named.iter().map(|t| t.to_string()).collect()
            } else if x - ox < 100.0 {
                vec!["forest".to_string()]
            } else {
                vec!["plains".to_string(), "rocky".to_string()]
            }
        };
        let mouths = super::mouths::Mouths {
            ground: Some(super::mouths::Faces {
                positions: &gp,
                indices: &gi,
            }),
            rock: super::mouths::Faces {
                positions: &rp,
                indices: &ri,
            },
            lips: &lips,
            entrances: &entrances,
            tags_at: &tags_at,
            rock_at: &rock_at,
        };
        let ours = super::mouths::mouth_clutter(1, 0, &mouths);
        let want = case["pieces"].as_array().unwrap();
        let id = &entrances[0].id;
        assert_eq!(
            ours.iter().map(|c| c.kind).collect::<Vec<_>>(),
            want.iter()
                .map(|p| p["kind"].as_str().unwrap())
                .collect::<Vec<_>>(),
            "{id}"
        );
        for (c, p) in ours.iter().zip(want) {
            let near = |a: f64, b: &serde_json::Value| (a - b.as_f64().unwrap()).abs() < 1e-6;
            assert!(
                near(c.x, &p["x"]) && near(c.y, &p["y"]) && near(c.z, &p["z"]),
                "{id}: {c:?} at {p}"
            );
            assert!(
                near(c.yaw, &p["yaw"]) && near(c.scale, &p["scale"]),
                "{id}: {c:?} {p}"
            );
            assert!(
                (0..3).all(|k| near(c.normal[k], &p["normal"][k])),
                "{id}: {c:?} {p}"
            );
            for (ours, theirs) in c.colors.iter().zip(p["colors"].as_array().unwrap()) {
                match ours {
                    None => assert!(theirs.is_null()),
                    Some(rgb) => assert!((0..3).all(|k| near(rgb[k], &theirs[k])), "{id}: {c:?} {p}"),
                }
            }
        }
    }
}

use super::place::{Cell, Look, Water, tile_clutter};

/// A made-up tile: every terrain in turn, slopes flat to steep, and water of each kind.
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

/// What every kind a rule names grows as in these tests: two variants of each, 0.5 to 1.5 times
/// as big, the pebbles lying along the ground.
fn looks(kind: &str) -> Option<std::sync::Arc<Look>> {
    kind.starts_with("stock-objects:clutter/").then(|| {
        std::sync::Arc::new(Look {
            variants: vec![format!("{kind}-1").into(), format!("{kind}-2").into()],
            size: [0.5, 1.5],
            lie: kind.ends_with("/pebble"),
        })
    })
}

#[test]
fn each_kind_a_rule_names_grows_as_one_of_its_variants_at_a_size_in_its_range() {
    let ours = tile_clutter(
        1,
        -2,
        &wanderdelve_ground::Biomes::stock(),
        &looks,
        cell_at,
        height_at,
    );
    assert!(ours.len() > 1000, "{} pieces", ours.len());
    let mut variants = std::collections::BTreeSet::new();
    for c in &ours {
        let (set, n) = c.kind.rsplit_once('-').unwrap();
        assert!(looks(set).is_some(), "{} is one of a kind's variants", c.kind);
        variants.insert(n.to_string());
        assert!((0.5..=1.5).contains(&c.scale), "{}: {}", c.kind, c.scale);
        if !set.ends_with("/pebble") {
            assert_eq!(c.normal, [0.0, 1.0, 0.0], "{} stands upright", c.kind);
        }
    }
    assert_eq!(
        variants.into_iter().collect::<Vec<_>>(),
        ["1", "2"],
        "both variants grow"
    );
    assert!(
        ours.iter()
            .any(|c| c.kind.starts_with("stock-objects:clutter/pebble") && c.normal != [0.0, 1.0, 0.0]),
        "pebbles lie along the slope"
    );
    let lilies: Vec<_> = ours
        .iter()
        .filter(|c| c.kind.starts_with("stock-objects:clutter/lily"))
        .collect();
    assert!(!lilies.is_empty());
    assert!(
        lilies.iter().all(|c| c.y != height_at(c.x, c.z)),
        "lilies float on the water"
    );
    // It's the same every time.
    assert_eq!(
        ours,
        tile_clutter(
            1,
            -2,
            &wanderdelve_ground::Biomes::stock(),
            &looks,
            cell_at,
            height_at
        )
    );
}

#[test]
fn a_kind_with_no_object_grows_nothing() {
    let none = |_: &str| None;
    assert!(
        tile_clutter(
            1,
            -2,
            &wanderdelve_ground::Biomes::stock(),
            &none,
            cell_at,
            height_at
        )
        .is_empty()
    );
    let pebbles = |kind: &str| looks(kind).filter(|_| kind.ends_with("/pebble"));
    let grown = tile_clutter(
        1,
        -2,
        &wanderdelve_ground::Biomes::stock(),
        &pebbles,
        cell_at,
        height_at,
    );
    assert!(!grown.is_empty());
    assert!(grown.iter().all(|c| c.kind.contains("/pebble-")));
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

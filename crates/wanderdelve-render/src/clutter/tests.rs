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
        ways: None,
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
fn rules_grow_by_the_water_they_name() {
    let water = |side: &str, rest: serde_json::Value| {
        let mut w = serde_json::json!({"side": [side]});
        w.as_object_mut()
            .unwrap()
            .extend(rest.as_object().unwrap().clone());
        w
    };
    let rule = |kind: &str, water: Option<serde_json::Value>| {
        let mut r = serde_json::json!({"kind": format!("stock-objects:clutter/{kind}"), "per": 4});
        if let Some(w) = water {
            r["water"] = w;
        }
        r
    };
    let biomes = wanderdelve_ground::Biomes::of(vec![(
        0,
        serde_json::json!({"name": "test", "clutter": [
            rule("grass", None),
            rule("bed", Some(water("in", serde_json::json!({"edge": [null, -1]})))),
            rule("shallows", Some(water("in", serde_json::json!({"edge": [-1, null]})))),
            rule("pad", Some(water("on", serde_json::json!({})))),
            rule("bank", Some(water("out", serde_json::json!({"running": true, "edge": [0, 1]})))),
            rule("shore", Some(water("out", serde_json::json!({"running": false})))),
            rule("kelp", Some(water("in", serde_json::json!({"sea": true})))),
        ]}),
    )])
    .unwrap();
    // Running water 3 ft deep to the west, its bank half a foot over it, then dry ground far off.
    let cell_at = |i: usize, _j: usize| Cell {
        height: 10.0,
        slope: 0.0,
        biome: 0,
        water: match i {
            0..20 => Some(Water {
                wet: true,
                level: 13.0,
                kind: Some(1),
                running: true,
                sea: false,
            }),
            20..40 => Some(Water {
                wet: false,
                level: 9.5,
                kind: None,
                running: true,
                sea: false,
            }),
            _ => None,
        },
    };
    let grown = tile_clutter(0, 0, &biomes, &looks, cell_at, |_, _| 10.0);
    let band = |kind: &str| -> std::collections::BTreeSet<&str> {
        grown
            .iter()
            .filter(|c| c.kind.starts_with(&format!("stock-objects:clutter/{kind}-")))
            .map(|c| match c.x {
                x if x < 160.0 => "wet",
                x if x < 320.0 => "bank",
                _ => "dry",
            })
            .collect()
    };
    assert_eq!(band("grass"), ["bank", "dry"].into());
    assert_eq!(band("bed"), ["wet"].into());
    assert!(band("shallows").is_empty(), "too deep");
    assert_eq!(band("pad"), ["wet"].into());
    assert_eq!(band("bank"), ["bank"].into());
    assert!(band("shore").is_empty(), "the water's running");
    assert!(band("kelp").is_empty(), "it isn't the sea");
    let pads = grown.iter().filter(|c| c.kind.contains("/pad-"));
    assert!(pads.clone().all(|c| c.y == 13.0), "pads float");
    assert!(
        grown
            .iter()
            .filter(|c| c.kind.contains("/bed-"))
            .all(|c| c.y == 10.0)
    );
    let steep = |i, j| Cell {
        slope: 50.0,
        ..cell_at(i, j)
    };
    assert!(
        tile_clutter(0, 0, &biomes, &looks, steep, |_, _| 10.0).is_empty(),
        "nothing grows too steep to walk"
    );
}

/// A cave 96 ft square on two levels, floors at 0 and 24 ft, each 12 ft high, in tile (0, 0).
fn two_levels() -> wanderdelve_ground::CaveBake {
    use wanderdelve_ground::baking::{Network, bake};
    use wanderdelve_source::caves::{Span, Voxels};
    let mut v = Voxels::empty([0, 0, 0], [96, 0, 96], [192, 48, 192]);
    let (w, _) = v.size();
    for k in 0..24 {
        for i in 0..24 {
            v.columns[k * w + i] = vec![
                Span {
                    floor: 0,
                    height: 3,
                    open: false,
                },
                Span {
                    floor: 6,
                    height: 3,
                    open: false,
                },
            ];
        }
    }
    let n = Network::of(&v);
    wanderdelve_ground::CaveBake::of(n.origin, bake(&n))
}

#[test]
fn a_cave_themes_clutter_grows_on_each_of_its_floors_and_nowhere_else() {
    use super::place::cave_clutter;
    use wanderdelve_ground::cave_themes::CaveClutter;
    let bake = two_levels();
    let rules = [
        CaveClutter {
            kind: "stock-objects:clutter/pebble".into(),
            per: 1.0,
            patches: 0.0,
        },
        CaveClutter {
            kind: "nothing:here".into(),
            per: 4.0,
            patches: 0.0,
        },
    ];
    let ours = cave_clutter(0, 0, &rules, &bake, &looks);
    assert_eq!(
        ours,
        cave_clutter(0, 0, &rules, &bake, &looks),
        "the same each time"
    );
    let (mut low, mut high) = (0, 0);
    for c in &ours {
        assert!(
            (96.0..192.0).contains(&c.x) && (96.0..192.0).contains(&c.z),
            "in the cave: {c:?}"
        );
        let on = bake
            .floors_at(c.x, c.z)
            .iter()
            .any(|f| (f.height - c.y).abs() < 0.01);
        assert!(on, "on a floor: {c:?}");
        assert!(c.kind.starts_with("stock-objects:clutter/pebble-"), "{}", c.kind);
        if c.y < 12.0 { low += 1 } else { high += 1 }
    }
    // 96 ft square is 576 squares 4 ft across; the walls' edges take some.
    assert!(low > 300 && high > 300, "{low} low, {high} high");
    assert!(
        cave_clutter(1, 0, &rules, &bake, &looks).is_empty(),
        "none off its box"
    );
}

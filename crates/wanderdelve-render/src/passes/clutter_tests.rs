use super::*;

#[test]
fn each_piece_has_its_own_number_as_the_old_client_gives_it() {
    let theirs = [
        (100.3, -42.7, 0.27682344149798155),
        (-3000.12, 777.5, 0.5729665404651314),
        (0.0, 0.0, 0.0),
        (5.125, 9.875, 0.2517881658859551),
    ];
    for (x, z, own) in theirs {
        assert!((f64::from(own_number(x, z)) - own).abs() < 1e-7, "{x}, {z}");
    }
}

#[test]
fn pieces_thin_out_across_the_fade_each_at_its_own_distance() {
    let from = RADIUS_FT * FADE_FROM;
    assert!(shows(0.0, from - 1.0), "everything shows nearer than the fade");
    assert!(!shows(0.0, from + 1.0));
    assert!(shows(0.99, RADIUS_FT - 5.0));
    assert!(!shows(0.99, RADIUS_FT));
}

#[test]
fn each_part_of_a_piece_goes_with_its_shape() {
    let flowers = Clutter {
        kind: "flowers",
        x: 10.0,
        y: 2.0,
        z: 20.0,
        yaw: 1.0,
        scale: 0.8,
        normal: [0.0, 1.0, 0.0],
        colors: vec![Some([0.2, 0.5, 0.2]), Some([1.0, 1.0, 1.0])],
    };
    let fern = Clutter {
        kind: "fern",
        yaw: 0.003,
        colors: vec![Some([0.2, 0.5, 0.2])],
        ..flowers.clone()
    };
    let bloomless = Clutter {
        colors: vec![Some([0.2, 0.5, 0.2]), None],
        ..flowers.clone()
    };
    let slots = pieces(&[flowers, fern, bloomless]);
    let keys: Vec<Slot> = slots.keys().copied().collect();
    // A fern's variant is picked by its turn: floor(3) % 4.
    assert_eq!(keys, [("blooms", 0), ("fern", 3), ("stems", 0)]);
    assert_eq!(slots[&("stems", 0)].len(), 2);
    assert_eq!(slots[&("blooms", 0)].len(), 1, "a part left out isn't drawn");
    let bloom = slots[&("blooms", 0)][0];
    assert_eq!(
        (bloom.at, bloom.scale, bloom.color),
        ([10.0, 2.0, 20.0], 0.8, [1.0, 1.0, 1.0])
    );
}

#[test]
fn a_tile_with_no_ground_grows_nothing() {
    struct Nothing;
    impl crate::ground::tiles::TileSource for Nothing {
        fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
            None
        }
    }
    let source: Shared = std::sync::Arc::new(Nothing);
    assert!(make(&source, (0, 0)).is_empty());
}

#[test]
fn the_test_worlds_ground_grows_clutter_but_not_in_cave_mouths_on_roads_or_under_slabs() {
    let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/world");
    let files = std::sync::Arc::new(wanderdelve_world::files::Files::open(&world).unwrap());
    let source: Shared = std::sync::Arc::new(
        wanderdelve_ground::Ground::new(files, "main").with_biomes(wanderdelve_ground::Biomes::stock()),
    );
    let grown = make(&source, (0, 0));
    assert!(grown.len() > 1000, "{} pieces", grown.len());
    assert!(
        grown
            .iter()
            .all(|c| (0.0..512.0).contains(&c.x) && (0.0..512.0).contains(&c.z))
    );
    let tile = source.tile(0, 0).unwrap();
    let cell = |c: &Clutter| (c.z / 8.0).floor() as usize * 64 + (c.x / 8.0).floor() as usize;
    let roads: Vec<usize> = (0..64 * 64)
        .filter(|&k| tile.road.as_ref().is_some_and(|r| r[k] != 0))
        .collect();
    assert!(!roads.is_empty(), "the test world has roads");
    assert!(grown.iter().all(|c| !roads.contains(&cell(c))), "none on roads");
    // The floor at (100, 500) reaches over the tile's south edge.
    let floored = |c: &&Clutter| (100.0..130.0).contains(&c.x) && (500.0..512.0).contains(&c.z);
    assert_eq!(grown.iter().filter(floored).count(), 0, "none under the floor");
    // Only what grows round the mouth grows in its cells: without it, nothing does.
    let mouth = tile
        .mouth
        .expect("the test world's tunnel mouth reaches tile (0, 0)");
    let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/world");
    let files = std::sync::Arc::new(wanderdelve_world::files::Files::open(&world).unwrap());
    let plain: Shared = std::sync::Arc::new(NoMouths(
        wanderdelve_ground::Ground::new(files, "main").with_biomes(wanderdelve_ground::Biomes::stock()),
    ));
    let general = make(&plain, (0, 0));
    assert!(general.iter().all(|c| !mouth.cells.contains(&cell(c))));
    assert!(grown.len() > general.len(), "and some grows round the mouth");
}

/// The test world's ground, growing nothing round its cave mouths.
struct NoMouths(wanderdelve_ground::Ground);

impl crate::ground::tiles::TileSource for NoMouths {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        self.0.tile(tx, tz)
    }
    fn ground_height(&self, x: f64, z: f64) -> Option<f64> {
        crate::ground::tiles::TileSource::ground_height(&self.0, x, z)
    }
    fn plate_slabs(&self, px: i64, pz: i64) -> Vec<wanderdelve_ground::Slab> {
        crate::ground::tiles::TileSource::plate_slabs(&self.0, px, pz)
    }
}

/// The test world's ground, with a 60 ft square house standing on it at (300, 300).
struct WithHouse(wanderdelve_ground::Ground);

impl crate::ground::tiles::TileSource for WithHouse {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        self.0.tile(tx, tz)
    }
    fn ground_height(&self, x: f64, z: f64) -> Option<f64> {
        crate::ground::tiles::TileSource::ground_height(&self.0, x, z)
    }
    fn plate_structures(
        &self,
        px: i64,
        pz: i64,
    ) -> Vec<(
        wanderdelve_ground::Placement,
        std::sync::Arc<wanderdelve_ground::Structure>,
    )> {
        if (px, pz) != (0, 0) {
            return Vec::new();
        }
        let plan: wanderdelve_ground::Structure = serde_json::from_value(serde_json::json!({
            "floors": [{"id": "g", "y": 0, "height": 10, "areas": [[[0, 0], [60, 0], [60, 60], [0, 60]]]}]
        }))
        .unwrap();
        let placement = wanderdelve_ground::Placement {
            at: [300.0, 0.0, 300.0],
            ..Default::default()
        };
        vec![(placement, std::sync::Arc::new(plan))]
    }
}

#[test]
fn nothing_grows_where_a_structure_stands() {
    let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/world");
    let files = std::sync::Arc::new(wanderdelve_world::files::Files::open(&world).unwrap());
    let inside = |c: &&Clutter| (300.0..360.0).contains(&c.x) && (300.0..360.0).contains(&c.z);
    let bare: Shared = std::sync::Arc::new(
        wanderdelve_ground::Ground::new(files.clone(), "main")
            .with_biomes(wanderdelve_ground::Biomes::stock()),
    );
    assert!(
        make(&bare, (0, 0)).iter().filter(inside).count() > 20,
        "it grows there with no house"
    );
    let housed: Shared = std::sync::Arc::new(WithHouse(
        wanderdelve_ground::Ground::new(files, "main").with_biomes(wanderdelve_ground::Biomes::stock()),
    ));
    let grown = make(&housed, (0, 0));
    assert_eq!(grown.iter().filter(inside).count(), 0);
    assert!(grown.len() > 1000, "it grows round the house");
}

#[test]
fn a_tiles_pieces_fade_in_from_when_its_first_drawn_and_not_again() {
    let piece = Piece::default();
    let slots = |n: usize| -> Slots { [(("pebble", 0), vec![piece; n])].into_iter().collect() };
    let mut first = slots(3);
    stamp(None, &mut first, Some(12.5));
    assert!(first.values().flatten().all(|p| p.born == 12.5));
    let mut again = slots(2);
    stamp(Some(&first), &mut again, Some(40.0));
    assert!(
        again.values().flatten().all(|p| p.born == 12.5),
        "it keeps when it was first drawn"
    );
    let mut settled = slots(1);
    stamp(None, &mut settled, None);
    assert!(
        settled.values().flatten().all(|p| p.born < -1e8),
        "settling for a picture, it shows at once"
    );
}

#[test]
fn clutter_grows_round_the_test_worlds_cave_mouth() {
    let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/world");
    let files = std::sync::Arc::new(wanderdelve_world::files::Files::open(&world).unwrap());
    let ground =
        wanderdelve_ground::Ground::new(files, "main").with_biomes(wanderdelve_ground::Biomes::stock());
    let tiles: Vec<(i64, i64)> = (-1..=1)
        .flat_map(|tz| (-1..=2).map(move |tx| (tx, tz)))
        .filter(|&(tx, tz)| ground.mouth_rock(tx, tz).unwrap().is_some())
        .collect();
    assert!(!tiles.is_empty(), "the tunnel's mouth reaches a tile");
    let source: Shared = std::sync::Arc::new(ground);
    let (mut rock, mut on_rock) = (0, 0);
    for &tile in &tiles {
        let mouth = source.mouth_rock(tile.0, tile.1).unwrap();
        assert!(!mouth.lips.is_empty(), "{tile:?}: its lip");
        rock += mouth.rock.len();
        let (x0, z0) = (tile.0 as f64 * 512.0, tile.1 as f64 * 512.0);
        let cells = source.tile(tile.0, tile.1).unwrap().mouth.unwrap().cells;
        // Stones and crags in the mouth's cells lie on its rock: the general rules grow none there.
        on_rock += make(&source, tile)
            .iter()
            .filter(|c| matches!(c.kind, "crag" | "pebble" | "stone"))
            .filter(|c| {
                let k = ((c.z - z0) / 8.0).floor() as usize * 64 + ((c.x - x0) / 8.0).floor() as usize;
                cells.contains(&k)
            })
            .count();
    }
    assert!(rock > 0, "the rock by the lip");
    assert!(on_rock > 0, "rock and stones in the mouth");
}

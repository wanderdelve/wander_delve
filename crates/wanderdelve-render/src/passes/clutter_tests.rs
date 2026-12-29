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
fn each_piece_goes_with_its_kind() {
    let grass = Clutter {
        kind: "stock-objects:clutter/grass-1".into(),
        x: 10.0,
        y: 2.0,
        z: 20.0,
        yaw: 1.0,
        scale: 0.8,
        normal: [0.0, 1.0, 0.0],
    };
    let other = Clutter {
        x: 11.0,
        ..grass.clone()
    };
    let fern = Clutter {
        kind: "stock-objects:clutter/fern-3".into(),
        ..grass.clone()
    };
    let slots = pieces(&[grass, other, fern]);
    let keys: Vec<&str> = slots.keys().map(|k| &**k).collect();
    assert_eq!(
        keys,
        ["stock-objects:clutter/fern-3", "stock-objects:clutter/grass-1"]
    );
    let grasses = &slots["stock-objects:clutter/grass-1"];
    assert_eq!((grasses[0].at, grasses[0].scale), ([10.0, 2.0, 20.0], 0.8));
    assert_ne!(grasses[0].pick, grasses[1].pick, "each picks its own colours");
}

/// `inner` with the test package set's kinds, clutter among them.
fn with_objects(inner: Shared) -> Shared {
    std::sync::Arc::new(crate::objects::WithObjects {
        inner,
        catalogue: std::sync::Arc::new(crate::objects::Catalogue::read(&crate::testworld::assets()).unwrap()),
        grounds: Default::default(),
        yours: None,
        caves_as: Default::default(),
    })
}

/// The fixture World's ground, with the test package set's kinds.
fn test_world() -> Shared {
    with_objects(std::sync::Arc::new(crate::testworld::fixture_ground()))
}

#[test]
fn the_kinds_rules_name_grow_as_their_sets_objects() {
    let grown = make(&test_world(), (0, 0));
    let kinds: std::collections::BTreeSet<&str> = grown.iter().map(|c| &*c.kind).collect();
    assert!(kinds.contains("stock-objects:clutter/fern-1"), "{kinds:?}");
    assert!(
        kinds.iter().all(|k| k.starts_with("stock-objects:clutter/")),
        "{kinds:?}"
    );
    assert!(
        kinds.iter().filter(|k| k.contains("/fern-")).count() > 1,
        "fern grows as its variants"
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
    // The fixture World with a road across tile (0, 0), and its tunnel's mouth carved in tile (1, 0).
    let mut world = crate::testworld::fixture_with_mouth();
    let road = serde_json::json!({"kind": "road", "points": [[0, 100, 14], [512, 100, 14]], "bed": [1, 1]});
    crate::testworld::add_record(&mut world, "roads", "road0001", road);
    let (_dir, ground) = crate::testworld::ground_with(&mut world);
    let source = with_objects(std::sync::Arc::new(ground));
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
    // Nothing grows in the cells a cave mouth reaches.
    let east = make(&source, (1, 0));
    assert!(!east.is_empty(), "it grows round the mouth");
    let mouth = source
        .tile(1, 0)
        .unwrap()
        .mouth
        .expect("the tunnel's mouth is in tile (1, 0)");
    let cell = |c: &Clutter| (c.z / 8.0).floor() as usize * 64 + ((c.x - 512.0) / 8.0).floor() as usize;
    assert!(east.iter().all(|c| !mouth.cells.contains(&cell(c))));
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

/// The test world's ground over a cave 64 ft square at (100, -40, 100), its floor's theme growing
/// pebbles.
struct OverACave(wanderdelve_ground::Ground, wanderdelve_ground::CaveBake);

impl crate::ground::tiles::TileSource for OverACave {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        self.0.tile(tx, tz)
    }
    fn ground_height(&self, x: f64, z: f64) -> Option<f64> {
        crate::ground::tiles::TileSource::ground_height(&self.0, x, z)
    }
    fn cave_floors(
        &self,
        tile: (i64, i64),
        each: &mut dyn FnMut(&wanderdelve_ground::cave_themes::CaveTheme, &wanderdelve_ground::CaveBake),
    ) {
        if tile == (0, 0) {
            let mut theme = wanderdelve_ground::cave_themes::CaveTheme::plain(false);
            theme.clutter = vec![wanderdelve_ground::cave_themes::CaveClutter {
                kind: "stock-objects:clutter/pebble".into(),
                per: 0.5,
                patches: 0.0,
            }];
            each(&theme, &self.1);
        }
    }
}

#[test]
fn a_caves_floors_under_a_tile_grow_its_themes_clutter_with_the_grounds() {
    use wanderdelve_ground::baking::{Network, bake};
    use wanderdelve_source::caves::{Span, Voxels};
    let mut v = Voxels::empty([0, 0, 0], [100, -40, 100], [164, -24, 164]);
    let (w, _) = v.size();
    for k in 0..16 {
        for i in 0..16 {
            v.columns[k * w + i] = vec![Span {
                floor: 0,
                height: 3,
                open: false,
            }];
        }
    }
    let n = Network::of(&v);
    let cave = OverACave(
        crate::testworld::fixture_ground(),
        wanderdelve_ground::CaveBake::of(n.origin, bake(&n)),
    );
    let grown = make(&with_objects(std::sync::Arc::new(cave)), (0, 0));
    let under: Vec<_> = grown.iter().filter(|c| c.y < -30.0).collect();
    assert!(under.len() > 50, "{} on the cave's floor", under.len());
    assert!(under.iter().all(|c| c.kind.contains("/pebble-")));
    assert!(grown.len() > under.len() + 1000, "the ground's grows over it");
}

#[test]
fn nothing_grows_where_a_structure_stands() {
    let inside = |c: &&Clutter| (300.0..360.0).contains(&c.x) && (300.0..360.0).contains(&c.z);
    let bare = test_world();
    assert!(
        make(&bare, (0, 0)).iter().filter(inside).count() > 20,
        "it grows there with no house"
    );
    let housed = with_objects(std::sync::Arc::new(WithHouse(crate::testworld::fixture_ground())));
    let grown = make(&housed, (0, 0));
    assert_eq!(grown.iter().filter(inside).count(), 0);
    assert!(grown.len() > 1000, "it grows round the house");
}

#[test]
fn a_tiles_pieces_fade_in_from_when_its_first_drawn_and_not_again() {
    let piece = Piece::default();
    let slots = |n: usize| -> Slots { [("pebble".into(), vec![piece; n])].into_iter().collect() };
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

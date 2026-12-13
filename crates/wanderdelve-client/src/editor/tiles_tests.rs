use std::sync::Arc;

use wanderdelve_edit::terrain::Terrain;
use wanderdelve_render::ground::TileSource;
use wanderdelve_source::land::{Chunk, Ground};

use super::tiles::{MISSING, Tiles};

fn tiles() -> (Arc<Terrain>, Tiles) {
    let mut ground = Ground::default();
    ground.insert(0, 0, Chunk::flat(40));
    let terrain = Arc::new(Terrain::new(ground));
    (terrain.clone(), Tiles::of(terrain))
}

#[test]
fn its_tiles_are_the_terrains_heights_and_it_says_which_changed() {
    let (terrain, tiles) = tiles();
    terrain.edit(|g| {
        g.set_height(65, 1, 100);
        vec![(65, 1)]
    });
    let tile = tiles.tile(1, 0).unwrap();
    assert_eq!(tile.heights[66], 25.0);
    assert!(tile.paint.is_none() && tile.level.is_none() && tile.road.is_none());
    assert!(tiles.tile(8, 0).is_none());
    assert_eq!(tiles.changed(), [(1, 0)]);
    assert!(tiles.changed().is_empty());
    assert_eq!(
        tiles.objects_changed(),
        [(1, 0)],
        "heard apart, to draw what stands there again"
    );
    assert_eq!(tiles.ground_height(0.0, 0.0), Some(10.0));
}

#[test]
fn its_tiles_carry_the_terrains_still_water() {
    let (terrain, tiles) = tiles();
    terrain.edit(|g| {
        g.set_water(
            0,
            0,
            wanderdelve_source::grid::Water {
                kind: 2,
                level: 60,
                wet: 1,
            },
        );
        vec![(0, 0)]
    });
    let tile = tiles.tile(0, 0).unwrap();
    let level = tile.level.expect("water");
    assert_eq!((level[0], tile.kind[0]), (15.0, 1), "a lake at 15 ft");
    assert!(level[1].is_nan());
    assert!(tiles.tile(1, 0).unwrap().level.is_none());
}

#[test]
fn drawing_makes_its_tiles_ready() {
    let (_, tiles) = tiles();
    let loader = wanderdelve_render::ground::loader::Loader::new(Arc::new(tiles));
    loader.want(&[(0, 0), (9, 9)]);
    let began = std::time::Instant::now();
    let mut loaded = Vec::new();
    while loaded.len() < 2 {
        assert!(
            began.elapsed() < std::time::Duration::from_secs(5),
            "the tiles are read"
        );
        loaded.extend(std::iter::from_fn(|| loader.next()));
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(loaded[0].ready.is_some());
    assert!(loaded[1].ready.is_none());
}

#[test]
fn its_tiles_cells_are_the_terrains_biomes_drawn_again_when_they_change() {
    let (terrain, tiles) = tiles();
    terrain.edit(|g| {
        g.set_terrain(1, 0, 16);
        vec![(1, 0)]
    });
    tiles.changed();
    assert_eq!(tiles.tile(0, 0).unwrap().terrain[1], 0, "no biomes read yet");
    let biomes = wanderdelve_ground::Biomes::stock();
    tiles.set_biomes((*biomes).clone());
    let tile = tiles.tile(0, 0).unwrap();
    assert_eq!(tile.terrain[1], biomes.place(16));
    assert_eq!(tile.biomes.name(tile.terrain[1]), "forest");
    assert_eq!(tiles.changed().len(), 64, "every tile's drawn again");
}

#[test]
fn it_draws_whats_placed_once_it_knows_the_objects_standing_on_the_ground_and_missing_kinds_as_pink_boxes() {
    use wanderdelve_source::placements::{Placement, Placements};
    let mut ground = Ground::default();
    ground.insert(0, 0, Chunk::flat(40));
    let mut placed = Placements::default();
    let mut fir = Placement::new("fir", 600.0, 20.0);
    fir.turn = 90.0;
    fir.lift = 1.5;
    placed.add(fir).unwrap();
    placed.add(Placement::new("other:rock", 10.0, 10.0)).unwrap();
    let terrain = Arc::new(Terrain::with(ground, placed));
    let tiles = Tiles::of(terrain.clone());
    assert!(
        tiles.placed_objects(1, 0).is_empty(),
        "nothing to draw them from yet"
    );
    let mut catalogue = wanderdelve_render::objects::Catalogue::default();
    let fir = br##"{"palette": [{"color": "#204020"}], "pieces": []}"##;
    let fir = wanderdelve_render::objects::recipe::Recipe::parse(fir).unwrap();
    catalogue.recipes.insert("own:fir".into(), Arc::new(fir));
    tiles.set_objects(super::tiles::Drawn {
        catalogue: Arc::new(catalogue),
        objects: Arc::default(),
        slug: "own".into(),
    });
    let drawn = tiles.placed_objects(1, 0);
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].kind, "own:fir");
    assert_eq!(drawn[0].at, [600.0, 11.5, 20.0]);
    assert!((drawn[0].yaw - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
    assert!(tiles.object_recipe("own:fir").is_some());
    let rock = &tiles.placed_objects(0, 0)[0];
    assert_eq!(
        (rock.kind.as_str(), rock.height),
        (MISSING, 2.0),
        "no package has it"
    );
    let pink = tiles.object_recipe(MISSING).expect("a box");
    assert_eq!(
        (pink.palette[0].color.as_str(), pink.pieces[0].kind.as_str()),
        ("#ff40c0", "box")
    );
}

#[test]
fn ghosts_are_drawn_where_they_stand_and_heard_of_when_they_change() {
    use wanderdelve_source::placements::Placement;
    let (_, tiles) = tiles();
    tiles.set_objects(super::tiles::Drawn {
        catalogue: Arc::default(),
        objects: Arc::default(),
        slug: "own".into(),
    });
    assert!(!tiles.ghosts_changed() && tiles.ghost_objects().is_empty());
    let mut post = Placement::new("post", 30.0, 40.0);
    post.lift = 2.0;
    tiles.set_ghosts(vec![post.clone()]);
    assert!(tiles.ghosts_changed());
    assert!(!tiles.ghosts_changed(), "heard once");
    let ghosts = tiles.ghost_objects();
    assert_eq!(ghosts.len(), 1);
    assert_eq!(ghosts[0].at, [30.0, 12.0, 40.0]);
    assert!(tiles.placed_objects(0, 0).is_empty(), "shown, not placed");
    tiles.set_ghosts(vec![post]);
    assert!(!tiles.ghosts_changed(), "the same ghosts again");
    tiles.set_ghosts(Vec::new());
    assert!(tiles.ghosts_changed() && tiles.ghost_objects().is_empty());
}

#[test]
fn ghost_structures_are_heard_of_when_they_change() {
    use wanderdelve_render::ground::tiles::GhostStructure;
    let (_, tiles) = tiles();
    assert!(!tiles.ghost_structures_changed() && tiles.ghost_structures().is_empty());
    let plan = Arc::new(wanderdelve_ground::Structure::default());
    let hut = |x: f64, clash: bool| GhostStructure {
        placement: wanderdelve_ground::Placement {
            structure: "hut".into(),
            at: [x, 0.0, 40.0],
            ..Default::default()
        },
        plan: plan.clone(),
        clash,
    };
    tiles.set_ghost_structures(vec![hut(30.0, false)]);
    assert!(tiles.ghost_structures_changed());
    assert!(!tiles.ghost_structures_changed(), "heard once");
    tiles.set_ghost_structures(vec![hut(30.0, false)]);
    assert!(!tiles.ghost_structures_changed(), "the same again");
    tiles.set_ghost_structures(vec![hut(30.0, true)]);
    assert!(tiles.ghost_structures_changed(), "clashing now");
    tiles.set_ghost_structures(vec![hut(34.0, true)]);
    assert!(tiles.ghost_structures_changed(), "moved");
    assert_eq!(tiles.ghost_structures()[0].placement.at[0], 34.0);
    assert!(!tiles.ghosts_changed(), "the objects' ghosts are apart");
}

#[test]
fn ghost_slabs_are_heard_of_when_they_change() {
    use wanderdelve_render::ground::tiles::GhostSlab;
    let (_, tiles) = tiles();
    let floor = |x: f64, wrong: bool| GhostSlab {
        slab: wanderdelve_ground::Slab::read(serde_json::json!({
            "at": [x, 0, 0], "turn": [0, 0, 0], "thickness": 1, "surface": "stone",
            "outline": [[0, 0], [8, 0], [8, 8], [0, 8]]
        }))
        .unwrap(),
        wrong,
    };
    assert!(!tiles.ghost_slabs_changed());
    tiles.set_ghost_slabs(vec![floor(0.0, false)]);
    assert!(tiles.ghost_slabs_changed() && !tiles.ghost_slabs_changed());
    tiles.set_ghost_slabs(vec![floor(0.0, false)]);
    assert!(!tiles.ghost_slabs_changed(), "the same again");
    tiles.set_ghost_slabs(vec![floor(0.0, true)]);
    assert!(tiles.ghost_slabs_changed(), "wrong now");
    assert!(tiles.ghost_slabs()[0].wrong);
    assert!(!tiles.ghost_structures_changed(), "apart from the structures'");
}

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
    assert_eq!(tiles.far_changed(), [(1, 0)], "and to draw it from afar");
    assert!(tiles.far_changed().is_empty());
    let far = tiles.far_tiles();
    assert_eq!(far.len(), 64);
    assert!(far.contains(&(0, 0)) && far.contains(&(7, 7)));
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
    // Which is where a ship's hull keeps it out.
    assert_eq!(tiles.water_level(4.0, 4.0), Some(15.0));
    assert_eq!(tiles.water_level(12.0, 4.0), None);
    assert!(level[1].is_nan());
    assert!(tiles.tile(1, 0).unwrap().level.is_none());
}

#[test]
fn drawing_makes_its_tiles_ready() {
    let (_, tiles) = tiles();
    let loader = wanderdelve_render::ground::loader::Loader::new(Arc::new(tiles), None);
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
        grounds: Arc::default(),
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
    let plan = serde_json::json!({"id": "home", "floors": [
        {"id": "ground", "objects": [{"type": "fir", "at": [4, 0], "scale": 1}]}]});
    let stood = wanderdelve_ground::Placement {
        id: "here".into(),
        at: [700.0, 10.0, 20.0],
        tiles: vec![[1, 0]],
        ..Default::default()
    };
    tiles.objects_changed();
    terrain.set_structures(vec![(stood, Arc::new(serde_json::from_value(plan).unwrap()))]);
    let built = tiles.placed_objects(1, 0);
    assert_eq!((built.len(), built[1].kind.as_str()), (2, "own:fir"));
    assert_eq!(built[1].at, [704.0, 10.0, 20.0], "built into a structure");
    assert_eq!(tiles.objects_changed(), [(1, 0)], "and drawn as it's placed");
    let rock = &tiles.placed_objects(0, 0)[0];
    assert_eq!(
        (rock.kind.as_str(), rock.height),
        (MISSING, 2.0),
        "no package has it"
    );
    // Its own colours, words and night light show.
    assert!(drawn[0].looks.is_none() && drawn[0].night.is_none());
    let mut sign = Placement::new("fir", 700.0, 20.0);
    let own = serde_json::json!({"colors": ["#ff0000"], "texts": {"name": "Mill"}, "light": {"night": true}});
    sign.settings = own.as_object().cloned();
    tiles.set_ghosts(vec![sign]);
    let sign = tiles.ghost_objects().remove(0);
    let looks = sign.looks.unwrap();
    assert_eq!(
        (looks.colors[0].as_str(), looks.texts["name"].as_str()),
        ("#ff0000", "Mill")
    );
    assert_eq!(sign.night, Some(true));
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
        grounds: Arc::default(),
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

#[test]
#[ignore = "needs a GPU; run by hand to look the caves over"]
fn pictures_of_a_cave_as_its_carved() {
    use serde_json::json;
    use wanderdelve_render::{Camera, Gpu, Offscreen, Renderer};
    use wanderdelve_source::{Manifest, Package, land::Land};
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    for gz in 0..=512 {
        for gx in 101..=512 {
            land.ground
                .set_height(gx, gz, 40 + ((gx - 100) * 60).min(800) as i32);
        }
    }
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    let mut e = wanderdelve_edit::Editing::open(dir.path(), None).unwrap();
    let shots = crate::testing::pictures_dir();
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    let tiles = Arc::new(Tiles::of(e.terrain().clone()));
    renderer.ground = Some(tiles);
    let mut shot = |name: &str, at: [f32; 3], heading: f32, tilt: f32| {
        let camera = Camera {
            at: at.into(),
            heading,
            tilt,
            fov: 60.0,
            aspect: 1.5,
        };
        renderer.settle(&gpu, &camera);
        let picture = Offscreen::new(&gpu, 720, 480);
        renderer.draw(&gpu, &camera, &picture.view(), (720, 480));
        let image = picture.read(&gpu);
        image.save(shots.join(format!("editor-cave-{name}.png"))).unwrap();
    };
    shot("before", [700.0, 60.0, 900.0], 135.0, -8.0);
    let entrance = json!({"op": "caveEntrance", "net": "den", "id": "e1", "at": [812, 800], "yaw": 90,
        "width": 20, "length": 64, "slope": "down"});
    e.cave_op(&entrance).unwrap();
    shot("mouth", [700.0, 60.0, 900.0], 135.0, -8.0);
    let rough = json!({"op": "caveRoughOut", "net": "den", "seed": 5, "density": 0.4, "caverns": [
        {"id": "hall", "shape": "hall", "at": [1250, 0, 800], "size": [72, 40, 200]},
        {"id": "dome", "shape": "dome", "at": [1700, -20, 1100], "size": [160, 60, 160]},
        {"id": "big", "shape": "cathedral", "at": [2300, -40, 700], "size": [200, 80, 300]}],
        "connections": [{"from": "e1", "to": "hall"}, {"from": "hall", "to": "dome"},
        {"from": "dome", "to": "big", "style": "wide"}]});
    e.cave_op(&rough).unwrap();
    let cave = e.terrain().caves()[0].clone();
    let start = std::time::Instant::now();
    let corners: usize = cave.bake().meshes().map(|(_, t)| t.len()).sum();
    let baked = start.elapsed();
    let start = std::time::Instant::now();
    e.show_caves();
    println!(
        "baked {} triangles in {baked:?}, kept up with in {:?}",
        corners / 3,
        start.elapsed()
    );
    let start = std::time::Instant::now();
    let brush = json!({"op": "caveBrush", "net": "den", "work": "carve", "shape": "sphere", "at": [1700, 0, 1100], "radius": 12});
    e.cave_op(&brush).unwrap();
    println!("a touch of a brush took {:?}", start.elapsed());
    shot("inside", [1700.0, 0.0, 1060.0], 20.0, 0.0);
}

#[test]
fn whats_placed_stands_as_in_play_for_lamps_to_be_shaded_by() {
    use wanderdelve_source::placements::{Placement, Placements};
    let dir = tempfile::tempdir().unwrap();
    let objects = dir.path().join("own/assets/objects");
    std::fs::create_dir_all(&objects).unwrap();
    let write = |path: std::path::PathBuf, json: serde_json::Value| std::fs::write(path, json.to_string());
    let manifest =
        serde_json::json!({"slug": "own", "kind": "assets", "name": "Own", "version": "0.1.0", "format": 1});
    write(dir.path().join("own/package.json"), manifest).unwrap();
    let meta = serde_json::json!({"name": "Boulder", "file": "boulder.object.json"});
    write(objects.join("boulder.json"), meta).unwrap();
    let boulder = serde_json::json!({"footprint": {"circle": 4}, "height": 8, "size": [2, 3]});
    write(objects.join("boulder.object.json"), boulder).unwrap();
    let set = wanderdelve_source::PackageSet::in_folder(dir.path()).unwrap();

    let mut ground = Ground::default();
    ground.insert(0, 0, Chunk::flat(40));
    let terrain = Arc::new(Terrain::with(ground, Placements::default()));
    let tiles = Tiles::of(terrain.clone());
    assert!(tiles.tile_things(1, 0).is_empty(), "nothing to size them by yet");
    tiles.set_objects(super::tiles::Drawn {
        grounds: Arc::default(),
        catalogue: Arc::default(),
        objects: Arc::new(wanderdelve_edit::growing::Objects::read(&set).unwrap()),
        slug: "own".into(),
    });
    tiles.lights_changed();
    terrain.edit_all(|_, placed| {
        let mut boulder = Placement::new("boulder", 600.0, 20.0);
        boulder.scale = 1.5;
        placed.add(boulder).unwrap();
        vec![(75, 2)]
    });
    let things = tiles.tile_things(1, 0);
    assert_eq!(things.len(), 1);
    let boulder = &things[0];
    assert_eq!((boulder.x, boulder.z, boulder.bottom), (600.0, 20.0, 10.0));
    assert!((24.0..36.0).contains(&boulder.height), "{}", boulder.height);
    assert_eq!(
        tiles.lights_changed(),
        [(1, 0)],
        "and its shade's worked out again"
    );
    assert!(tiles.tile_things(0, 0).is_empty());

    // It's drawn just as it stands, on the lowest ground round it where it slopes.
    terrain.edit(|g| {
        g.set_height(76, 2, 80);
        g.set_height(74, 2, 0);
        vec![(76, 2), (74, 2)]
    });
    let (thing, drawn) = (&tiles.tile_things(1, 0)[0], &tiles.placed_objects(1, 0)[0]);
    assert!(thing.bottom < 9.0, "{}", thing.bottom);
    assert_eq!((drawn.at[1], drawn.scale), (thing.bottom, thing.scale));
}

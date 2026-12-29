//! A continent's ground read from a World package: its grid chunks' tiles, its slabs and placed
//! structures from its records, and its trees and objects from its placements.

use std::path::Path;
use std::sync::Arc;

use serde_json::{Map, Value, json};
use wanderdelve_ground::{EMPTY_FT, Ground};
use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::{Manifest, Package, PackageSet, Placement};
use wanderdelve_world::source::Source;

fn map(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => panic!("not an object"),
    }
}

fn cottage() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/structures.json");
    let file: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    file["structures"]["cottage"].clone()
}

/// A package whose Land `main` has chunks (0, 0) and (1, 0) at 10 ft, the cottage standing across
/// their edge, a slab and a placed crate with an id.
fn package(dir: &Path) -> Ground {
    let mut p = Package::new(Manifest::new("small", "Small"));
    p.records
        .insert("world", "settings", map(json!({"name": "Small"})))
        .unwrap();
    p.records
        .insert("structures", "stru0001", map(cottage()))
        .unwrap();
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    land.ground.insert(1, 0, Chunk::flat(40));
    let placed = json!({"id": "strc0001", "structure": "stru0001", "at": [4088, 10, 100], "turn": 0});
    land.records
        .insert("placed-structures", "strc0001", map(placed))
        .unwrap();
    let slab = json!({"id": "slab0001", "at": [200, 14, 200], "turn": [0, 0, 0],
        "outline": [[0, 0], [10, 0], [10, 10], [0, 10]], "thickness": 1});
    land.records.insert("slabs", "slab0001", map(slab)).unwrap();
    let road = json!({"id": "road0001", "kind": "trail", "points": [[0, 40, 6], [900, 40, 6]], "bed": [10]});
    land.records.insert("roads", "road0001", map(road)).unwrap();
    let mut crate_ = Placement::new("crate", 300.0, 300.0);
    crate_.id = Some("objx0001".into());
    crate_.settings = Some(map(json!({"id": "objx0001", "label": "Crate"})));
    land.placements.add(crate_).unwrap();
    land.placements.add(Placement::new("oak", 310.0, 300.0)).unwrap();
    p.lands.insert("main".into(), land);
    let path = dir.join("small");
    p.write(&path).unwrap();
    let set = Arc::new(PackageSet::open(&[path]).unwrap());
    Ground::of(Arc::new(Source::package(set, "small").unwrap()), "main")
}

#[test]
fn a_package_land_is_walked_as_plates_were() {
    let dir = tempfile::tempdir().unwrap();
    let g = package(dir.path());
    assert_eq!(g.at(50.0, 50.0).unwrap().ground, 10.0);
    assert_eq!(
        g.at(-50.0, 50.0).unwrap().ground,
        EMPTY_FT,
        "off its chunks is the sea"
    );
    // The cottage's floor, from either plate it reaches.
    assert_eq!(g.at(4108.0, 112.0).unwrap().footholds[0], 10.0);
    assert_eq!(
        g.plate_structures(0, 0).unwrap().len(),
        1,
        "it's anchored in plate 0, 0"
    );
    assert!(g.plate_structures(1, 0).unwrap().is_empty());
    assert_eq!(g.at(205.0, 205.0).unwrap().footholds, [14.0]);
    assert_eq!(g.plate_slabs(0, 0).unwrap().len(), 1);
    let objects = g.tile_objects();
    assert_eq!(objects.len(), 1);
    assert_eq!(objects[0].id, "objx0001");
    let tile = g.drawn_tile(0, 0).unwrap().unwrap();
    assert!(!tile.ways.expect("its trail").roads.is_empty());
    let road = tile.road.expect("road cells");
    assert_eq!(
        (road[5 * 64 + 30], road[20 * 64 + 30]),
        (2, 0),
        "the trail's cells"
    );
    assert!(g.drawn_tile(1, 0).unwrap().unwrap().road.is_some());
    assert!(g.drawn_tile(3, 3).unwrap().unwrap().road.is_none());
    // Its far ground, made from its chunks: one platter, both plates and all their tiles.
    let platters = g.platters().unwrap();
    assert_eq!(platters.len(), 1);
    let (at, platter) = &platters[0];
    assert_eq!(*at, (0, 0));
    assert_eq!((platter.tiles.len(), platter.plates.len()), (128, 2));
    let tile = &platter.tiles[&0];
    assert!(tile.heights.iter().all(|&h| h == 10.0));
    assert_eq!(tile.peak.as_ref().unwrap()[0], 10.0);
    assert!(tile.water.is_none() && tile.steep.is_none());
    assert!(platter.plates[&1].heights.iter().all(|&h| h == 10.0));
    assert!(g.platter(1, 0).unwrap().is_none());
}

/// A package whose Land `main`, its ground at 10 ft, has network `pit`: a room 60 ft square whose
/// floor is at -20 ft, and a shaft 12 ft square up through its middle, open to the sky, with entrance
/// `e1` at its top and a lantern in the room.
fn caves(dir: &Path) -> Ground {
    themed_caves(dir, None)
}

/// The pit, its network naming cave theme `theme`, and the package having a cave theme `ochre`.
fn themed_caves(dir: &Path, theme: Option<&str>) -> Ground {
    use wanderdelve_source::caves::{Cave, Span, Voxels};
    let mut p = Package::new(Manifest::new("pit", "Pit"));
    p.records
        .insert("world", "settings", map(json!({"name": "Pit"})))
        .unwrap();
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    let mut voxels = Voxels::empty([0, 0, 0], [1000, -20, 1000], [1100, 12, 1100]);
    let (w, _) = voxels.size();
    for k in 5..20 {
        for i in 5..20 {
            let shaft = (10..13).contains(&i) && (10..13).contains(&k);
            voxels.columns[k * w + i] = vec![Span {
                floor: 0,
                height: if shaft { 8 } else { 4 },
                open: shaft,
            }];
        }
    }
    let mut lantern = Placement::new("lantern", 1030.0, 1030.0);
    lantern.id = Some("objx0002".into());
    lantern.settings = Some(map(json!({"id": "objx0002", "label": "Lantern"})));
    land.caves
        .insert(
            "pit",
            Cave {
                decals: vec![wanderdelve_source::caves::Decal {
                    id: "seam1".into(),
                    mark: "seams".into(),
                    at: [1030.0, -18.0, 1040.0],
                    facing: [0.0, -1.0, 0.0],
                    up: [0.0, 0.0, 1.0],
                    size: [6.0, 4.0],
                    by_hand: true,
                }],
                voxels,
                objects: vec![lantern],
                regions: ["ochre", "nosuch"]
                    .map(|theme| wanderdelve_source::caves::Region {
                        id: format!("in-{theme}"),
                        theme: theme.into(),
                        sphere: Some(wanderdelve_source::caves::Sphere {
                            at: [1030.0, -10.0, 1030.0],
                            radius: 12.0,
                        }),
                        prism: None,
                    })
                    .into(),
            },
        )
        .unwrap();
    land.records
        .insert(
            "cave-networks",
            "pit",
            map(json!({"slug": "pit", "hewn": true, "box": [1000, -20, 1000, 1100, 12, 1100], "theme": theme})),
        )
        .unwrap();
    let entrance = json!({"id": "e1", "net": "pit", "mouth": [1046, 10, 1046], "yaw": 0, "width": 12});
    let mut record = entrance.clone();
    record["carved"] = entrance;
    land.records.insert("cave-entrances", "e1", map(record)).unwrap();
    p.lands.insert("main".into(), land);
    let ochre = json!({"rock": [150, 110, 60], "floor": [180, 140, 90], "grain": "smooth"});
    let ochre = wanderdelve_source::assets::Asset::new(
        Map::new(),
        "ochre.cave-theme.json",
        ochre.to_string().into_bytes(),
    );
    p.assets.insert("cave-themes", "ochre", ochre).unwrap();
    let path = dir.join("pit");
    p.write(&path).unwrap();
    let set = Arc::new(PackageSet::open(&[path]).unwrap());
    Ground::of(Arc::new(Source::package(set, "pit").unwrap()), "main")
}

#[test]
fn a_cave_network_is_drawn_in_the_theme_it_names_or_else_plain() {
    use wanderdelve_ground::cave_themes::CaveTheme;
    let dir = tempfile::tempdir().unwrap();
    let theme = |name: Option<&str>| {
        let dir = dir.path().join(name.unwrap_or("none").replace(':', "-"));
        themed_caves(&dir, name).cave_theme("pit")
    };
    let ochre = theme(Some("ochre"));
    assert_eq!((ochre.rock, ochre.grain_number()), ([150, 110, 60], 1));
    assert_eq!(theme(Some("pit:ochre")), ochre, "its own, by full name");
    assert_eq!(
        theme(Some("nosuch")),
        CaveTheme::plain(true),
        "one that isn't there"
    );
    assert_eq!(
        theme(None),
        CaveTheme::plain(true),
        "none named: plain, mined as it's hewn"
    );
}

#[test]
fn a_networks_regions_are_drawn_in_the_themes_they_name_those_not_there_left_out() {
    let dir = tempfile::tempdir().unwrap();
    let g = caves(dir.path());
    assert_eq!(g.cave_regions("pit").unwrap().len(), 2);
    let themed = g.cave_themed("pit");
    assert_eq!(themed.theme, g.cave_theme("pit"));
    assert_eq!(themed.regions.len(), 1, "nosuch isn't there");
    assert_eq!(themed.regions[0].region.id, "in-ochre");
    assert_eq!(themed.theme_at([1030.0, -10.0, 1030.0]).rock, [150, 110, 60]);
    assert_eq!(themed.theme_at([1080.0, -10.0, 1080.0]), &themed.theme);
}

#[test]
fn a_networks_decals_are_where_they_are_on_the_land() {
    let dir = tempfile::tempdir().unwrap();
    let g = caves(dir.path());
    let decals = g.cave_decals("pit").unwrap();
    assert_eq!(decals.len(), 1);
    assert_eq!(
        (decals[0].mark.as_str(), decals[0].at),
        ("seams", [1030.0, -18.0, 1040.0])
    );
    assert!(g.cave_decals("nosuch").unwrap().is_empty());
}

#[test]
fn a_package_land_bakes_its_caves_and_opens_their_mouths() {
    let dir = tempfile::tempdir().unwrap();
    let g = caves(dir.path());
    let boxes = g.cave_boxes().unwrap();
    assert_eq!(boxes.len(), 1);
    assert_eq!((boxes[0].slug.as_str(), boxes[0].hewn), ("pit", true));
    assert_eq!(boxes[0].bounds, Some([1000, -20, 1000, 1100, 12, 1100]));
    let entrances = g.cave_entrances().unwrap();
    assert_eq!((entrances.len(), entrances[0].id.as_str()), (1, "e1"));
    let bake = g.cave_bake_of("pit").unwrap().expect("baked as the ground loads");
    assert!(bake.meshes().any(|(_, indices)| !indices.is_empty()));
    assert!(g.cave_bake_of("nowhere").unwrap().is_none());
    // The room's floor, under the ground.
    let room = g.at(1030.0, 1030.0).unwrap();
    assert_eq!(room.ground, 10.0);
    assert!(
        room.floors.iter().any(|f| (f + 20.0).abs() < 0.01),
        "{:?}",
        room.floors
    );
    assert_eq!(g.cave_net(1030.0, -19.0, 1030.0).unwrap().as_deref(), Some("pit"));
    assert_eq!(g.cave_net(1030.0, 11.0, 1030.0).unwrap(), None);
    // The shaft opens a mouth in the ground.
    assert!(g.in_mouth(1046.0, 1046.0).unwrap());
    assert!(!g.in_mouth(1030.0, 1030.0).unwrap());
    let objects = g.tile_objects();
    assert_eq!(objects.len(), 1);
    assert_eq!((objects[0].id.as_str(), objects[0].x), ("objx0002", 1030.0));
}

/// An object asset whose definition keeps its size, as package objects do.
fn object(rect: [f64; 2], height: f64, see_through: bool) -> wanderdelve_source::assets::Asset {
    let def =
        json!({"pieces": [], "footprint": {"rect": rect}, "height": height, "blocksSight": !see_through});
    wanderdelve_source::assets::Asset {
        meta: map(json!({"name": "thing", "tags": ["anvil"]})),
        file: "thing.object.json".into(),
        bytes: serde_json::to_vec(&def).unwrap(),
        written: None,
    }
}

#[test]
fn a_package_worlds_object_kinds_are_found_where_their_ids_say() {
    let dir = tempfile::tempdir().unwrap();
    let mut stock = Package::new(Manifest::new("stock-objects", "Stock"));
    stock
        .assets
        .insert("objects", "b001", object([4.0, 2.0], 5.0, true))
        .unwrap();
    stock.write(&dir.path().join("stock-objects")).unwrap();
    let mut p = Package::new(Manifest::new("small", "Small"));
    p.records
        .insert("world", "settings", map(json!({"name": "Small"})))
        .unwrap();
    p.assets
        .insert("objects", "stool", object([2.0, 2.0], 2.0, false))
        .unwrap();
    p.lands.insert("main".into(), Land::new("main").unwrap());
    p.write(&dir.path().join("small")).unwrap();
    let set = PackageSet::open(&[dir.path().join("small"), dir.path().join("stock-objects")]).unwrap();
    let ground = Ground::of(Arc::new(Source::package(Arc::new(set), "small").unwrap()), "main");

    let key = |kind: &str| ground.object_key(kind);
    assert_eq!(key("stock-objects:b001").as_deref(), Some("stock-objects:b001"));
    assert_eq!(
        key("stool").as_deref(),
        Some("small:stool"),
        "a bare id is the World's own"
    );
    assert_eq!(key("b001"), None, "not the World's own");
    assert_eq!(key("built:b001"), None, "no package is built");
    assert_eq!(key("stock-objects:nope"), None);
    assert_eq!(key("stock-nope:b001"), None, "no such package");

    assert!(ground.kind_edge("stock-objects:b001", 1.0) > ground.kind_edge("stool", 1.0));
    assert!(ground.kind_edge("stool", 1.0) > 0.0);
    assert_eq!(ground.kind_edge("b001", 1.0), 0.0);
    assert!(ground.seen_through("stock-objects:b001").unwrap());
    assert!(!ground.seen_through("stool").unwrap());
    assert_eq!(
        ground.package_object_tags("stock-objects:b001"),
        Some(vec!["anvil".to_string()])
    );
    assert_eq!(ground.package_object_tags("b001"), None);
}

#[test]
fn a_package_worlds_quests_find_the_objects_they_name() {
    let dir = tempfile::tempdir().unwrap();
    let mut stock = Package::new(Manifest::new("stock-objects", "Stock"));
    stock
        .assets
        .insert("objects", "b001", object([4.0, 2.0], 5.0, true))
        .unwrap();
    stock.write(&dir.path().join("stock-objects")).unwrap();
    let mut p = Package::new(Manifest::new("small", "Small"));
    p.records
        .insert(
            "world",
            "settings",
            map(
                json!({"name": "Small", "continents": [{"key": "main", "name": "Main"}],
            "itemCollections": {"mine": "items/mine.json"}}),
            ),
        )
        .unwrap();
    p.assets
        .insert("objects", "stool", object([2.0, 2.0], 2.0, false))
        .unwrap();
    let kit = json!({"id": "kit00001", "name": "Kit",
        "makes": {"item": "kit00001", "uses": [], "near": "stock-objects:b001"}});
    p.records.insert("items", "mine/kit00001", map(kit)).unwrap();
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    let quest = json!({"id": "sit00001", "name": "Sit", "giver": "hols",
    "objectPools": [{"id": "seats", "type": "stool", "show": 1, "spots": [{"at": [900, 900]}]}],
    "objectives": [
        {"id": "a", "use": "kind:stock-objects:b001", "count": 1, "text": "Touch a crate"},
        {"id": "b", "bring": "pelt0001", "count": 1, "drops": [{"objectKind": "small:stool", "chance": 1}]}
    ]});
    land.records.insert("quests", "sit00001", map(quest)).unwrap();
    let mut placed = Placement::new("stock-objects:b001", 100.0, 100.0);
    placed.by_hand = true;
    land.placements.add(placed).unwrap();
    let mut placed = Placement::new("stool", 200.0, 100.0);
    placed.by_hand = true;
    land.placements.add(placed).unwrap();
    let mut placed = Placement::new("zzzz", 300.0, 100.0);
    placed.by_hand = true;
    land.placements.add(placed).unwrap();
    p.lands.insert("main".into(), land);
    p.write(&dir.path().join("small")).unwrap();
    let set =
        Arc::new(PackageSet::open(&[dir.path().join("small"), dir.path().join("stock-objects")]).unwrap());

    let world = wanderdelve_world::World::read_package(set.clone(), "small").unwrap();
    let q = &world.quests.by_id["sit00001"];
    assert_eq!(q.objectives[0].r#use, "kind:stock-objects:b001");
    assert_eq!(q.objectives[1].drops[0].object_kind, "small:stool");
    assert_eq!(q.object_pools[0].r#type, "small:stool");
    let kit = world.items.items.values().find(|i| i.name == "Kit").unwrap();
    assert_eq!(kit.makes.as_ref().unwrap().near, "stock-objects:b001");

    let ground = Ground::of(Arc::new(Source::package(set, "small").unwrap()), "main");
    let grounds = std::collections::BTreeMap::from([("main".to_string(), &ground)]);
    let found = wanderdelve_ground::questobjects::read_quest_objects(&world, &grounds);
    let mut types: Vec<&str> = found["main"].iter().map(|o| o.r#type.as_str()).collect();
    types.sort();
    assert_eq!(
        types,
        ["small:stool", "small:stool", "stock-objects:b001"],
        "the pool's and both placed"
    );
}

/// An asset whose file keeps `body` as JSON.
fn json_asset(id: &str, ext: &str, body: Value) -> wanderdelve_source::assets::Asset {
    wanderdelve_source::assets::Asset {
        meta: map(json!({"name": id})),
        file: format!("{id}{ext}"),
        bytes: serde_json::to_vec(&body).unwrap(),
        written: None,
    }
}

#[test]
fn a_package_worlds_structures_wear_the_themes_and_hulls_in_its_set() {
    let dir = tempfile::tempdir().unwrap();
    let mut looks = Package::new(Manifest::new("stock-objects", "Stock"));
    let keep = json!({"id": "keep", "door": "arch", "thickness": {"wall": 3, "floor": 1.5, "roof": 2}});
    looks
        .assets
        .insert("themes", "keep", json_asset("keep", ".theme.json", keep))
        .unwrap();
    let arch = json!({"id": "arch", "frame": "square", "head": "round"});
    looks
        .assets
        .insert("openings", "arch", json_asset("arch", ".opening.json", arch))
        .unwrap();
    let hull = json!({"id": "punt", "scale": [1, 1], "thickness": 0.7,
        "stations": [{"x": -4, "points": [[0, 1], [2, 2]]}, {"x": 4, "points": [[0, 1], [2, 2]]}]});
    looks
        .assets
        .insert("hulls", "punt", json_asset("punt", ".hull.json", hull))
        .unwrap();
    looks.write(&dir.path().join("stock-objects")).unwrap();

    let mut p = Package::new(Manifest::new("small", "Small"));
    p.records
        .insert("world", "settings", map(json!({"name": "Small"})))
        .unwrap();
    let mut keep_house = cottage();
    keep_house["theme"] = json!("stock-objects:keep");
    keep_house["kind"] = json!("ship");
    keep_house["hull"] = json!({"shape": "stock-objects:punt"});
    p.records
        .insert("structures", "stru0001", map(keep_house))
        .unwrap();
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    let placed = json!({"id": "strc0001", "structure": "stru0001", "at": [100, 10, 100], "turn": 0});
    land.records
        .insert("placed-structures", "strc0001", map(placed))
        .unwrap();
    p.lands.insert("main".into(), land);
    p.write(&dir.path().join("small")).unwrap();
    let set = PackageSet::open(&[dir.path().join("small"), dir.path().join("stock-objects")]).unwrap();
    let ground = Ground::of(Arc::new(Source::package(Arc::new(set), "small").unwrap()), "main");

    let placed = ground.plate_structures(0, 0).unwrap();
    let s = &placed[0].1;
    let looks = s.looks.expect("a World's structure has its looks");
    assert!(looks.themes.contains_key("stock-objects:keep"));
    assert!(looks.openings.contains_key("stock-objects:arch"));
    assert_eq!(s.floor_thickness(&Default::default()), 1.5);
    let bare = wanderdelve_ground::StructureWall::default();
    assert_eq!(s.wall_thickness(&bare), 3.0);
    assert_eq!(s.roof_thickness(&Default::default()), 2.0);
    let hull = s.hull.as_ref().unwrap();
    assert_eq!(wanderdelve_ground::hull_thickness(hull), 0.7);
    assert!(!wanderdelve_ground::hull_facets(hull).is_empty());
    // Over the ship's hull the water's kept out; off it, it isn't.
    let over = ground.at(100.0, 100.0).unwrap();
    assert_eq!(over.hulls.len(), 1, "{:?}", over.hulls);
    assert!(over.hulls[0] < 12.0);
    assert!(ground.at(300.0, 300.0).unwrap().hulls.is_empty());

    let mut stock = s.as_ref().clone();
    stock.looks = None;
    assert_eq!(
        stock.roof_thickness(&Default::default()),
        1.0,
        "plain, without looks"
    );
}

/// A set of a biomes package and a World whose Land `main` lists its biomes in `biomes.json`.
fn biome_set(dir: &Path) -> Arc<PackageSet> {
    let mut biomes = Package::new(Manifest::new("lush", "Lush"));
    let meadow = json!({"tags": ["grassy"], "ground": {"flat": {"look": "grass"}},
        "subBiomes": [{"id": 1, "name": "stones", "groundAs": "crag"}]});
    let crag = json!({"tags": ["rocky"], "ground": {"flat": {"look": "rock"}}});
    for (id, definition) in [("meadow", meadow), ("crag", crag)] {
        biomes
            .assets
            .insert("biomes", id, json_asset(id, ".biome.json", definition))
            .unwrap();
    }
    biomes.write(&dir.join("lush")).unwrap();
    let mut world = Package::new(Manifest::new("small", "Small"));
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    // Its first cell meadow's stones, its second at a place nothing's at, the rest meadow's own.
    land.ground.set_terrain(0, 0, 1);
    land.ground.set_terrain(1, 0, 2 * 16);
    world.lands.insert("main".into(), land);
    world.write(&dir.join("small")).unwrap();
    let palette = json!({"biomes": ["lush:meadow", "lush:gone", null]});
    std::fs::write(dir.join("small/lands/main/biomes.json"), palette.to_string()).unwrap();
    Arc::new(PackageSet::open(&[dir.join("lush"), dir.join("small")]).unwrap())
}

#[test]
fn a_package_lands_cells_are_the_biomes_it_lists_from_its_set() {
    use wanderdelve_ground::CELL_FT;
    let dir = tempfile::tempdir().unwrap();
    let set = biome_set(dir.path());
    let g = Ground::of(Arc::new(Source::package(set, "small").unwrap()), "main");
    let biomes = g.biomes();
    let names: Vec<_> = biomes
        .biomes
        .iter()
        .map(|b| (b.number, b.name.as_str()))
        .collect();
    assert_eq!(names, [(0, "meadow"), (3, "crag")], "crag is in, borrowed from");
    let stones = &biomes.biomes[0].definition["subBiomes"][0];
    assert_eq!(stones["groundAs"], 3, "borrowed by its number in the table");
    assert_eq!(
        g.biome_at(1.0, 1.0).unwrap(),
        Some(("meadow".into(), vec!["grassy".into()]))
    );
    let tile = g.drawn_tile(0, 0).unwrap().unwrap();
    assert_eq!(biomes.name(tile.terrain[0]), "meadow/stones");
    assert_eq!(
        biomes.name(tile.terrain[1]),
        "meadow",
        "a place nothing's at is the first biome"
    );
    assert_eq!(g.biome_at(CELL_FT * 2.5, 1.0).unwrap().unwrap().0, "meadow");
}

#[test]
fn a_sets_biomes_are_named_by_package_and_borrow_by_full_name() {
    let dir = tempfile::tempdir().unwrap();
    let set = biome_set(dir.path());
    let all = wanderdelve_ground::biome_assets::biome_assets(&set).unwrap();
    let names: Vec<_> = all.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["lush:crag", "lush:meadow"]);
    assert_eq!(all[1].definition["subBiomes"][0]["groundAs"], "lush:crag");
}

#[test]
fn a_land_of_another_package_is_read_from_that_package() {
    let dir = tempfile::tempdir().unwrap();
    let mut isles = Package::new(Manifest::new("isles", "Isles"));
    let mut main = Land::new("main").unwrap();
    main.ground.insert(0, 0, Chunk::flat(48));
    isles.lands.insert("main".into(), main);
    let isles_path = dir.path().join("isles");
    isles.write(&isles_path).unwrap();
    let mut manifest = Manifest::new("small", "Small");
    manifest
        .dependencies
        .push(wanderdelve_source::manifest::Dependency {
            slug: "isles".into(),
            version: Some("0.1".parse().unwrap()),
            hash: None,
        });
    let mut world = Package::new(manifest);
    world
        .records
        .insert("world", "settings", map(json!({"name": "Small"})))
        .unwrap();
    let mut main = Land::new("main").unwrap();
    main.ground.insert(0, 0, Chunk::flat(40));
    world.lands.insert("main".into(), main);
    let world_path = dir.path().join("small");
    world.write(&world_path).unwrap();
    let set = Arc::new(PackageSet::open(&[world_path, isles_path]).unwrap());
    let source = Arc::new(Source::package(set, "small").unwrap());
    let theirs = Ground::of(source.clone(), "isles:main");
    assert_eq!(theirs.at(50.0, 50.0).unwrap().ground, 12.0);
    assert_eq!(theirs.platters().unwrap().len(), 1);
    let own = Ground::of(source, "main");
    assert_eq!(own.at(50.0, 50.0).unwrap().ground, 10.0);
}

#[test]
fn a_land_package_places_its_own_structures() {
    let dir = tempfile::tempdir().unwrap();
    let mut isles = Package::new(Manifest::new("isles", "Isles"));
    isles
        .records
        .insert("structures", "stru0001", map(cottage()))
        .unwrap();
    let mut main = Land::new("main").unwrap();
    main.ground.insert(0, 0, Chunk::flat(40));
    let placed = json!({"id": "strc0001", "structure": "stru0001", "at": [100, 10, 100], "turn": 0});
    main.records
        .insert("placed-structures", "strc0001", map(placed))
        .unwrap();
    isles.lands.insert("main".into(), main);
    let isles_path = dir.path().join("isles");
    isles.write(&isles_path).unwrap();
    let mut manifest = Manifest::new("small", "Small");
    manifest
        .dependencies
        .push(wanderdelve_source::manifest::Dependency {
            slug: "isles".into(),
            version: Some("0.1".parse().unwrap()),
            hash: None,
        });
    let mut world = Package::new(manifest);
    world
        .records
        .insert("world", "settings", map(json!({"name": "Small"})))
        .unwrap();
    let world_path = dir.path().join("small");
    world.write(&world_path).unwrap();
    let set = Arc::new(PackageSet::open(&[world_path, isles_path]).unwrap());
    let g = Ground::of(Arc::new(Source::package(set, "small").unwrap()), "isles:main");
    let structures = g.plate_structures(0, 0).unwrap();
    assert_eq!(structures.len(), 1);
    assert_eq!(structures[0].0.structure, "isles:stru0001");
    assert_eq!(g.at(120.0, 112.0).unwrap().footholds[0], 10.0);
}

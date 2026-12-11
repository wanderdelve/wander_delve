//! Grounds of old-format world files store the biomes numbered among the packages a program says
//! it has, stand the objects those packages define, and dress structures in their looks, and none
//! before. Its own test binary, as what it sets is the whole program's.

use std::sync::Arc;

use serde_json::{Map, Value, json};
use wanderdelve_ground::Ground;
use wanderdelve_ground::world_files::use_packages;
use wanderdelve_source::{Kind, Manifest, Package, PackageSet};
use wanderdelve_world::files::Files;

/// A Ground over a world in world files holding one structure, a stone hut with a hull, placed.
fn hut_ground(dir: &std::path::Path) -> Ground {
    let hut = json!({"id": "hut00001", "theme": "stone", "hull": {"shape": "skiff"},
        "floors": [{"id": "g", "y": 0, "height": 10, "areas": [[[0, 0], [10, 0], [10, 10], [0, 10]]]}]});
    let placement = json!({"id": "strc0001", "structure": "hut00001", "at": [100, 10, 100], "turn": 0, "tiles": [[0, 0]]});
    for (name, body) in [
        (
            "world.json",
            json!({"version": 2, "continents": [{"key": "main"}]}),
        ),
        ("structures/hut00001.json", hut),
        (
            "places/continents/main/placed/0_0.json",
            json!({"version": 2, "structures": [placement]}),
        ),
    ] {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body.to_string()).unwrap();
    }
    Ground::new(Arc::new(Files::open(dir).unwrap()), "main")
}

/// A package of looks: a stone theme whose walls are `wall` ft thick, a skiff hull, and a cave
/// theme, dun, whose rock is `wall` red.
fn looks_package(slug: &str, wall: f64) -> Package {
    let mut p = Package::new(Manifest::new(slug, Kind::Assets, slug));
    let asset = |file: &str, v: Value| {
        wanderdelve_source::assets::Asset::new(Map::new(), file, serde_json::to_vec(&v).unwrap())
    };
    let theme = json!({"id": "stone", "thickness": {"wall": wall, "floor": 1, "roof": 1}});
    p.assets
        .insert("themes", "stone", asset("stone.theme.json", theme))
        .unwrap();
    let hull = json!({"id": "skiff", "scale": [1, 1], "thickness": 0.5, "stations": []});
    p.assets
        .insert("hulls", "skiff", asset("skiff.hull.json", hull))
        .unwrap();
    let dun = json!({"rock": [wall as u8, 0, 0], "floor": [0, 0, 0], "grain": "mined"});
    p.assets
        .insert("cave-themes", "dun", asset("dun.cave-theme.json", dun))
        .unwrap();
    p
}

fn world_ground() -> Ground {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/world");
    Ground::new(Arc::new(Files::open(std::path::Path::new(path)).unwrap()), "main")
}

#[test]
fn world_files_store_the_biomes_numbered_among_the_packages_given() {
    assert!(
        world_ground().biomes().biomes.is_empty(),
        "none till a program says"
    );
    assert_eq!(
        world_ground().kind_edge("built:lamp", 1.0),
        0.0,
        "no objects either"
    );
    let world = tempfile::tempdir().unwrap();
    let huts = hut_ground(world.path()).plate_structures(0, 0).unwrap();
    assert!(huts[0].1.looks.is_none(), "nor looks");
    let dir = tempfile::tempdir().unwrap();
    looks_package("b-looks", 5.0)
        .write(&dir.path().join("b-looks"))
        .unwrap();
    looks_package("a-looks", 3.0)
        .write(&dir.path().join("a-looks"))
        .unwrap();
    let mut p = Package::new(Manifest::new("lush", Kind::Assets, "Lush"));
    let meta: Map<String, Value> = json!({"name": "meadow", "number": 0})
        .as_object()
        .cloned()
        .unwrap();
    let asset = wanderdelve_source::assets::Asset::new(
        meta,
        "meadow.biome.json",
        br#"{"tags": ["grassy"]}"#.to_vec(),
    );
    p.assets.insert("biomes", "meadow", asset).unwrap();
    let lamp = json!({"pieces": [], "footprint": {"rect": [3, 3]}, "height": 7, "blocksSight": false});
    let lamp = wanderdelve_source::assets::Asset::new(
        json!({"name": "lamp"}).as_object().cloned().unwrap(),
        "lamp.object.json",
        serde_json::to_vec(&lamp).unwrap(),
    );
    p.assets.insert("objects", "lamp", lamp).unwrap();
    p.write(&dir.path().join("lush")).unwrap();
    use_packages(&PackageSet::in_folder(dir.path()).unwrap());
    let g = world_ground();
    assert_eq!(g.biomes().biomes[0].name, "meadow");
    let tags = g.biome_at(100.0, 100.0).unwrap().map(|(_, tags)| tags);
    assert_eq!(
        tags,
        Some(vec!["grassy".to_string()]),
        "plains' number, 0, is the meadow"
    );
    // A placement's built:<id> is the packages' object of that id.
    assert!(g.kind_edge("built:lamp", 1.0) > 0.0);
    assert!(g.seen_through("built:lamp").unwrap());
    assert_eq!(g.kind_edge("built:nothing", 1.0), 0.0);
    // A structure's bare theme and hull are the first package's, by slug, that has them.
    let world = tempfile::tempdir().unwrap();
    let huts = hut_ground(world.path()).plate_structures(0, 0).unwrap();
    let hut = &huts[0].1;
    assert_eq!(hut.looks.unwrap().themes["stone"]["thickness"]["wall"], 3.0);
    assert_eq!(
        hut.looks.unwrap().themes["b-looks:stone"]["thickness"]["wall"],
        5.0
    );
    assert_eq!(
        wanderdelve_ground::hull_thickness(hut.hull.as_ref().unwrap()),
        0.5
    );
    // So are a cave network's.
    use wanderdelve_ground::cave_themes::find;
    let set = PackageSet::in_folder(dir.path()).unwrap();
    assert_eq!(find(&set, None, "dun").unwrap().unwrap().rock, [3, 0, 0]);
    assert_eq!(find(&set, None, "b-looks:dun").unwrap().unwrap().rock, [5, 0, 0]);
    assert_eq!(find(&set, None, "nosuch").unwrap(), None);
}

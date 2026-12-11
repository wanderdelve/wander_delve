//! Grounds of old-format world files store the biomes numbered among the packages a program says
//! it has, and stand the objects those packages define, and none before. Its own test binary, as
//! what it sets is the whole program's.

use std::sync::Arc;

use serde_json::{Map, Value, json};
use wanderdelve_ground::Ground;
use wanderdelve_ground::world_files::use_packages;
use wanderdelve_source::{Kind, Manifest, Package, PackageSet};
use wanderdelve_world::files::Files;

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
    let dir = tempfile::tempdir().unwrap();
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
}

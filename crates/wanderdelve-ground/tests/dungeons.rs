//! A dungeon's ground: an instanced Land's own, walled in by its boundary.

use std::sync::Arc;

use serde_json::{Map, Value, json};
use tempfile::TempDir;
use wanderdelve_ground::Ground;
use wanderdelve_source::{Land, Placement, testing};
use wanderdelve_world::World;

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

/// A World whose main Land and instanced Land cellar each have flat ground and a cottage at x 100,
/// and main a crate at 600: main's ground and the cellar's.
fn grounds() -> (TempDir, Ground, Ground) {
    let mut world = testing::bare();
    world
        .records
        .insert("structures", "stru0001", map(cottage()))
        .unwrap();
    testing::own_kind(
        &mut world,
        "crate",
        json!({"footprint": {"circle": 2}, "height": 4}),
    );
    let cottage_at =
        |id: &str, x: i64| map(json!({"id": id, "structure": "stru0001", "at": [x, 10, 100], "turn": 0}));
    let land = world.lands.get_mut("main").unwrap();
    land.ground.insert(0, 0, wanderdelve_source::Chunk::flat(40));
    land.records
        .insert("placed-structures", "inn00001", cottage_at("inn00001", 100))
        .unwrap();
    let mut chest = Placement::new("crate", 600.0, 600.0);
    chest.by_hand = true;
    land.placements.add(chest).unwrap();
    let mut cellar = Land::new("cellar").unwrap();
    cellar.ground.insert(0, 0, wanderdelve_source::Chunk::flat(40));
    cellar.settings = map(
        json!({"name": "Cellar", "instanced": {"levels": [10, 12], "players": 1,
        "boundary": [[0, 0], [400, 0], [400, 400], [0, 400]]}}),
    );
    cellar
        .records
        .insert("placed-structures", "cell0001", cottage_at("cell0001", 100))
        .unwrap();
    world.lands.insert("cellar".into(), cellar);
    let (dir, _, set) = testing::set_with(&mut world);
    let world = World::read_package(set, "bare").unwrap();
    let inside = Ground::of_dungeon(world.source.clone(), &world.dungeons["cellar"]).unwrap();
    (dir, Ground::of(Arc::clone(&world.source), "main"), inside)
}

#[test]
fn a_copys_key_gives_its_dungeons_ground_and_a_continents_its_own() {
    let (_dir, land, _) = grounds();
    let source = land.source().clone();
    let dungeons = wanderdelve_world::dungeons::dungeons_in(&source);
    let ids = |key: &str| -> Vec<String> {
        let ground = Ground::of_place(source.clone(), &dungeons, key);
        let placed = ground.plate_structures(0, 0).unwrap();
        placed.into_iter().map(|(p, _)| p.id).collect()
    };
    assert_eq!(ids("cellar~1800000000000"), ["cell0001"]);
    assert_eq!(ids("main"), ["inn00001"]);
}

#[test]
fn a_lands_ground_can_take_placements_in_place_of_those_saved() {
    let (_dir, land, _) = grounds();
    let crates = |g: &Ground| {
        g.tile_objects()
            .into_iter()
            .filter(|p| p.kind.ends_with("crate"))
            .count()
    };
    assert_eq!(crates(&land), 1, "the one saved");
    let mut placed = wanderdelve_source::placements::Placements::default();
    for x in [300.0, 320.0] {
        let mut more = Placement::new("crate", x, 300.0);
        more.by_hand = true;
        placed.add(more).unwrap();
    }
    let edited = Ground::of_placed(land.source().clone(), "main", placed);
    assert_eq!(crates(&edited), 2, "those given, and not the one saved");
}

/// An instanced Land whose boundary is the square from (50, 50) to (250, 250), on flat ground.
#[test]
fn nobody_walks_out_of_an_instanced_lands_boundary() {
    use wanderdelve_ground::BOUNDARY_EDGE;
    let mut world = testing::fen_world();
    let fen = world.lands.get_mut(testing::FEN).unwrap();
    fen.settings["instanced"]["boundary"] = json!([[50, 50], [250, 50], [250, 250], [50, 250]]);
    let (_dir, _, set) = testing::set_with(&mut world);
    let world = World::read_package(set, &world.manifest.slug).unwrap();
    let walled = Ground::of_dungeon(world.source.clone(), &world.dungeons[testing::FEN]).unwrap();
    let (inside, outside) = ([240.0, 20.0, 100.0], [260.0, 20.0, 100.0]);
    assert_eq!(
        walled.enters(inside, outside).unwrap().as_deref(),
        Some(BOUNDARY_EDGE)
    );
    assert!(!walled.passes(inside, outside).unwrap());
    assert_eq!(walled.enters(outside, inside).unwrap(), None, "back in");
    assert!(walled.passes([100.0, 20.0, 100.0], inside).unwrap());
    assert_eq!(walled.boundary().unwrap().points.len(), 4);
}

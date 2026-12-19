//! A dungeon's ground: its Land's outside, with the dungeon's own structures and objects, and no way
//! out of them on foot.

use std::sync::Arc;

use serde_json::{Map, Value, json};
use tempfile::TempDir;
use wanderdelve_ground::{DUNGEON_EDGE, Ground};
use wanderdelve_source::{Dungeon, Placement, testing};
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

/// A World whose main Land has flat ground, a cottage at x 100 and another at x 300, and a dungeon
/// with a cottage of its own in place of the first: the Land's ground and the dungeon's.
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
    for (id, x) in [("inn00001", 100), ("barn0001", 300)] {
        land.records
            .insert("placed-structures", id, cottage_at(id, x))
            .unwrap();
    }
    let mut chest = Placement::new("crate", 600.0, 600.0);
    chest.by_hand = true;
    land.placements.add(chest).unwrap();
    let mut dungeon = Dungeon::new("cellar").unwrap();
    dungeon.settings = map(json!({"name": "Cellar", "land": "main", "replaces": ["inn00001"],
        "levels": [10, 12], "players": 1, "ways": []}));
    dungeon
        .records
        .insert("placed-structures", "cell0001", cottage_at("cell0001", 100))
        .unwrap();
    let mut own = Placement::new("crate", 700.0, 700.0);
    own.by_hand = true;
    dungeon.placements.add(own).unwrap();
    world.dungeons.insert("cellar".into(), dungeon);
    let (dir, _, set) = testing::set_with(&mut world);
    let world = World::read_package(set, "bare").unwrap();
    let inside = Ground::of_dungeon(world.source.clone(), &world.dungeons["cellar"]).unwrap();
    (dir, Ground::of(Arc::clone(&world.source), "main"), inside)
}

#[test]
fn a_dungeon_stands_on_its_lands_ground_with_its_own_structures_in_place_of_some() {
    let (_dir, land, dungeon) = grounds();
    for g in [&land, &dungeon] {
        assert_eq!(g.height_at(1000.0, 1000.0).unwrap(), Some(10.0));
    }
    let ids = |g: &Ground| {
        let mut ids: Vec<String> = g
            .plate_structures(0, 0)
            .unwrap()
            .into_iter()
            .map(|(p, _)| p.id)
            .collect();
        ids.sort();
        ids
    };
    assert_eq!(ids(&land), ["barn0001", "inn00001"]);
    assert_eq!(ids(&dungeon), ["barn0001", "cell0001"]);
    // The Land's objects are there to see and walk into, and so are its own; the Land has only its own.
    let into = |g: &Ground, x: f64| g.enters([x - 6.0, 10.0, x], [x + 6.0, 10.0, x]).unwrap();
    assert!(into(&dungeon, 600.0).is_some() && into(&dungeon, 700.0).is_some());
    assert!(into(&land, 600.0).is_some() && into(&land, 700.0).is_none());
}

/// The cottage's doorway is in its wall at z 124, as `structures.rs` walks it.
#[test]
fn nobody_walks_out_of_a_dungeons_structures_but_they_see_out() {
    let (_dir, land, dungeon) = grounds();
    let (inside, outside) = ([116.0, 10.0, 120.0], [116.0, 10.0, 128.0]);
    assert_eq!(land.enters(inside, outside).unwrap(), None, "the Land's is open");
    assert!(dungeon.enters(inside, outside).unwrap().is_some());
    assert!(dungeon.enters(outside, inside).unwrap().is_some(), "nor in");
    for g in [&land, &dungeon] {
        assert!(g.sees(inside, outside).unwrap(), "sight goes through the doorway");
    }
    // Past its walls by any other way, such as over its roof.
    let (over, off) = ([116.0, 60.0, 112.0], [116.0, 60.0, 140.0]);
    assert_eq!(land.enters(over, off).unwrap(), None);
    assert_eq!(dungeon.enters(over, off).unwrap().as_deref(), Some(DUNGEON_EDGE));
    // The Land's other cottage isn't the dungeon's, so it's as it was.
    assert_eq!(
        dungeon
            .enters([316.0, 10.0, 120.0], [316.0, 10.0, 128.0])
            .unwrap(),
        None
    );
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
    let inside = Ground::of_dungeon(source.clone(), &dungeons["cellar"]).unwrap();
    let placed = inside.plate_structures(0, 0).unwrap();
    let own: Vec<String> = placed.into_iter().map(|(p, _)| p.id).collect();
    assert_eq!(ids("cellar~1800000000000"), own);
    assert_ne!(ids("main"), own);
}

//! A dungeon's ground: its own structures and objects and nothing else, with no way out of them on
//! foot.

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

/// A World whose main Land has flat ground, a cottage at x 100 and a crate at 600, and a dungeon with
/// a cottage of its own at x 100 and a crate on its floor: the Land's ground and the dungeon's.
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
    let mut dungeon = Dungeon::new("cellar").unwrap();
    dungeon.settings = map(json!({"name": "Cellar", "levels": [10, 12], "players": 1}));
    dungeon
        .records
        .insert("placed-structures", "cell0001", cottage_at("cell0001", 100))
        .unwrap();
    let mut own = Placement::new("crate", 108.0, 108.0);
    own.at = vec![108.0, 10.0, 108.0];
    own.by_hand = true;
    dungeon.placements.add(own).unwrap();
    world.dungeons.insert("cellar".into(), dungeon);
    let (dir, _, set) = testing::set_with(&mut world);
    let world = World::read_package(set, "bare").unwrap();
    let inside = Ground::of_dungeon(world.source.clone(), &world.dungeons["cellar"]).unwrap();
    (dir, Ground::of(Arc::clone(&world.source), "main"), inside)
}

#[test]
fn a_dungeon_is_its_own_structures_and_objects_with_no_ground_water_or_sky() {
    let (_dir, land, dungeon) = grounds();
    assert!(land.has_outside() && !dungeon.has_outside());
    // Out past the Land's ground is the sea, and a dungeon has neither.
    assert_eq!(land.height_at(1000.0, 1000.0).unwrap(), Some(10.0));
    assert!(land.water_at(-1000.0, -1000.0).unwrap().is_some());
    for (x, z) in [(1000.0, 1000.0), (-1000.0, -1000.0), (110.0, 110.0)] {
        assert_eq!(dungeon.height_at(x, z).unwrap(), None);
        assert_eq!(dungeon.water_at(x, z).unwrap(), None);
    }
    assert!(dungeon.tiles().is_empty() && dungeon.platters().unwrap().is_empty());
    assert!(
        dungeon.drawn_tile(0, 0).unwrap().is_none(),
        "no ground under its crate"
    );

    let ids = |g: &Ground| -> Vec<String> {
        let placed = g.plate_structures(0, 0).unwrap();
        placed.into_iter().map(|(p, _)| p.id).collect()
    };
    assert_eq!(ids(&land), ["inn00001"]);
    assert_eq!(ids(&dungeon), ["cell0001"]);
    let footholds = dungeon.at(116.0, 120.0).unwrap().footholds;
    assert!(
        footholds.iter().any(|y| (y - 10.0).abs() < 2.0),
        "its floor: {footholds:?}"
    );
    let (one, other) = (
        dungeon.things_in_tile(0, 0).unwrap(),
        dungeon.things_in_tile(1, 1).unwrap(),
    );
    assert_eq!((one.len(), other.len()), (1, 0), "its crate and not the Land's");
    assert_eq!(one[0].bottom, 10.0);
    assert!(
        dungeon
            .enters([100.0, 10.0, 108.0], [116.0, 10.0, 108.0])
            .unwrap()
            .is_some()
    );
}

/// The cottage's doorway is in its wall at z 124, as `structures.rs` walks it.
#[test]
fn nobody_walks_out_of_a_dungeons_structures() {
    let (_dir, land, dungeon) = grounds();
    let (inside, outside) = ([116.0, 10.0, 120.0], [116.0, 10.0, 128.0]);
    let (over, off) = ([116.0, 60.0, 112.0], [116.0, 60.0, 140.0]);
    for (a, b) in [(inside, outside), (over, off)] {
        assert_eq!(land.enters(a, b).unwrap(), None, "the Land's is open");
        assert_eq!(dungeon.enters(a, b).unwrap().as_deref(), Some(DUNGEON_EDGE));
    }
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

#[test]
fn a_dungeons_extent_is_the_box_round_its_structures_from_the_lowest_foot() {
    let (_dir, land, dungeon) = grounds();
    assert_eq!(land.dungeon_extent(), None, "a Land has none");
    let [x0, z0, x1, z1, foot] = dungeon.dungeon_extent().expect("its cottage");
    assert!(
        x0 <= 100.0 && x1 > 100.0 && z0 <= 100.0 && z1 > 100.0,
        "{x0} {z0} {x1} {z1}"
    );
    assert!(x1 - x0 < 100.0 && z1 - z0 < 100.0, "a cottage's size");
    assert!((foot - 10.0).abs() <= 2.0, "at the cottage's foot: {foot}");
}

/// A dungeon of masses alone: a turned hall at y 20 and a round tower over it at y 44, and a cottage
/// far off.
#[test]
fn a_dungeons_masses_are_stood_on_by_their_floors_in_their_layer_alone() {
    let mut world = testing::bare();
    let mut dungeon = Dungeon::new("keep").unwrap();
    dungeon.settings = map(json!({"name": "Keep", "levels": [1, 2], "players": 1}));
    let hall = json!({"id": "hall", "name": "Hall", "at": [0, 20, 0], "size": [60, 20], "height": 20,
                      "turn": 90});
    let tower = json!({"id": "tower", "name": "Tower", "shape": "round", "at": [0, 44, 0], "radius": 12,
                       "height": 30});
    let broken = json!({"id": "broken", "name": "Broken", "at": [300, 0, 0], "height": 10});
    for (id, m) in [("hall", hall), ("tower", tower), ("broken", broken)] {
        dungeon.records.insert("masses", id, map(m)).unwrap();
    }
    let slab = json!({"at": [500, 5, 500], "outline": [[-10, -10], [10, -10], [10, 10], [-10, 10]],
                      "turn": [0, 0, 0], "thickness": 1});
    dungeon.records.insert("slabs", "step", map(slab)).unwrap();
    world.dungeons.insert("keep".into(), dungeon);
    let (_dir, _, set) = testing::set_with(&mut world);
    let world = World::read_package(set, "bare").unwrap();
    let play = Ground::of_dungeon(world.source.clone(), &world.dungeons["keep"]).unwrap();
    assert!(
        play.at(0.0, 25.0).unwrap().footholds.is_empty(),
        "play has no masses"
    );
    assert!(
        !play.at(500.0, 500.0).unwrap().footholds.is_empty(),
        "but has its slabs"
    );
    let layer = wanderdelve_ground::Layer::Masses;
    let keep = Ground::of_dungeon_layer(world.source.clone(), &world.dungeons["keep"], layer).unwrap();
    let stands = |x: f64, z: f64| keep.at(x, z).unwrap().footholds;
    assert!(
        stands(500.0, 500.0).is_empty(),
        "the masses' layer has nothing else"
    );
    let bare = wanderdelve_ground::Layer::Bare;
    let none = Ground::of_dungeon_layer(world.source.clone(), &world.dungeons["keep"], bare).unwrap();
    for at in [(0.0, 25.0), (500.0, 500.0)] {
        assert!(
            none.at(at.0, at.1).unwrap().footholds.is_empty(),
            "a bare layer has nothing"
        );
    }
    assert!(
        stands(0.0, 25.0).iter().any(|y| (y - 20.0).abs() < 0.01),
        "the hall turned runs along z"
    );
    assert!(stands(25.0, 0.0).is_empty(), "nor across x, once turned");
    let both = stands(0.0, 5.0);
    assert!(both.iter().any(|y| (y - 20.0).abs() < 0.01) && both.iter().any(|y| (y - 44.0).abs() < 0.01));
    assert!(stands(300.0, 0.0).is_empty(), "a mass with no size has no floor");
}

/// The structures' layer stands on the dungeon's structures and draws none of what's in them: no
/// object placed in the dungeon, and none of the structures' own.
#[test]
fn a_dungeons_structures_layer_is_its_structures_empty() {
    let mut world = testing::bare();
    let mut furnished = cottage();
    furnished["floors"][0]["objects"] = json!([{"type": "crate", "at": [8, 12], "yaw": 0, "scale": 1,
        "footprint": {"circle": 2}, "height": 4}]);
    world
        .records
        .insert("structures", "stru0001", map(furnished))
        .unwrap();
    testing::own_kind(
        &mut world,
        "crate",
        json!({"footprint": {"circle": 2}, "height": 4}),
    );
    let mut dungeon = Dungeon::new("cellar").unwrap();
    dungeon.settings = map(json!({"name": "Cellar", "levels": [10, 12], "players": 1}));
    let at = json!({"id": "cell0001", "structure": "stru0001", "at": [100, 10, 100], "turn": 0});
    dungeon
        .records
        .insert("placed-structures", "cell0001", map(at))
        .unwrap();
    let mut own = Placement::new("crate", 112.0, 112.0);
    own.at = vec![112.0, 10.0, 112.0];
    own.by_hand = true;
    dungeon.placements.add(own).unwrap();
    world.dungeons.insert("cellar".into(), dungeon);
    let (_dir, _, set) = testing::set_with(&mut world);
    let world = World::read_package(set, "bare").unwrap();
    let cellar = &world.dungeons["cellar"];
    let play = Ground::of_dungeon(world.source.clone(), cellar).unwrap();
    let layer = wanderdelve_ground::Layer::Structures;
    let empty = Ground::of_dungeon_layer(world.source.clone(), cellar, layer).unwrap();
    // The structure's crate is at (108, 112), and the one placed in the dungeon at (112, 112).
    let things = |g: &Ground| {
        let at = [(108.0, 112.0), (112.0, 112.0)];
        at.iter()
            .filter(|(x, z)| g.placed_at(*x, *z).unwrap().is_some())
            .count()
    };
    assert_eq!(
        things(&play),
        2,
        "play has the structure's crate and the one placed"
    );
    assert_eq!(things(&empty), 0, "the structures' layer has neither");
    let floor = empty.at(116.0, 120.0).unwrap().footholds;
    assert!(
        floor.iter().any(|y| (y - 10.0).abs() < 2.0),
        "but stands on its floor: {floor:?}"
    );
}

/// An instanced Land whose boundary is the square from (50, 50) to (250, 250), on flat ground.
#[test]
fn nobody_walks_out_of_an_instanced_lands_boundary_and_a_land_without_one_is_open() {
    use wanderdelve_ground::BOUNDARY_EDGE;
    let ground = |boundary: Option<Value>| {
        let mut world = testing::fen_world();
        let fen = world.lands.get_mut(testing::FEN).unwrap();
        if let Some(points) = boundary {
            fen.settings["instanced"]["boundary"] = points;
        }
        let (dir, _, set) = testing::set_with(&mut world);
        let world = World::read_package(set, &world.manifest.slug).unwrap();
        let fen = Ground::of_dungeon(world.source.clone(), &world.dungeons[testing::FEN]).unwrap();
        (dir, fen)
    };
    let (_dir, walled) = ground(Some(json!([[50, 50], [250, 50], [250, 250], [50, 250]])));
    let (inside, outside) = ([240.0, 20.0, 100.0], [260.0, 20.0, 100.0]);
    assert_eq!(
        walled.enters(inside, outside).unwrap().as_deref(),
        Some(BOUNDARY_EDGE)
    );
    assert!(!walled.passes(inside, outside).unwrap());
    assert_eq!(walled.enters(outside, inside).unwrap(), None, "back in");
    assert!(walled.passes([100.0, 20.0, 100.0], inside).unwrap());
    assert_eq!(walled.boundary().unwrap().points.len(), 4);
    let (_dir, open) = ground(None);
    assert!(open.boundary().is_none());
    assert_eq!(open.enters(inside, outside).unwrap(), None);
}

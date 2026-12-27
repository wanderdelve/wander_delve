//! The test package set: `testdata/packages`, the fixture World `fixture-world` and the stock
//! packages it depends on, whole or as samples, with the stock items, creatures and System
//! from `stock/`, for tests to play as they are or with the World changed.

use std::path::PathBuf;
use std::sync::Arc;

use tempfile::TempDir;

use crate::{Package, PackageSet};

/// The fixture World's slug.
pub const FIXTURE: &str = "fixture-world";

/// The folder of the test package set.
pub fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/packages")
}

/// The folder of the stock items, creatures and System, whole.
pub fn stock_folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../stock")
}

/// Every package folder of the test set, in order of path.
fn paths() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = [folder(), stock_folder()]
        .iter()
        .flat_map(|dir| std::fs::read_dir(dir).expect("a test set folder"))
        .map(|e| e.expect("a test set folder read").path())
        .filter(|p| p.join(crate::manifest::MANIFEST).is_file())
        .collect();
    out.sort();
    out
}

/// The fixture World's folder.
pub fn fixture_path() -> PathBuf {
    folder().join(FIXTURE)
}

/// The whole test set, the fixture World among it.
pub fn fixture_set() -> Arc<PackageSet> {
    Arc::new(PackageSet::open(&paths()).expect("the test package set"))
}

/// The fixture World, read to be changed and played with `set_with`.
pub fn fixture() -> Package {
    Package::read(&fixture_path()).expect("the fixture World")
}

/// World `slug` of the test set, read to be changed and played with `set_with`.
pub fn world(slug: &str) -> Package {
    Package::read(&folder().join(slug)).expect("a World of the test set")
}

/// The folders of the test set's packages other than its Worlds.
pub fn others() -> Vec<PathBuf> {
    let set = PackageSet::open(&paths()).expect("the test package set");
    set.members()
        .iter()
        .filter(|m| !m.is_world())
        .map(|m| m.folder.root().to_path_buf())
        .collect()
}

/// World `world` written into a temp dir and played with the test set's other packages: the dir,
/// the World's folder in it, and the set. The dir goes when it's dropped. A World of the test set,
/// which writes only what's changed since it was read, is written over a copy of it.
pub fn set_with(world: &mut Package) -> (TempDir, PathBuf, Arc<PackageSet>) {
    let dir = tempfile::tempdir().expect("a temp dir");
    let path = dir.path().join(world.manifest.slug.clone());
    let own = folder().join(&world.manifest.slug);
    if own.is_dir() {
        copy(&own, &path);
    }
    world.write(&path).expect("the World written");
    let mut paths = vec![path.clone()];
    paths.extend(others());
    let set = Arc::new(PackageSet::open(&paths).expect("the World among the test set"));
    (dir, path, set)
}

/// A World with an empty main Land and nothing else, needing the stock gameplay records and models
/// as the test set has them, to change and play with `set_with`.
pub fn bare() -> Package {
    use crate::{Dependency, Land, Manifest};
    let mut world = Package::new(Manifest::new("bare", "Bare"));
    let set = fixture_set();
    for slug in ["stock-gameplay", "stock-models"] {
        world.manifest.dependencies.push(Dependency {
            slug: slug.into(),
            version: set.get(slug).map(|m| m.manifest.version),
            hash: None,
        });
    }
    let mut settings = serde_json::Map::new();
    settings.insert("name".into(), "Bare".into());
    world
        .records
        .insert("world", "settings", settings)
        .expect("its settings");
    world
        .lands
        .insert("main".into(), Land::new("main").expect("its Land"));
    world
}

/// The id of `dungeon_world`'s dungeon.
pub const DUNGEON: &str = "cellar";

/// A World with a small dungeon for one: two rooms with a doorway between them, a
/// portal at the door of the first and three goblins in the second.
pub fn dungeon_world() -> Package {
    use crate::{Chunk, Dungeon};
    use serde_json::json;
    let map = |v: serde_json::Value| v.as_object().expect("an object").clone();
    let mut world = bare();
    let rooms = json!({"id": "cellar", "version": 1, "name": "Cellar", "ground": "ground", "theme": "cottage",
        "floors": [{"id": "ground", "y": 0, "height": 13, "areas": [[[0, 0], [64, 0], [64, 32], [0, 32]]],
            "walls": [{"from": [0, 0], "to": [64, 0]}, {"from": [64, 0], "to": [64, 32]},
                {"from": [64, 32], "to": [0, 32],
                    "openings": [{"kind": "doorway", "along": 44, "width": 8, "height": 11}]},
                {"from": [0, 32], "to": [0, 0]},
                {"from": [32, 0], "to": [32, 32],
                    "openings": [{"kind": "doorway", "along": 12, "width": 8, "height": 11}]}]}]});
    world
        .records
        .insert("structures", "cellar", map(rooms))
        .expect("its structure");
    let land = world.lands.get_mut("main").expect("its Land");
    land.ground.insert(0, 0, Chunk::flat(40));
    let mut dungeon = Dungeon::new(DUNGEON).expect("its dungeon");
    dungeon.settings = map(json!({"name": "The Cellar", "levels": [1, 3], "players": 1,
        "sight": 300}));
    let end =
        |z: f64, yaw: f64| map(json!({"id": "door", "name": "door", "at": [116.0, 10.0, z], "yaw": yaw}));
    land.records
        .insert("portals", "door", end(136.0, 0.0))
        .expect("its way in");
    dungeon
        .records
        .insert("portals", "door", end(130.0, std::f64::consts::PI))
        .expect("its way out");
    let placed = json!({"id": "rooms", "structure": "cellar", "at": [100, 10, 100], "turn": 0});
    dungeon
        .records
        .insert("placed-structures", "rooms", map(placed))
        .expect("its rooms");
    for (n, at) in [[144, 10, 108], [152, 10, 116], [144, 10, 124]]
        .iter()
        .enumerate()
    {
        let id = format!("goblin{n}");
        let spawn =
            json!({"id": id, "creature": "stock-gameplay:goblin", "at": at, "levels": 2, "pack": "a"});
        dungeon
            .records
            .insert("spawns", &id, map(spawn))
            .expect("a goblin");
    }
    world.dungeons.insert(DUNGEON.into(), dungeon);
    world
}

/// Makes dungeon `id` of World `world` an instanced Land of the same key, its settings under
/// `instanced` and its records the Land's, on flat ground at 10 ft and bounded by its one chunk:
/// `dungeon_world`'s cellar the same as before, but for the ground under it.
pub fn as_instanced_land(world: &mut Package, id: &str) {
    use crate::{Chunk, Land};
    let dungeon = world.dungeons.remove(id).expect("its dungeon");
    let mut land = Land::new(id).expect("its Land");
    let mut instanced = dungeon.settings.clone();
    if let Some(name) = instanced.remove("name") {
        land.settings.insert("name".into(), name);
    }
    let edge = serde_json::json!([[0, 0], [4096, 0], [4096, 4096], [0, 4096]]);
    instanced.insert("boundary".into(), edge);
    land.settings.insert("instanced".into(), instanced.into());
    land.ground.insert(0, 0, Chunk::flat(40));
    let kinds: Vec<String> = dungeon.records.kinds().map(str::to_string).collect();
    for kind in &kinds {
        for (rid, record) in dungeon.records.of(kind) {
            land.records
                .insert(kind, rid, record.clone())
                .expect("its record");
        }
    }
    land.placements = dungeon.placements;
    world.lands.insert(id.into(), land);
}

/// The key of `fen_world`'s instanced Land.
pub const FEN: &str = "fen";

/// A World with an instanced Land for one beside its continent: flat ground at 20 ft, with three
/// goblins on it, inside a boundary from (0, 0) to (400, 400).
pub fn fen_world() -> Package {
    use crate::{Chunk, Land};
    use serde_json::json;
    let map = |v: serde_json::Value| v.as_object().expect("an object").clone();
    let mut world = bare();
    let mut fen = Land::new(FEN).expect("its Land");
    fen.settings = map(json!({"name": "The Fen",
        "instanced": {"levels": [1, 3], "players": 1, "sight": 600,
            "boundary": [[0, 0], [400, 0], [400, 400], [0, 400]]}}));
    fen.ground.insert(0, 0, Chunk::flat(80));
    for (n, at) in [[144, 20, 108], [152, 20, 116], [144, 20, 124]]
        .iter()
        .enumerate()
    {
        let id = format!("goblin{n}");
        let spawn =
            json!({"id": id, "creature": "stock-gameplay:goblin", "at": at, "levels": 2, "pack": "a"});
        fen.records.insert("spawns", &id, map(spawn)).expect("a goblin");
    }
    world.lands.insert(FEN.into(), fen);
    world
}

/// Gives World `world` an object of its own, `id`, with metadata `meta` and definition `definition`.
pub fn own_object(world: &mut Package, id: &str, meta: serde_json::Value, definition: serde_json::Value) {
    let serde_json::Value::Object(meta) = meta else {
        panic!("{id}'s metadata isn't an object")
    };
    let asset = crate::assets::Asset {
        meta,
        file: format!("{id}.object.json"),
        bytes: crate::pretty(&definition),
        written: None,
    };
    world.assets.insert("objects", id, asset).expect("its object");
}

/// Gives World `world` object kind `id`, defined as `definition`, named as its id.
pub fn own_kind(world: &mut Package, id: &str, definition: serde_json::Value) {
    own_object(world, id, serde_json::json!({ "name": id }), definition);
}

/// Has World `world` offer only origin `origin`, its characters starting at `starts`, each a Land
/// and [x, z] in feet: an arrival on that Land, `start<n>`, made where the Land has none of that
/// id, and the Land made where the World has none.
pub fn set_starts(world: &mut Package, origin: &str, starts: &[(&str, [f64; 2])]) {
    let mut ids = Vec::new();
    for (n, (land, at)) in starts.iter().enumerate() {
        let id = format!("start{n}");
        let land = world
            .lands
            .entry(land.to_string())
            .or_insert_with(|| crate::Land::new(land).expect("its Land"));
        let serde_json::Value::Object(record) = serde_json::json!({ "id": id, "at": at }) else {
            unreachable!("an object")
        };
        land.records.insert("arrivals", &id, record).expect("its arrival");
        ids.push(id);
    }
    set_setting(
        world,
        "origins",
        serde_json::json!([{ "origin": origin, "arrivals": ids }]),
    );
}

/// Sets World `world`'s setting `field` to `value`.
pub fn set_setting(world: &mut Package, field: &str, value: serde_json::Value) {
    let settings = world.records.get_mut("world", "settings").expect("its settings");
    settings.insert(field.into(), value);
}

/// Copies folder `from` and all in it to `to`.
fn copy(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).expect("a folder made");
    for entry in std::fs::read_dir(from).expect("a folder read") {
        let entry = entry.expect("a folder read");
        let path = entry.path();
        if path.is_dir() {
            copy(&path, &to.join(entry.file_name()));
        } else {
            std::fs::copy(&path, to.join(entry.file_name())).expect("a file copied");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fixture_world_plays_among_the_test_set() {
        let set = fixture_set();
        assert!(set.get(FIXTURE).is_some());
        let mut world = fixture();
        assert!(world.lands.contains_key("main"));
        let (_dir, path, set) = set_with(&mut world);
        let root = set.get(FIXTURE).unwrap().folder.root().canonicalize().unwrap();
        assert_eq!(root, path.canonicalize().unwrap());
    }
}

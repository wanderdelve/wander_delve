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

/// A World with an empty main Land and nothing else, needing the stock items, creatures, System
/// and models as the test set has them, to change and play with `set_with`.
pub fn bare() -> Package {
    use crate::{Dependency, Land, Manifest};
    let mut world = Package::new(Manifest::new("bare", "Bare"));
    let set = fixture_set();
    for slug in ["stock-creatures", "stock-items", "stock-models", "stock-system"] {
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

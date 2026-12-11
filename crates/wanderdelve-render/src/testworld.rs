//! The test package set's fixture World (`wanderdelve_source::testing`), for the renderer's tests.

use std::sync::Arc;

use tempfile::TempDir;
use wanderdelve_ground::Ground;
use wanderdelve_source::testing::{self, FIXTURE};
use wanderdelve_source::{Package, PackageSet};
use wanderdelve_world::source::Source;

/// The whole test package set.
pub(crate) fn set() -> Arc<PackageSet> {
    testing::fixture_set()
}

/// The test package set's asset packages, without its Worlds.
pub(crate) fn assets() -> PackageSet {
    PackageSet::open(&testing::others()).unwrap()
}

/// The fixture World's main Land's ground.
pub(crate) fn fixture_ground() -> Ground {
    let source = Source::package(set(), FIXTURE).unwrap();
    Ground::of(Arc::new(source), "main")
}

/// The fixture World, to change and play with `ground_with`.
pub(crate) fn fixture() -> Package {
    testing::fixture()
}

/// Gives World `world`'s main Land record `id` of kind `kind`, holding `record`.
pub(crate) fn add_record(world: &mut Package, kind: &str, id: &str, record: serde_json::Value) {
    let serde_json::Value::Object(record) = record else {
        panic!("record {id} isn't an object")
    };
    let land = world.lands.get_mut("main").expect("its main Land");
    land.records.insert(kind, id, record).expect("its record");
}

/// The fixture World with the mouth of its tunnel, which opens at (530, 300), carved through the
/// ground, as its records don't have it.
pub(crate) fn fixture_with_mouth() -> Package {
    let mut world = fixture();
    let entrance = serde_json::json!({"id": "e1", "net": "tunnel", "mouth": [530, 10, 300], "width": 12});
    let mut record = entrance.clone();
    record["carved"] = entrance;
    add_record(&mut world, "cave-entrances", "e1", record);
    world
}

/// World `world`'s main Land's ground, the World written into a temp dir that goes when the first
/// is dropped.
pub(crate) fn ground_with(world: &mut Package) -> (TempDir, Ground) {
    let (dir, _, set) = testing::set_with(world);
    let source = Source::package(set, &world.manifest.slug).unwrap();
    (dir, Ground::of(Arc::new(source), "main"))
}

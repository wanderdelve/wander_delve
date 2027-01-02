//! What the tests start from: records written as JSON, and packages opened to edit.

use serde_json::{Map, Value};
use tempfile::TempDir;
use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::{Manifest, Package};

use crate::Editing;

/// A record, written as a JSON object.
pub(crate) fn fields(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => panic!("not an object: {v}"),
    }
}

/// A square's corners, from its least to `side` feet on.
pub(crate) fn square(x: f64, z: f64, side: f64) -> Vec<[f64; 2]> {
    vec![[x, z], [x + side, z], [x + side, z + side], [x, z + side]]
}

/// An empty package, "hills".
pub(crate) fn hills() -> Package {
    Package::new(Manifest::new("hills", "Hills"))
}

/// A Land, "main", of `chunks` chunks going east, flat at 10 ft.
pub(crate) fn flat(chunks: i32) -> Land {
    let mut land = Land::new("main").unwrap();
    for x in 0..chunks {
        land.ground.insert(x, 0, Chunk::flat(40));
    }
    land
}

/// `package` with Land `land`, written to a folder and opened.
pub(crate) fn opened(mut package: Package, land: Land) -> (TempDir, Editing) {
    let dir = tempfile::tempdir().unwrap();
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    let editing = Editing::open(dir.path(), None).unwrap();
    (dir, editing)
}

/// "hills" with one flat chunk and nothing on it, opened.
pub(crate) fn open() -> (TempDir, Editing) {
    opened(hills(), flat(1))
}

/// Land `main` of the package in `dir` open, working in a new flow called `name` at its middle,
/// as a dungeon's stages are built. The Land is given flat ground at 10 ft all round its origin
/// first, for masses and the rest placed either side of it.
pub(crate) fn in_flow(dir: &std::path::Path, name: &str) -> Editing {
    let mut package = Package::read(dir).unwrap();
    let land = package.lands.get_mut("main").unwrap();
    for (x, z) in [(-1, -1), (-1, 0), (0, -1), (0, 0)] {
        if land.ground.chunk(x, z).is_none() {
            land.ground.insert(x, z, Chunk::flat(40));
        }
    }
    package.write(dir).unwrap();
    let mut e = Editing::open(dir, Some("main")).unwrap();
    let flow = e.add_flow(name, &[100.0, 100.0]).unwrap();
    e.pick_flow(Some(&flow.id)).unwrap();
    e.end_stroke();
    e
}

/// Gives Land `main` of the package in `dir` a flow called `name` at its middle, saved, for the
/// stage commands to work in with --flow.
pub(crate) fn flow_saved(dir: &std::path::Path, name: &str) {
    let mut e = in_flow(dir, name);
    e.save().unwrap();
}

/// Gives the package in `dir` an instanced Land `key` for one player of level 1, on flat ground at
/// 10 ft, bounded by its one chunk.
pub(crate) fn instanced_saved(dir: &std::path::Path, key: &str) {
    let mut package = Package::read(dir).unwrap();
    let mut land = Land::new(key).unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    let settings = serde_json::json!({"levels": [1, 1], "sizes": [1],
        "boundary": [[0, 0], [4096, 0], [4096, 4096], [0, 4096]]});
    land.settings.insert("instanced".into(), settings);
    package.lands.insert(key.into(), land);
    package.write(dir).unwrap();
}

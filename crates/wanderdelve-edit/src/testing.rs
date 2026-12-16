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

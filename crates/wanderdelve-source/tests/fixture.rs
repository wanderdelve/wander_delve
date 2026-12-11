//! The fixture package (`testdata/package`, written by `examples/fixture.rs`) reads as it was made,
//! and writes back the same, byte for byte.

use std::path::{Path, PathBuf};
use wanderdelve_source::Package;
use wanderdelve_source::grid::Water;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/package")
}

fn files(root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut todo = vec![root.to_path_buf()];
    while let Some(dir) = todo.pop() {
        for e in std::fs::read_dir(&dir).unwrap() {
            let path = e.unwrap().path();
            if path.is_dir() {
                todo.push(path);
            } else {
                let name = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((name, std::fs::read(&path).unwrap()));
            }
        }
    }
    out.sort();
    out
}

#[test]
fn reads_as_it_was_made() {
    let p = Package::read(&fixture()).unwrap();
    assert_eq!(p.manifest.slug, "fixture");
    assert!(p.is_world());
    assert_eq!(p.records.len(), 6);
    assert!(p.records.get("classes", "wanderer").is_some(), "its class");
    assert_eq!(
        p.records.get("items", "custom_items/iron-ring").unwrap()["itemLevel"],
        25
    );

    let land = &p.lands["verdant"];
    assert_eq!(land.settings["name"], "Verdant");
    assert_eq!(land.records.of("quests").count(), 1);
    assert_eq!(
        land.ground.chunks().collect::<Vec<_>>(),
        vec![(0, 0), (0, 1), (1, 0), (1, 1)]
    );
    // The hill's top, and flat ground past it and in the other chunks.
    assert_eq!(land.ground.height(150, 150), Some(360));
    assert_eq!(land.ground.height(10, 10), Some(160));
    assert_eq!(land.ground.height(700, 700), Some(160));
    assert_eq!(land.ground.terrain(305, 300), Some(17 * 16 + 2));
    let pond = land.ground.chunk(1, 1).unwrap();
    assert_eq!(
        *pond.water.get(5),
        Water {
            kind: 3,
            level: 150,
            wet: 0x00FF_FF00_0000_0000
        }
    );
    assert_eq!(pond.flows.len(), 1);
    assert_eq!(land.ground.chunk(0, 0).unwrap().blends.len(), 1);

    assert_eq!(land.placements.len(), 3);
    let chair = &land.placements.chunk(1, 0)[0];
    assert_eq!(chair.y(), Some(41.5));
    assert_eq!(chair.settings.as_ref().unwrap()["template"], "bfur0035");

    let mine = land.caves.get("old-mine").unwrap();
    assert_eq!(mine.voxels.size(), (4, 2));
    assert!(mine.voxels.columns[2][0].open);
    assert_eq!(mine.objects.len(), 1);
}

#[test]
fn writes_back_the_same() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Package::read(&fixture()).unwrap();
    // Every chunk and layer written again, not just those changed.
    for land in p.lands.values_mut() {
        for (cx, cz) in land.ground.chunks().collect::<Vec<_>>() {
            let chunk = land.ground.remove(cx, cz).unwrap();
            land.ground.insert(cx, cz, chunk);
        }
        for (cx, cz) in [(0, 0), (1, 0), (1, 1)] {
            land.placements.chunk_mut(cx, cz);
        }
        land.caves.get_mut("old-mine");
    }
    p.write(dir.path()).unwrap();
    let (made, read) = (files(dir.path()), files(&fixture()));
    assert_eq!(
        made.iter().map(|f| &f.0).collect::<Vec<_>>(),
        read.iter().map(|f| &f.0).collect::<Vec<_>>()
    );
    for ((name, a), (_, b)) in made.iter().zip(&read) {
        assert!(a == b, "{name} differs");
    }
}

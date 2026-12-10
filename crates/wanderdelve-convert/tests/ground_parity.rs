//! A converted package's ground makes the same tiles as the world's plates it came from.

use std::path::Path;

use wanderdelve_ground::grid_tiles::tiles_of;
use wanderdelve_ground::paint::Paint;
use wanderdelve_ground::plate::{Tile, TilePaint, read_plate};
use wanderdelve_source::files::Folder;
use wanderdelve_source::land::Ground;
use wanderdelve_source::placements::Placements;

fn paint_of(t: &Tile) -> Option<Paint> {
    t.paint.as_ref().map(|p| match p {
        TilePaint::Lines(l) => Paint::read(&l.palette, &l.chunks, &l.maps).unwrap(),
        TilePaint::Read(p) => p.clone(),
    })
}

/// What differs between two tiles, or None.
fn differs(old: &Tile, new: &Tile) -> Option<String> {
    // The corners on a tile's edges are shared, and where plates or their tiles disagreed on
    // them, the converter kept one; the rest have to be the same.
    let n = wanderdelve_ground::plate::CELL_CORNERS;
    let inside = |k: usize| (1..n - 1).contains(&(k % n)) && (1..n - 1).contains(&(k / n));
    if let Some(k) = (0..n * n).find(|&k| inside(k) && old.heights[k] != new.heights[k]) {
        return Some(format!("height {k}: {} vs {}", old.heights[k], new.heights[k]));
    }
    if old.biome != new.biome {
        return Some("terrain".into());
    }
    let wet = |t: &Tile| -> Vec<Option<(u32, u8)>> {
        let cells = old.biome.len();
        (0..cells)
            .map(|k| {
                let l = t.level.as_ref()?[k];
                (!l.is_nan()).then(|| (l.to_bits(), t.kind[k]))
            })
            .collect()
    };
    if wet(old) != wet(new) {
        return Some("water".into());
    }
    if old.flow != new.flow {
        return Some("flow".into());
    }
    if paint_of(old) != paint_of(new) {
        return Some("paint".into());
    }
    // Scales are kept in steps, so a last bit's rounding doesn't count.
    let line = |p: &wanderdelve_ground::plate::Placement| {
        let mut p = p.clone();
        let scale = format!("{:.9}", p.scale);
        p.scale = 0.0;
        format!("{p:?} {scale}")
    };
    let mut a: Vec<String> = old.placed.iter().map(line).collect();
    let mut b: Vec<String> = new.placed.iter().map(line).collect();
    a.sort();
    b.sort();
    if a != b {
        let first = a.iter().zip(&b).find(|(x, y)| x != y);
        return Some(format!("placements {} vs {}: {first:?}", a.len(), b.len()));
    }
    None
}

fn same_tiles(world: &Path, package: &Path) {
    let folder = Folder::open(package).unwrap();
    let mut wrong = Vec::new();
    let mut count = 0;
    for land in std::fs::read_dir(world.join("places/continents")).unwrap() {
        let land = land.unwrap().file_name().to_string_lossy().to_string();
        let plates = world.join("places/continents").join(&land).join("plates");
        let Ok(entries) = std::fs::read_dir(&plates) else {
            continue;
        };
        for entry in entries {
            let name = entry.unwrap().file_name().to_string_lossy().to_string();
            let Some((x, z)) = name.strip_suffix(".plate").and_then(|n| n.split_once('_')) else {
                continue;
            };
            let (cx, cz): (i32, i32) = (x.parse().unwrap(), z.parse().unwrap());
            let old = read_plate(&std::fs::read(plates.join(&name)).unwrap(), cx.into(), cz.into()).unwrap();
            let chunk = Ground::read_chunk(&folder, &land, cx, cz).unwrap().unwrap();
            let placed = Placements::read_chunk(&folder, &land, cx, cz).unwrap();
            let new = tiles_of(&chunk, &placed, cx.into(), cz.into());
            let mut keys: Vec<usize> = old.keys().chain(new.keys()).copied().collect();
            keys.sort_unstable();
            keys.dedup();
            for k in keys {
                count += 1;
                // Where a plate had no tile, the package has open sea.
                let what = match (old.get(&k), new.get(&k)) {
                    (Some(a), Some(b)) => differs(a, b),
                    (None, Some(_)) => None,
                    (_, None) => Some("only in the plate".to_string()),
                };
                if let Some(what) = what {
                    wrong.push(format!("{land} {cx}_{cz} tile {k}: {what}"));
                }
            }
        }
    }
    assert!(count > 0, "no tiles in {}", world.display());
    assert!(
        wrong.is_empty(),
        "{} of {count} tiles differ, first: {:#?}",
        wrong.len(),
        &wrong[..wrong.len().min(8)]
    );
}

/// Each world folder in WORLDS, a `:` between them, beside its package in PACKAGES.
#[test]
#[ignore]
fn real_worlds_make_the_same_tiles_from_their_packages() {
    let worlds = std::env::var("WORLDS").expect("WORLDS names the world folders");
    let packages = std::env::var("PACKAGES").expect("PACKAGES names their packages");
    for (w, p) in worlds.split(':').zip(packages.split(':')) {
        same_tiles(Path::new(w), Path::new(p));
    }
}

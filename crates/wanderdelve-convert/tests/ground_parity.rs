//! A converted package's ground makes the same tiles as the world's plates it came from.

use std::collections::HashMap;
use std::path::Path;
use wanderdelve_ground::baking::Network;
use wanderdelve_ground::entrance_mouths::{entrance_mouth, mouth_tiles};
use wanderdelve_ground::mouths::{Mouth, cut, holes};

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
    // Road cells are counted across the world (stale_road_cells), not tile by tile.
    let by_entrance = |t: &Tile| {
        let mut m = t.mouths.clone();
        m.sort_by(|a, b| a.entrance.cmp(&b.entrance));
        m
    };
    if by_entrance(old) != by_entrance(new) {
        return Some(format!(
            "mouths: {:?} vs {:?}",
            by_entrance(old),
            by_entrance(new)
        ));
    }
    if old.holes != new.holes || old.cut != new.cut {
        return Some("mouths' holes or cut cells".to_string());
    }
    let mut rims: Vec<(i64, f64)> = old.rim.iter().map(|(&k, &v)| (k, v)).collect();
    let mut new_rims: Vec<(i64, f64)> = new.rim.iter().map(|(&k, &v)| (k, v)).collect();
    rims.sort_by_key(|r| r.0);
    new_rims.sort_by_key(|r| r.0);
    if rims != new_rims {
        return Some("mouths' rim heights".to_string());
    }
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

/// The road cells the package marks that the plate didn't, beside none of the plate's of that kind,
/// and every cell the package marks. A plate's road cells only ever grew as roads were drawn, and
/// were regridded, the most of the old cells, when cells went from 4 ft to 8 ft, so a plate keeps
/// cells of roads since moved or narrowed, steps differently at their edges, and misses some by
/// today's rule; the package's are worked out afresh.
fn stale_road_cells(old: &Tile, new: &Tile) -> (usize, usize) {
    let (a, b) = (
        old.road.clone().unwrap_or_default(),
        new.road.clone().unwrap_or_default(),
    );
    let cell = |r: &[u8], i: i64, j: i64| {
        if (0..64).contains(&i) && (0..64).contains(&j) {
            r.get((j * 64 + i) as usize).copied().unwrap_or(0)
        } else {
            0
        }
    };
    let (mut odd, mut marked) = (0, 0);
    for j in 0..64 {
        for i in 0..64 {
            let kind = cell(&b, i, j);
            if kind == 0 {
                continue;
            }
            marked += 1;
            if cell(&a, i, j) >= kind {
                continue;
            }
            let beside = (-1..=1).any(|dj| (-1..=1).any(|di| cell(&a, i + di, j + dj) == kind));
            if !beside {
                odd += 1;
            }
        }
    }
    (odd, marked)
}

/// A Land's road cells, from the package's records.
fn road_cells_of(package: &Path, land: &str) -> wanderdelve_ground::road_cells::RoadCells {
    let set = std::sync::Arc::new(wanderdelve_source::PackageSet::open(&[package.into()]).unwrap());
    let slug = set.members()[0].slug().to_string();
    let source = wanderdelve_world::source::Source::package(set, &slug).unwrap();
    wanderdelve_ground::road_cells::RoadCells::read(
        source.land_records(land, "roads"),
        source.land_records(land, "worn"),
    )
}

/// A Land's cave mouths by tile, traced from the package's entrances and voxels; a point with no
/// rim round it, which would take the ground's height, is NaN.
fn mouths_of(package: &Path, land: &str) -> HashMap<(i64, i64), Vec<Mouth>> {
    let set = std::sync::Arc::new(wanderdelve_source::PackageSet::open(&[package.into()]).unwrap());
    let slug = set.members()[0].slug().to_string();
    let source = wanderdelve_world::source::Source::package(set, &slug).unwrap();
    let caves = wanderdelve_source::Land::read_caves(&Folder::open(package).unwrap(), land).unwrap();
    let mut out: HashMap<(i64, i64), Vec<Mouth>> = HashMap::new();
    for (_, v) in source.land_records(land, "cave-entrances") {
        let Some(c) = v.get("carved") else { continue };
        let net = c["net"].as_str().unwrap();
        let at: Vec<f64> = c["mouth"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_f64().unwrap())
            .collect();
        let network = Network::of(&caves.get(net).unwrap().voxels);
        let id = c["id"].as_str().unwrap();
        if let Some(mouth) = entrance_mouth(id, net, &network, [at[0], at[1], at[2]], |_, _| f64::NAN) {
            for tile in mouth_tiles(&mouth) {
                out.entry(tile).or_default().push(mouth.clone());
            }
        }
    }
    out
}

fn same_tiles(world: &Path, package: &Path) {
    let folder = Folder::open(package).unwrap();
    let mut wrong = Vec::new();
    let (mut count, mut odd, mut marked) = (0, 0, 0);
    for land in std::fs::read_dir(world.join("places/continents")).unwrap() {
        let land = land.unwrap().file_name().to_string_lossy().to_string();
        let plates = world.join("places/continents").join(&land).join("plates");
        let roads = road_cells_of(package, &land);
        let mouths = mouths_of(package, &land);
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
            let mut new = tiles_of(&chunk, &placed, cx.into(), cz.into());
            let lands = folder.read(&format!("lands/{land}/land.json")).unwrap().is_some();
            assert!(lands);
            for (&k, tile) in new.iter_mut() {
                let (tx, tz) = (i64::from(cx) * 8 + k as i64 % 8, i64::from(cz) * 8 + k as i64 / 8);
                tile.road = roads.tile(tx, tz);
                if let Some(m) = mouths.get(&(tx, tz)) {
                    tile.mouths = m.clone();
                    tile.holes = holes(&tile.mouths, tx, tz);
                    (tile.cut, tile.rim) = cut(&tile.mouths, tx, tz, &tile.holes);
                }
            }
            let mut keys: Vec<usize> = old.keys().chain(new.keys()).copied().collect();
            keys.sort_unstable();
            keys.dedup();
            for k in keys {
                count += 1;
                // Where a plate had no tile, the package has open sea.
                let what = match (old.get(&k), new.get(&k)) {
                    (Some(a), Some(b)) => {
                        let (o, m) = stale_road_cells(a, b);
                        (odd, marked) = (odd + o, marked + m);
                        differs(a, b)
                    }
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
    eprintln!(
        "{}: {odd} of {marked} road cells unlike the plates'",
        world.display()
    );
    assert!(
        odd * 1000 <= marked,
        "{odd} of {marked} road cells unlike the plates'"
    );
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

/// Each world's ground, from its files and from its package, sampled across its plates: the same
/// but for the seams the converter settled, which differ on purpose. Caves are stood on in
/// cave_parity.
#[test]
#[ignore]
fn real_worlds_stand_the_same_on_their_packages() {
    use std::sync::Arc;
    use wanderdelve_ground::Ground;
    use wanderdelve_world::World;
    let worlds = std::env::var("WORLDS").expect("WORLDS names the world folders");
    let packages = std::env::var("PACKAGES").expect("PACKAGES names their packages");
    for (w, p) in worlds.split(':').zip(packages.split(':')) {
        let files = World::open(Path::new(w)).unwrap();
        let set = Arc::new(wanderdelve_source::PackageSet::open(&[p.into()]).unwrap());
        let slug = set.members()[0].slug().to_string();
        let package = World::read_package(set, &slug).unwrap();
        for c in &files.continents {
            let (old, new) = (
                Ground::of(files.source.clone(), &c.key),
                Ground::of(package.source.clone(), &c.key),
            );
            let dir = Path::new(w).join("places/continents").join(&c.key).join("plates");
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            let (mut seed, mut wrong, mut count, mut slabs) = (12345u64, Vec::new(), 0, (0, 0));
            let mut next = || {
                seed = seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                (seed >> 11) as f64 / (1u64 << 53) as f64
            };
            for e in entries {
                let name = e.unwrap().file_name().to_string_lossy().to_string();
                let Some((x, z)) = name.strip_suffix(".plate").and_then(|n| n.split_once('_')) else {
                    continue;
                };
                let (px, pz): (i64, i64) = (x.parse().unwrap(), z.parse().unwrap());
                // A plate's placed file kept a slab where it was made; a package files it by where
                // it's at, so only the totals have to match.
                slabs.0 += old.plate_slabs(px, pz).unwrap().len();
                slabs.1 += new.plate_slabs(px, pz).unwrap().len();
                let ids = |g: &Ground| {
                    let mut v: Vec<String> = g
                        .plate_structures(px, pz)
                        .unwrap()
                        .into_iter()
                        .map(|(p, _)| p.id)
                        .collect();
                    // A placed file kept a structure once for each tile it reaches.
                    v.sort();
                    v.dedup();
                    v
                };
                if ids(&old) != ids(&new) {
                    wrong.push(format!(
                        "{} plate {px}_{pz}: structures {:?} vs {:?}",
                        c.key,
                        ids(&old),
                        ids(&new)
                    ));
                }
                for _ in 0..400 {
                    let (x, z) = ((px as f64 + next()) * 4096.0, (pz as f64 + next()) * 4096.0);
                    // Off the cell corners, where settled seams don't show.
                    let (x, z) = (x.floor() + 0.37, z.floor() + 0.61);
                    // Where a plate had no tile, the package has sea floor of its own.
                    let tile = |v: f64| (v / 512.0).floor() as i64;
                    if old.drawn_tile(tile(x), tile(z)).unwrap().is_none() {
                        continue;
                    }
                    let s = old.at(x, z).unwrap();
                    if !s.floors.is_empty()
                        || old.in_mouth(x, z).unwrap()
                        || !(8.0..504.0).contains(&x.rem_euclid(512.0))
                        || !(8.0..504.0).contains(&z.rem_euclid(512.0))
                    {
                        continue;
                    }
                    count += 1;
                    let t = new.at(x, z).unwrap();
                    let same = |a: f64, b: f64| (a.is_nan() && b.is_nan()) || (a - b).abs() < 1e-6;
                    let all = |a: &[f64], b: &[f64]| {
                        let (mut a, mut b) = (a.to_vec(), b.to_vec());
                        a.sort_by(f64::total_cmp);
                        b.sort_by(f64::total_cmp);
                        a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| same(*a, *b))
                    };
                    if !(same(s.ground, t.ground)
                        && same(s.water, t.water)
                        && s.biome == t.biome
                        && all(&s.footholds, &t.footholds)
                        && all(&s.steep_footholds, &t.steep_footholds)
                        && all(&s.hulls, &t.hulls))
                    {
                        wrong.push(format!("{} at {x}, {z}: {s:?}\n  vs {t:?}", c.key));
                    }
                }
            }
            assert!(count > 0);
            assert_eq!(slabs.0, slabs.1, "{w} {}: slabs", c.key);
            assert!(
                wrong.is_empty(),
                "{w}: {} differ of {count} samples, first: {:#?}",
                wrong.len(),
                &wrong[..wrong.len().min(4)]
            );
        }
    }
}

#[test]
#[ignore = "needs WORLDS and PACKAGES"]
fn real_worlds_list_the_same_objects_from_their_packages() {
    use std::sync::Arc;
    use wanderdelve_ground::Ground;
    use wanderdelve_world::World;
    let worlds = std::env::var("WORLDS").expect("WORLDS names the world folders");
    let packages = std::env::var("PACKAGES").expect("PACKAGES names their packages");
    for (w, p) in worlds.split(':').zip(packages.split(':')) {
        let files = World::open(Path::new(w)).unwrap();
        let set = Arc::new(wanderdelve_source::PackageSet::open(&[p.into()]).unwrap());
        let slug = set.members()[0].slug().to_string();
        let package = World::read_package(set, &slug).unwrap();
        for c in &files.continents {
            // Each object by its kind, id and where it stands to the foot: the two list them in
            // their own order.
            let listed = |g: Ground| {
                let mut v: Vec<(String, String, i64, i64, bool)> = g
                    .tile_objects()
                    .into_iter()
                    .map(|p| (p.kind, p.id, p.x.round() as i64, p.z.round() as i64, p.hand))
                    .collect();
                v.sort();
                v
            };
            let old = listed(Ground::of(files.source.clone(), &c.key));
            let new = listed(Ground::of(package.source.clone(), &c.key));
            eprintln!(
                "{w} {}: {} objects, {} from the package",
                c.key,
                old.len(),
                new.len()
            );
            let missing: Vec<_> = old.iter().filter(|o| !new.contains(o)).take(5).collect();
            let extra: Vec<_> = new.iter().filter(|o| !old.contains(o)).take(5).collect();
            assert!(
                missing.is_empty() && extra.is_empty(),
                "missing {missing:?}, extra {extra:?}"
            );
        }
    }
}

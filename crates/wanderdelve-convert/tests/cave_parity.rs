//! Bakes each network in a World package from its voxels as the ground loads, and compares the
//! bake with the one the world's files keep, or the one in folder `BAKES` where that's stale. Run
//! with `WORLDS` and `PACKAGES`, as ground_parity is. Every section has to be the same.

use std::path::{Path, PathBuf};
use std::time::Instant;

use wanderdelve_ground::baking::{Network, bake};
use wanderdelve_ground::{CaveBake, read_cave_bake};
use wanderdelve_source::files::Folder;

fn paths(var: &str) -> Vec<PathBuf> {
    std::env::var(var)
        .map(|v| v.split(':').map(PathBuf::from).collect())
        .unwrap_or_default()
}

/// A section's triangles, each its corners from the least, wound as it was, in order: a bake's
/// file orders its corners and triangles its own way.
fn triangles((positions, indices): (&[f64], &[u32])) -> Vec<[[i64; 3]; 3]> {
    let corner = |i: u32| {
        let k = i as usize * 3;
        [0, 1, 2].map(|m| (positions[k + m] * 16.0).round() as i64)
    };
    let mut out: Vec<[[i64; 3]; 3]> = indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| {
            let c = t.map(corner);
            let first = (0..3).min_by_key(|&r| c[r]).unwrap();
            [c[first], c[(first + 1) % 3], c[(first + 2) % 3]]
        })
        .collect();
    out.sort();
    out
}

fn compare(world: &Path, package: &Path) {
    let folder = Folder::open(package).unwrap();
    for entry in std::fs::read_dir(package.join("lands")).unwrap() {
        let land = entry.unwrap().file_name().to_string_lossy().to_string();
        let dir = format!("lands/{land}/caves");
        for file in folder.files(&dir).unwrap_or_default() {
            let Some(net) = file.strip_suffix(".voxels") else {
                continue;
            };
            let bytes = folder.read(&format!("{dir}/{file}")).unwrap().unwrap();
            let voxels = wanderdelve_source::caves::Voxels::decode(&bytes, &file).unwrap();
            let network = Network::of(&voxels);
            let started = Instant::now();
            let ours = CaveBake::of(network.origin, bake(&network));
            let took = started.elapsed();
            // BAKES may name a folder of fresh bakes to compare with, where a world's are stale.
            let fresh = std::env::var("BAKES")
                .ok()
                .map(|d| PathBuf::from(d).join(format!("{net}.bake")));
            let path = match fresh.filter(|p| p.exists()) {
                Some(p) => p,
                None => world.join(format!("places/continents/{land}/caves/{net}.bake")),
            };
            let old = std::fs::read(path).unwrap();
            let old = read_cave_bake(&old, network.origin).unwrap();
            assert_eq!(ours.section_keys(), old.section_keys(), "{net}'s sections");
            let (mut same, mut all, mut tris, mut old_tris) = (0, 0, 0, 0);
            for (sx, sz) in old.section_keys() {
                let (a, b) = (
                    triangles(ours.section(sx, sz).unwrap()),
                    triangles(old.section(sx, sz).unwrap()),
                );
                (tris, old_tris, all) = (tris + a.len(), old_tris + b.len(), all + 1);
                if a == b {
                    same += 1;
                }
            }
            eprintln!(
                "{net}: {same} of {all} sections the same, {tris} triangles vs {old_tris}, baked in {took:?}"
            );
            assert_eq!(same, all, "{net}'s sections");
            if fresh_bake(world, &land, net) {
                stand_the_same(world, package, &land, &network.bounds);
            }
        }
    }
}

/// Whether the world's own bake of `net` is as fresh as BAKES's, where BAKES has one.
fn fresh_bake(world: &Path, land: &str, net: &str) -> bool {
    let kept = world.join(format!("places/continents/{land}/caves/{net}.bake"));
    match std::env::var("BAKES") {
        Ok(d) => std::fs::read(PathBuf::from(d).join(format!("{net}.bake"))).ok() == std::fs::read(kept).ok(),
        Err(_) => true,
    }
}

/// The ground in and round a network's box, from the world's files and from its package, stood on
/// every few feet: the same floors, footholds and mouths.
fn stand_the_same(world: &Path, package: &Path, land: &str, b: &[i64; 6]) {
    use std::sync::Arc;
    use wanderdelve_ground::Ground;
    use wanderdelve_world::World;
    let files = World::open(world).unwrap();
    let set = Arc::new(wanderdelve_source::PackageSet::open(&[package.into()]).unwrap());
    let slug = set.members()[0].slug().to_string();
    let packaged = World::read_package(set, &slug).unwrap();
    let (old, new) = (
        Ground::of(files.source.clone(), land),
        Ground::of(packaged.source.clone(), land),
    );
    let (mut count, mut wrong) = (0, Vec::new());
    let mut x = b[0] as f64 - 32.0 + 0.37;
    while x < b[3] as f64 + 32.0 {
        let mut z = b[2] as f64 - 32.0 + 0.61;
        while z < b[5] as f64 + 32.0 {
            let (s, t) = (old.at(x, z).unwrap(), new.at(x, z).unwrap());
            count += 1;
            let close = |a: &[f64], b: &[f64]| {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6)
            };
            if !(close(&s.floors, &t.floors)
                && close(&s.footholds, &t.footholds)
                && s.open == t.open
                && (s.ground - t.ground).abs() < 1e-6
                && old.in_mouth(x, z).unwrap() == new.in_mouth(x, z).unwrap())
            {
                wrong.push(format!("at {x}, {z}: {s:?}\n  vs {t:?}"));
            }
            z += 3.0;
        }
        x += 3.0;
    }
    eprintln!("  stood on {count} points: {} differ", wrong.len());
    assert!(
        wrong.is_empty(),
        "{} of {count} differ, first: {:#?}",
        wrong.len(),
        &wrong[..wrong.len().min(3)]
    );
}

#[test]
#[ignore = "needs WORLDS and PACKAGES"]
fn packages_bake_their_caves_as_the_worlds_did() {
    for (world, package) in paths("WORLDS").iter().zip(paths("PACKAGES")) {
        compare(world, &package);
    }
}

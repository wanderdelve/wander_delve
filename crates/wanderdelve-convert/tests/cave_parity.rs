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
        }
    }
}

#[test]
#[ignore = "needs WORLDS and PACKAGES"]
fn packages_bake_their_caves_as_the_worlds_did() {
    for (world, package) in paths("WORLDS").iter().zip(paths("PACKAGES")) {
        compare(world, &package);
    }
}

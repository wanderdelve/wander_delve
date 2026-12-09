//! Converts a world in today's format (plates v14, seeds v2, caves v4, a JSON list a kind a
//! continent) to package source, as `.agents/package-source.md` has it: one World package, a Land
//! a continent (#54). Short-lived: it goes once both worlds are converted.

pub mod check;
pub mod ground;
pub mod placed;
pub mod records;

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use wanderdelve_source::{Dependency, FORMAT, Kind, Land, Manifest, Package, Version};

/// What converting a world came to, besides the package.
#[derive(Debug, Default)]
pub struct Report {
    /// Each Land's seams: corners its plates' tiles, or its plates, disagreed on.
    pub seams: Vec<(String, ground::Seams)>,
}

/// Converts the world in folder `world`, with its plates and caves dumped in `dump` by
/// `tools/convert-54/dump.mjs`, into a new package in folder `out`, named `slug`.
pub fn convert(world: &Path, dump: &Path, out: &Path, slug: &str) -> Result<(Package, Report)> {
    if out.exists() && fs::read_dir(out)?.next().is_some() {
        bail!("{} isn't empty", out.display());
    }
    let read = records::read_world(world)?;
    let manifest = Manifest {
        slug: slug.to_string(),
        kind: Kind::World,
        name: read.name.clone(),
        version: Version {
            major: 0,
            minor: 1,
            patch: 0,
        },
        format: FORMAT,
        dependencies: Vec::<Dependency>::new(),
    };
    let mut package = Package::new(manifest);
    package.records = read.records;
    package.records.insert("world", "settings", read.settings)?;
    let mut report = Report::default();
    for entry in fs::read_dir(dump).with_context(|| format!("reading {}", dump.display()))? {
        let name = entry?.file_name().to_string_lossy().to_string();
        if !read.lands.iter().any(|(key, _, _)| *key == name) {
            bail!("the dump has continent {name}, which the world hasn't");
        }
    }
    for (key, settings, records) in read.lands {
        let mut land = Land::new(&key)?;
        land.settings = settings;
        land.records = records;
        let mut plates = ground::read_plates(dump, &key)?;
        let (ground, seams) = ground::ground(&mut plates).with_context(|| format!("continent {key}"))?;
        land.ground = ground;
        placed::put_plates(&mut land, &plates).with_context(|| format!("continent {key}"))?;
        placed::put_caves(&mut land, dump).with_context(|| format!("continent {key}"))?;
        report.seams.push((key.clone(), seams));
        package.lands.insert(key, land);
    }
    package.write(out)?;
    for asset in &read.assets {
        let to = out.join("assets").join(asset);
        fs::create_dir_all(to.parent().expect("an asset is in a folder"))?;
        fs::copy(world.join(asset), &to).with_context(|| format!("copying {asset}"))?;
    }
    Ok((package, report))
}

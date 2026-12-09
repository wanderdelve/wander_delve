//! Converts a world in today's format (plates v14, seeds v2, caves v4, a JSON list a kind a
//! continent) to package source, as `.agents/package-source.md` has it: one World package, a Land
//! a continent (#54). Short-lived: it goes once both worlds are converted.

pub mod records;

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use wanderdelve_source::{Dependency, FORMAT, Kind, Land, Manifest, Package, Version};

/// Converts the world in folder `world` into a new package in folder `out`, named `slug`.
pub fn convert(world: &Path, out: &Path, slug: &str) -> Result<Package> {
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
    for (key, settings, records) in read.lands {
        let mut land = Land::new(&key)?;
        land.settings = settings;
        land.records = records;
        package.lands.insert(key, land);
    }
    package.write(out)?;
    for asset in &read.assets {
        let to = out.join("assets").join(asset);
        fs::create_dir_all(to.parent().expect("an asset is in a folder"))?;
        fs::copy(world.join(asset), &to).with_context(|| format!("copying {asset}"))?;
    }
    Ok(package)
}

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
use serde_json::Map;
use wanderdelve_source::assets::Asset;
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
    for asset in &read.assets {
        let bytes = fs::read(world.join(asset)).with_context(|| format!("reading {asset}"))?;
        let (kind, id, file) = asset_of(asset)?;
        package
            .assets
            .insert(&kind, &id, Asset::new(Map::new(), &file, bytes))
            .with_context(|| asset.clone())?;
    }
    package.write(out)?;
    Ok((package, report))
}

/// Where a world's file kept as it is goes in a package: its kind, id and file's name. Icons and
/// lore keep their paths, each with metadata beside it. A score's `music/<name>/score.json` is
/// score `<name>`, as the stock music's are, and each piece `music/<name>/<piece>` is asset
/// `<name>/<piece>` beside it.
fn asset_of(path: &str) -> Result<(String, String, String)> {
    let parts: Vec<&str> = path.split('/').collect();
    let named = |name: &str| -> Result<String> {
        match name.rsplit_once('.') {
            Some((id, _)) if !id.is_empty() => Ok(id.to_string()),
            _ => bail!("{path} has no extension to name it by"),
        }
    };
    match parts.as_slice() {
        ["music", score, "score.json"] => {
            Ok(("scores".into(), score.to_string(), format!("{score}.score.json")))
        }
        ["music", score, piece] => Ok((
            "scores".into(),
            format!("{score}/{}", named(piece)?),
            piece.to_string(),
        )),
        ["music", ..] => bail!("{path} isn't a score's file"),
        [kind, rest @ .., name] => {
            let stem = named(name)?;
            let id: Vec<&str> = rest.iter().copied().chain([stem.as_str()]).collect();
            Ok((kind.to_string(), id.join("/"), name.to_string()))
        }
        _ => bail!("{path} isn't in a folder"),
    }
}

#[cfg(test)]
mod tests {
    use super::asset_of;

    #[test]
    fn world_files_kept_as_they_are_become_assets() {
        let of = |p: &str| asset_of(p).unwrap();
        let t = |k: &str, i: &str, f: &str| (k.to_string(), i.to_string(), f.to_string());
        assert_eq!(of("lore/sleepers.md"), t("lore", "sleepers", "sleepers.md"));
        assert_eq!(of("lore/old/a.md"), t("lore", "old/a", "a.md"));
        assert_eq!(of("icons/oil.svg"), t("icons", "oil", "oil.svg"));
        assert_eq!(
            of("music/old-mine/score.json"),
            t("scores", "old-mine", "old-mine.score.json")
        );
        assert_eq!(
            of("music/old-mine/enter-1.mid"),
            t("scores", "old-mine/enter-1", "enter-1.mid")
        );
        for wrong in ["music/loose.mid", "lore/README", "notes"] {
            assert!(asset_of(wrong).is_err(), "{wrong}");
        }
    }
}

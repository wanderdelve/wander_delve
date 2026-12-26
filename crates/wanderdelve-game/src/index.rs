//! The packages published for anyone to download: releases at a public address, and an index of
//! them that says what each is and where. A repo's registry (`registry.rs`) is one, and the app
//! reads the registries it knows of (`sources.rs`) into one. `publish` lays a folder of releases out
//! with an `index.json`, for a plain web server.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use wanderdelve_source::files::Folder;
use wanderdelve_source::manifest::Manifest;
use wanderdelve_source::release::hash_of;

/// The index's file name.
pub const INDEX: &str = "index.json";

/// The packages published.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Index {
    pub packages: Vec<Published>,
}

/// A release that's published.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Published {
    pub manifest: Manifest,
    /// The release zip's SHA-256, in hex.
    pub hash: String,
    /// How big the zip is, in bytes.
    pub size: u64,
    /// Where the zip is: a whole address, or one from the index's folder.
    pub url: String,
}

impl Published {
    /// The name its release is installed by.
    pub fn file_name(&self) -> String {
        wanderdelve_source::release::file_name(&self.manifest.slug, self.manifest.version, &self.hash)
    }

    /// Its zip's whole address, for an index at `index`.
    pub fn address(&self, index: &str) -> String {
        if self.url.contains("://") {
            return self.url.clone();
        }
        let folder = index.rsplit_once('/').map_or(index, |(folder, _)| folder);
        format!("{folder}/{}", self.url)
    }

    /// Whether it's one this app can install.
    fn reads(&self) -> bool {
        self.manifest.check().is_ok()
            && self.hash.len() == 64
            && self.hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    }
}

impl Index {
    /// The index in `bytes`, less what this app is too old for or doesn't read.
    pub fn read(bytes: &[u8]) -> Result<Index, String> {
        #[derive(Deserialize)]
        struct Rough {
            packages: Vec<serde_json::Value>,
        }
        let rough: Rough = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        let packages = rough
            .packages
            .into_iter()
            .filter_map(|entry| serde_json::from_value::<Published>(entry).ok())
            .filter(Published::reads)
            .collect();
        Ok(Index { packages })
    }

    /// The newest release of each World, by name.
    pub fn worlds(&self) -> Vec<&Published> {
        let mut worlds: Vec<&Published> = self
            .packages
            .iter()
            .filter(|p| p.manifest.holds_world())
            .collect();
        worlds.sort_by_key(|p| std::cmp::Reverse(p.manifest.version));
        let mut slugs = std::collections::BTreeSet::new();
        worlds.retain(|p| slugs.insert(p.manifest.slug.as_str()));
        worlds.sort_by_key(|p| p.manifest.name.to_lowercase());
        worlds
    }

    /// What a Game of `world` is made of: the World last, after what it needs.
    pub fn parts_of<'a>(&'a self, world: &'a Published) -> Vec<&'a Published> {
        // The chooser picks among releases by their paths; here each one's place in the index.
        let candidates = self
            .packages
            .iter()
            .enumerate()
            .filter(|(_, p)| p.manifest.slug != world.manifest.slug)
            .map(|(i, p)| (p.manifest.clone(), PathBuf::from(i.to_string())))
            .collect();
        let chosen = wanderdelve_source::set::choose(candidates, Some(&world.manifest.dependencies));
        chosen
            .iter()
            .filter_map(|path| self.packages.get(path.to_str()?.parse::<usize>().ok()?))
            .chain([world])
            .collect()
    }
}

/// Lays the releases in folder `releases` out in folder `out` to be published: each at
/// `<slug>/<version>.zip`, and the index of them. A version that's there already has to be the
/// same release, since people may have it.
pub fn publish(releases: &Path, out: &Path) -> Result<Index, String> {
    let io = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    let mut zips: Vec<PathBuf> = std::fs::read_dir(releases)
        .map_err(|e| io(releases, e))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "zip"))
        .collect();
    zips.sort();
    // Every release is read before any is laid out, so two of one version are refused whatever
    // their names, and before one of them is found already published.
    let mut read = Vec::new();
    for zip in &zips {
        let shown = zip.display();
        let manifest = Folder::open(zip)
            .and_then(|f| Manifest::read(&f))
            .map_err(|e| format!("{shown}: {e}"))?;
        let hash = hash_of(zip).map_err(|e| format!("{shown}: {e}"))?;
        let url = format!("{}/{}.zip", manifest.slug, manifest.version);
        if read
            .iter()
            .any(|(_, _, _, u): &(&PathBuf, Manifest, String, String)| *u == url)
        {
            return Err(format!(
                "there are two releases of {} {} in {}",
                manifest.slug,
                manifest.version,
                releases.display()
            ));
        }
        read.push((zip, manifest, hash, url));
    }
    let mut index = Index::default();
    for (zip, manifest, hash, url) in read {
        let to = out.join(&url);
        if to.is_file() {
            if hash_of(&to).map_err(|e| format!("{}: {e}", to.display()))? != hash {
                return Err(format!(
                    "another release of {} {} is in {} already: give this one a new version",
                    manifest.slug,
                    manifest.version,
                    out.display()
                ));
            }
        } else {
            let folder = out.join(&manifest.slug);
            std::fs::create_dir_all(&folder).map_err(|e| io(&folder, e))?;
            std::fs::copy(zip, &to).map_err(|e| io(&to, e))?;
        }
        let size = std::fs::metadata(zip).map_err(|e| io(zip, e))?.len();
        index.packages.push(Published {
            manifest,
            hash,
            size,
            url,
        });
    }
    let text = serde_json::to_string_pretty(&index).map_err(|e| e.to_string())?;
    let to = out.join(INDEX);
    std::fs::create_dir_all(out).map_err(|e| io(out, e))?;
    std::fs::write(&to, text + "\n").map_err(|e| io(&to, e))?;
    Ok(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn entry(slug: &str, version: &str, world: bool, needs: &[(&str, &str)]) -> serde_json::Value {
        let needs: Vec<_> = needs
            .iter()
            .map(|(slug, version)| serde_json::json!({"slug": slug, "version": version}))
            .collect();
        let records: &[&str] = if world { &["world"] } else { &[] };
        serde_json::json!({
            "manifest": {
                "slug": slug, "name": slug, "version": version, "format": wanderdelve_source::FORMAT,
                "dependencies": needs,
                "holds": {"records": records, "lands": [], "assets": []},
            },
            "hash": HASH, "size": 10, "url": format!("{slug}/{version}.zip"),
        })
    }

    fn index_of(packages: &[serde_json::Value]) -> Index {
        Index::read(serde_json::json!({ "packages": packages }).to_string().as_bytes()).unwrap()
    }

    #[test]
    fn it_offers_each_world_s_newest_and_what_that_needs() {
        let index = index_of(&[
            entry("ember", "0.1", true, &[]),
            entry("ember", "0.2", true, &[("trees", "0.1")]),
            entry("alder", "0.1", true, &[]),
            entry("trees", "0.1", false, &[("sounds", "0.1")]),
            entry("trees", "0.5", false, &[("sounds", "0.1")]),
            entry("sounds", "0.1", false, &[]),
            entry("stray", "0.1", false, &[]),
        ]);
        let urls = |of: Vec<&Published>| of.iter().map(|p| p.url.clone()).collect::<Vec<_>>();
        let worlds = index.worlds();
        assert_eq!(urls(worlds.clone()), ["alder/0.1.zip", "ember/0.2.zip"]);
        assert_eq!(
            urls(index.parts_of(worlds[1])),
            ["sounds/0.1.zip", "trees/0.5.zip", "ember/0.2.zip"]
        );
    }

    #[test]
    fn what_this_app_cant_install_is_left_out() {
        let mut newer = entry("newer", "0.1", true, &[]);
        let f = wanderdelve_source::FORMAT;
        newer["manifest"]["format"] = format!("{}.{}", f.major, f.minor + 1).into();
        let mut reaching = entry("evil", "0.1", true, &[]);
        reaching["manifest"]["slug"] = "../evil".into();
        let mut unhashed = entry("unhashed", "0.1", true, &[]);
        unhashed["hash"] = "short".into();
        let fine = entry("fine", "0.1", true, &[]);
        let index = index_of(&[newer, reaching, unhashed, serde_json::json!("odd"), fine]);
        assert_eq!(index.packages.len(), 1);
        assert!(Index::read(b"<html>").is_err());
    }

    #[test]
    fn an_address_is_whole_or_goes_from_the_index_s_folder() {
        let mut p = index_of(&[entry("ember", "0.1", true, &[])]).packages.remove(0);
        let index = "https://example.com/packages/index.json";
        assert_eq!(p.address(index), "https://example.com/packages/ember/0.1.zip");
        p.url = "https://elsewhere.example/ember.zip".into();
        assert_eq!(p.address(index), "https://elsewhere.example/ember.zip");
    }

    #[test]
    fn releases_are_laid_out_by_name_and_version_and_a_version_stays_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let (releases, out) = (dir.path().join("releases"), dir.path().join("out"));
        let release = |name: &str| {
            let src = dir.path().join("src");
            let _ = std::fs::remove_dir_all(&src);
            let mut manifest = Manifest::new("small", name);
            manifest.version = "0.1".parse().unwrap();
            wanderdelve_source::Package::new(manifest).write(&src).unwrap();
            wanderdelve_source::release::build(&src).unwrap()
        };
        let first = release("Small");
        first.write_to(&releases).unwrap();
        let index = publish(&releases, &out).unwrap();
        assert_eq!(std::fs::read(out.join("small/0.1.zip")).unwrap(), first.bytes);
        let written = std::fs::read(out.join(INDEX)).unwrap();
        assert_eq!(Index::read(&written).unwrap(), index);
        assert_eq!(index.packages[0].hash, first.hash);
        publish(&releases, &out).expect("the same again is fine");

        let others = dir.path().join("others");
        release("Other").write_to(&others).unwrap();
        assert!(publish(&others, &out).unwrap_err().contains("new version"));
        release("Other").write_to(&releases).unwrap();
        assert!(publish(&releases, &out).unwrap_err().contains("two releases"));
    }
}

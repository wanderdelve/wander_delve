//! A package repo's registry, `registry.json` at its top: every release of the packages it holds,
//! each with its zip's whole address, hash, size and manifest, which names what it depends on. It
//! reads as an index (`index.rs`), so the app takes either. The repo keeps each package in a
//! `TYPE/NAME` folder, such as `worlds/fragment`, and each release is tagged `TYPE/NAME-VERSION`.
//! Where the zips are served is the registry's `address`, so they can be kept anywhere.

use std::path::{Component, Path};

use serde::{Deserialize, Serialize};
use wanderdelve_source::manifest::Manifest;

use crate::index::Published;

/// The registry's file name, at the top of its repo.
pub const REGISTRY: &str = "registry.json";

/// What a release's address is made from: `{tag}` and `{file}` stand for its tag and its zip's
/// name.
pub const TAG: &str = "{tag}";
pub const FILE: &str = "{file}";

/// The folders a package can be kept in, by what it is.
pub const TYPES: &[&str] = &[
    "worlds", "lands", "dungeons", "systems", "kits", "models", "audio",
];

/// A repo's registry.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Registry {
    /// Where its releases are served, with `{tag}` and `{file}` in it, such as
    /// `https://github.com/owner/repo/releases/download/{tag}/{file}`.
    pub address: String,
    pub packages: Vec<Published>,
}

/// Where a package is kept in its repo: its folder's TYPE and NAME.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub kind: String,
    pub name: String,
}

impl Place {
    /// Where the package in folder `package` is kept in the repo at `repo`, refused unless it's a
    /// `TYPE/NAME` folder there, of one of the TYPES, named for the package.
    pub fn of(repo: &Path, package: &Path, manifest: &Manifest) -> Result<Place, String> {
        let shown = package.display();
        let inside = package
            .strip_prefix(repo)
            .map_err(|_| format!("{shown} isn't in the repo at {}", repo.display()))?;
        let parts: Vec<&str> = inside
            .components()
            .filter_map(|c| match c {
                Component::Normal(part) => part.to_str(),
                _ => None,
            })
            .collect();
        let [kind, name] = parts[..] else {
            return Err(format!("{shown} isn't a TYPE/NAME folder at the top of its repo"));
        };
        if !TYPES.contains(&kind) {
            return Err(format!(
                "{kind} isn't a kind of package folder: {}",
                TYPES.join(", ")
            ));
        }
        if name != manifest.slug {
            return Err(format!(
                "{shown} holds {}: its folder is named for it",
                manifest.slug
            ));
        }
        if (kind == "worlds") != manifest.holds_world() {
            return Err(match kind {
                "worlds" => format!("{name} holds no World, so it isn't kept in worlds"),
                _ => format!("{name} holds a World, so it's kept in worlds"),
            });
        }
        Ok(Place {
            kind: kind.into(),
            name: name.into(),
        })
    }

    /// Its release of `version`'s tag: `TYPE/NAME-VERSION`.
    pub fn tag(&self, version: impl std::fmt::Display) -> String {
        format!("{}/{}-{version}", self.kind, self.name)
    }
}

impl Registry {
    /// The registry in `bytes`.
    pub fn read(bytes: &[u8]) -> Result<Registry, String> {
        serde_json::from_slice(bytes).map_err(|e| format!("{REGISTRY}: {e}"))
    }

    /// The registry as it's kept, pretty-printed.
    pub fn text(&self) -> String {
        serde_json::to_string_pretty(self).expect("a registry writes") + "\n"
    }

    /// Lists a release of the package at `place`, refused if a release of that version is listed
    /// already, since people may have it. Gives back what it listed.
    pub fn list(
        &mut self,
        place: &Place,
        manifest: Manifest,
        hash: &str,
        size: u64,
    ) -> Result<&Published, String> {
        let (slug, version) = (&manifest.slug, manifest.version);
        if self
            .packages
            .iter()
            .any(|p| p.manifest.slug == *slug && p.manifest.version == version)
        {
            return Err(format!(
                "{slug} {version} is released already: give it a new version"
            ));
        }
        if !self.address.contains(FILE) {
            return Err(format!("the registry's address has no {FILE} in it"));
        }
        let file = wanderdelve_source::release::file_name(slug, version, hash);
        let url = self
            .address
            .replace(TAG, &place.tag(version))
            .replace(FILE, &file);
        self.packages.push(Published {
            manifest,
            hash: hash.into(),
            size,
            url,
        });
        Ok(self.packages.last().expect("just listed"))
    }
}

#[cfg(test)]
#[path = "registry_tests.rs"]
mod tests;

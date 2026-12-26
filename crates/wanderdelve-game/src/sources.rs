//! Where packages come from: each package's name and the address of the registry that lists its
//! releases (`registry.rs`). The app knows these, not what versions there are, and reads the
//! registries for those. The ones built in are `registries.json` at the top of the repo, till a
//! listing site anyone can add to takes over.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::index::Index;

/// The sources built into the app.
const BUILT_IN: &str = include_str!("../../../registries.json");

/// Each package's name, and the address of its registry.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Sources {
    pub packages: BTreeMap<String, String>,
}

impl Sources {
    /// The sources built into the app.
    pub fn built_in() -> Sources {
        Sources::read(BUILT_IN.as_bytes()).expect("the built-in sources read")
    }

    /// The sources in `bytes`.
    pub fn read(bytes: &[u8]) -> Result<Sources, String> {
        serde_json::from_slice(bytes).map_err(|e| e.to_string())
    }

    /// Packages `slugs`, all listed by the registry at `address`.
    pub fn at(address: &str, slugs: &[&str]) -> Sources {
        let packages = slugs.iter().map(|s| (s.to_string(), address.to_string()));
        Sources {
            packages: packages.collect(),
        }
    }

    /// The registries to read, each once.
    pub fn registries(&self) -> BTreeSet<&str> {
        self.packages.values().map(String::as_str).collect()
    }

    /// Every release the registries list, read with `fetch`, as one index: of each registry, only
    /// the packages it's the source of, each with its zip's whole address. Fails if a registry
    /// can't be read, since a World may need what it lists.
    pub fn gather(&self, fetch: &dyn Fn(&str) -> Result<Vec<u8>, String>) -> Result<Index, String> {
        let mut index = Index::default();
        for address in self.registries() {
            let bytes = fetch(address).map_err(|e| format!("{address}: {e}"))?;
            let listed = Index::read(&bytes).map_err(|e| format!("what's at {address} doesn't read: {e}"))?;
            for mut release in listed.packages {
                if self.packages.get(&release.manifest.slug).map(String::as_str) != Some(address) {
                    continue;
                }
                release.url = release.address(address);
                index.packages.push(release);
            }
        }
        Ok(index)
    }
}

#[cfg(test)]
#[path = "sources_tests.rs"]
mod tests;

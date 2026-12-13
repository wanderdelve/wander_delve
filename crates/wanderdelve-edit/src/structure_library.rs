//! The structures there are to place, as the old browser editor's library listed them
//! (`client/src/create/library.js`): the latest version of each structure in the Land's package and
//! the packages it reads, by its collection, a variant set's structures one tile. Structures in a
//! collection with the same `variantSet` are variants of each other.

use std::collections::BTreeMap;

use serde_json::{Map, Value};
use wanderdelve_source::records::Records;

use crate::Editing;
use crate::growing::{Shelf, Tile};

/// The records structures' collections are, `{id, name}`.
const COLLECTIONS: &str = "structure-collections";
/// The shelf a structure in no collection goes on.
const OTHER: &str = "other";

impl Editing {
    /// The structures there are to place, each package's collections in order of name, the Land's
    /// own package's first. A tile's kinds name structures as `place_structure` takes them: the
    /// package's own by id, another's as `<package>:<id>`. Older versions aren't listed.
    pub fn structure_library(&mut self) -> Result<Vec<Shelf>, String> {
        let slug = self.slug().to_string();
        let mut shelves = shelves_of(&slug, &self.package.records, "");
        let others: Vec<_> = self
            .surface
            .as_ref()
            .and_then(|s| s.set.as_ref())
            .map(|set| {
                set.members()
                    .iter()
                    .filter(|m| m.slug() != slug)
                    .map(|m| (m.slug().to_string(), m.folder.clone()))
                    .collect()
            })
            .unwrap_or_default();
        for (from, folder) in others {
            if !self.plans.others.contains_key(&from) {
                let records = Records::read(&folder, "records").map_err(|e| format!("{from}: {e}"))?;
                self.plans.others.insert(from.clone(), records);
            }
            shelves.extend(shelves_of(&from, &self.plans.others[&from], &format!("{from}:")));
        }
        Ok(shelves)
    }
}

/// Package `slug`'s structures on its shelves, each kind named with `prefix`.
fn shelves_of(slug: &str, records: &Records, prefix: &str) -> Vec<Shelf> {
    let collection_name = |id: &str| -> String {
        records
            .get(COLLECTIONS, id)
            .and_then(|c| c.get("name"))
            .and_then(Value::as_str)
            .unwrap_or(id)
            .to_string()
    };
    let text = |r: &Map<String, Value>, key: &str| -> Option<String> {
        r.get(key)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    // Each collection's tiles, by its name; a variant set's by the set's name.
    let mut shelves: BTreeMap<String, BTreeMap<(String, bool), Tile>> = BTreeMap::new();
    for (id, r) in records.of("structures") {
        if text(r, "revisionOf").is_some() {
            continue;
        }
        let collection = text(r, "collection").map_or_else(|| OTHER.to_string(), |c| collection_name(&c));
        let kind = format!("{prefix}{id}");
        let tiles = shelves.entry(collection).or_default();
        match text(r, "variantSet") {
            Some(set) => {
                let tile = tiles.entry((set.clone(), true)).or_insert_with(|| Tile {
                    name: set,
                    kinds: Vec::new(),
                });
                tile.kinds.push(kind);
            }
            None => {
                let name = text(r, "name").unwrap_or_else(|| id.to_string());
                tiles.insert(
                    (format!("{name}\0{id}"), false),
                    Tile {
                        name,
                        kinds: vec![kind],
                    },
                );
            }
        }
    }
    shelves
        .into_iter()
        .map(|(name, tiles)| {
            let mut tiles: Vec<Tile> = tiles.into_values().collect();
            for t in &mut tiles {
                t.kinds.sort();
            }
            tiles.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.kinds.cmp(&b.kinds)));
            Shelf {
                name,
                package: slug.to_string(),
                tiles,
            }
        })
        .collect()
}

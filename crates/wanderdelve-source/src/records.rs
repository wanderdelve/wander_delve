//! Records: JSON objects a file each, `<kind>/<id>.json` under a records folder (the package's
//! `records/`, or a Land's). An id may have folders in it: `items/custom_items/iron-ring.json` is item
//! `custom_items/iron-ring`.
//!
//! Records are kept as JSON values, fields in their order, so a field this app doesn't know still
//! comes back out as it went in. Writing leaves alone each file that's already as it would be written.

use crate::files::Folder;
use crate::{Error, pretty};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

const EXT: &str = ".json";

/// A records folder's records, by kind and then id.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Records {
    kinds: BTreeMap<String, BTreeMap<String, Map<String, Value>>>,
}

impl Records {
    /// The records under folder `dir` of the package; none when it hasn't got the folder.
    pub fn read(folder: &Folder, dir: &str) -> Result<Self, Error> {
        // A release keeps its records in its records file instead.
        if let Some(contents) = folder.release_contents() {
            let contents = contents?;
            if dir == "records" {
                return Ok(contents.records.clone());
            }
            let land = dir
                .strip_prefix("lands/")
                .and_then(|d| d.strip_suffix("/records"));
            return Ok(land
                .and_then(|key| contents.lands.get(key))
                .map(|(_, records)| records.clone())
                .unwrap_or_default());
        }
        let mut out = Records::default();
        for kind in folder.folders(dir)? {
            if !is_word(&kind) {
                return Err(Error::Name(format!("{dir}/{kind}")));
            }
            for file in folder.walk(&format!("{dir}/{kind}"))? {
                let path = format!("{dir}/{kind}/{file}");
                let id = file
                    .strip_suffix(EXT)
                    .filter(|id| is_id(id))
                    .ok_or_else(|| Error::Name(path.clone()))?;
                let bytes = folder.read(&path)?.expect("a file just listed is there");
                let value: Value =
                    serde_json::from_slice(&bytes).map_err(|e| Error::Json(path.clone(), e))?;
                let Value::Object(record) = value else {
                    return Err(Error::Invalid(path, "a record is a JSON object".to_string()));
                };
                out.kinds
                    .entry(kind.clone())
                    .or_default()
                    .insert(id.to_string(), record);
            }
        }
        Ok(out)
    }

    /// Writes every record under folder `dir`, leaving alone the files already as they'd be written,
    /// and takes away the files of records it no longer has.
    pub fn write(&self, folder: &Folder, dir: &str) -> Result<(), Error> {
        for kind in folder.folders(dir)? {
            for file in folder.walk(&format!("{dir}/{kind}"))? {
                let gone = file
                    .strip_suffix(EXT)
                    .is_none_or(|id| self.get(&kind, id).is_none());
                if gone {
                    folder.remove(&format!("{dir}/{kind}/{file}"))?;
                }
            }
        }
        folder.prune(dir)?;
        for (kind, ids) in &self.kinds {
            for (id, record) in ids {
                let path = format!("{dir}/{kind}/{id}{EXT}");
                let bytes = pretty(&Value::Object(record.clone()));
                if folder.read(&path)?.as_deref() != Some(&bytes[..]) {
                    folder.write(&path, &bytes)?;
                }
            }
        }
        Ok(())
    }

    pub fn get(&self, kind: &str, id: &str) -> Option<&Map<String, Value>> {
        self.kinds.get(kind)?.get(id)
    }

    pub fn get_mut(&mut self, kind: &str, id: &str) -> Option<&mut Map<String, Value>> {
        self.kinds.get_mut(kind)?.get_mut(id)
    }

    /// Puts a record in, in place of any with its kind and id.
    pub fn insert(&mut self, kind: &str, id: &str, record: Map<String, Value>) -> Result<(), Error> {
        if !is_word(kind) {
            return Err(Error::Name(kind.to_string()));
        }
        if !is_id(id) {
            return Err(Error::Name(format!("{kind}/{id}")));
        }
        self.kinds
            .entry(kind.to_string())
            .or_default()
            .insert(id.to_string(), record);
        Ok(())
    }

    /// Takes a record out, giving it back.
    pub fn remove(&mut self, kind: &str, id: &str) -> Option<Map<String, Value>> {
        let ids = self.kinds.get_mut(kind)?;
        let out = ids.remove(id);
        if ids.is_empty() {
            self.kinds.remove(kind);
        }
        out
    }

    /// The kinds it has records of, in order.
    pub fn kinds(&self) -> impl Iterator<Item = &str> {
        self.kinds.keys().map(String::as_str)
    }

    /// A kind's records, by id in order.
    pub fn of(&self, kind: &str) -> impl Iterator<Item = (&str, &Map<String, Value>)> {
        self.kinds
            .get(kind)
            .into_iter()
            .flatten()
            .map(|(id, r)| (id.as_str(), r))
    }

    pub fn len(&self) -> usize {
        self.kinds.values().map(BTreeMap::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.kinds.is_empty()
    }
}

/// A kind, or one part of an id: lowercase letters, digits, `-` and `_`, starting with a letter or
/// digit.
pub fn is_word(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && word
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
}

/// An id: words joined by `/`.
pub fn is_id(id: &str) -> bool {
    id.split('/').all(is_word)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn object(v: Value) -> Map<String, Value> {
        match v {
            Value::Object(m) => m,
            _ => panic!("not an object"),
        }
    }

    fn folder() -> (tempfile::TempDir, Folder) {
        let dir = tempfile::tempdir().unwrap();
        let f = Folder::open(dir.path()).unwrap();
        (dir, f)
    }

    #[test]
    fn round_trips_with_fields_in_order() {
        let (_dir, f) = folder();
        let mut r = Records::default();
        r.insert(
            "npcs",
            "warden-elsa",
            object(json!({"id": "warden-elsa", "name": "Elsa", "a": 1})),
        )
        .unwrap();
        r.insert(
            "items",
            "custom_items/iron-ring",
            object(json!({"z": [1, 2], "id": "x"})),
        )
        .unwrap();
        r.write(&f, "records").unwrap();
        let text = String::from_utf8(f.read("records/npcs/warden-elsa.json").unwrap().unwrap()).unwrap();
        assert_eq!(
            text,
            "{\n  \"id\": \"warden-elsa\",\n  \"name\": \"Elsa\",\n  \"a\": 1\n}\n"
        );
        assert!(
            f.read("records/items/custom_items/iron-ring.json")
                .unwrap()
                .is_some()
        );
        let back = Records::read(&f, "records").unwrap();
        assert_eq!(back, r);
        assert_eq!(back.kinds().collect::<Vec<_>>(), vec!["items", "npcs"]);
        assert_eq!(
            back.of("items").map(|(id, _)| id).collect::<Vec<_>>(),
            vec!["custom_items/iron-ring"]
        );
        assert_eq!(back.len(), 2);
    }

    #[test]
    fn writing_leaves_unchanged_files_and_takes_away_removed_ones() {
        let (_dir, f) = folder();
        let mut r = Records::default();
        r.insert("lore", "a", object(json!({"id": "a"}))).unwrap();
        r.insert("lore", "b", object(json!({"id": "b"}))).unwrap();
        r.write(&f, "records").unwrap();
        let a = f.root().join("records/lore/a.json");
        let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        std::fs::File::options()
            .write(true)
            .open(&a)
            .unwrap()
            .set_modified(old)
            .unwrap();
        f.write("records/lore/stray.json", b"{}").unwrap();
        r.remove("lore", "b").unwrap();
        r.write(&f, "records").unwrap();
        assert_eq!(std::fs::metadata(&a).unwrap().modified().unwrap(), old);
        assert_eq!(f.walk("records").unwrap(), vec!["lore/a.json"]);
        assert!(r.remove("lore", "a").is_some());
        assert!(r.is_empty());
    }

    #[test]
    fn a_package_without_records_has_none() {
        let (_dir, f) = folder();
        assert!(Records::read(&f, "records").unwrap().is_empty());
    }

    #[test]
    fn bad_records_are_refused() {
        let (_dir, f) = folder();
        f.write("records/lore/a.json", b"[1]").unwrap();
        assert!(matches!(Records::read(&f, "records"), Err(Error::Invalid(..))));
        f.write("records/lore/a.json", b"{").unwrap();
        assert!(matches!(Records::read(&f, "records"), Err(Error::Json(..))));
        f.remove("records/lore/a.json").unwrap();
        f.write("records/lore/a.txt", b"{}").unwrap();
        assert!(matches!(Records::read(&f, "records"), Err(Error::Name(..))));
        f.remove("records/lore/a.txt").unwrap();
        f.write("records/_x/a.json", b"{}").unwrap();
        assert!(matches!(Records::read(&f, "records"), Err(Error::Name(..))));
        let mut r = Records::default();
        assert!(r.insert("lore", "a/../b", Map::new()).is_err());
        assert!(r.insert("lore", "", Map::new()).is_err());
        assert!(r.insert("Lore", "a", Map::new()).is_err());
        assert!(r.insert("lore", "a.b", Map::new()).is_err());
    }
}

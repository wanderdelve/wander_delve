//! Records: JSON objects a file each, `<kind>/<id>.json` under a records folder (the package's
//! `records/`, or a Land's). An id may have folders in it: `items/custom_items/iron-ring.json` is item
//! `custom_items/iron-ring`.
//!
//! Records are kept as JSON values, fields in their order, so a field this app doesn't know still
//! comes back out as it went in. Writing leaves alone each file that's already as it would be written.
//!
//! Each record's file ends with its stamp, `$written` (see `written`): read, it's kept beside the
//! record, not in it; written, it's kept while the record's the same and made fresh once it changes.

use crate::files::Folder;
use crate::written::{self, Written};
use crate::{Error, pretty};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

const EXT: &str = ".json";

/// One record: its fields, in order.
pub type Record = Map<String, Value>;

/// A records folder's records, by kind and then id. Two are equal when their records are, whatever
/// their stamps.
#[derive(Debug, Clone, Default)]
pub struct Records {
    kinds: BTreeMap<String, BTreeMap<String, Map<String, Value>>>,
    /// Each record's stamp, as it was read, by kind and id.
    written: BTreeMap<(String, String), Written>,
}

impl PartialEq for Records {
    fn eq(&self, other: &Self) -> bool {
        self.kinds == other.kinds
    }
}

impl Records {
    /// The records under folder `dir` of the package; none when it hasn't got the folder.
    pub fn read(folder: &Folder, dir: &str) -> Result<Self, Error> {
        // A release keeps its records in its records file instead.
        if let Some(contents) = folder.release_contents() {
            return Ok(contents?.records_in(dir));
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
                let Value::Object(mut record) = value else {
                    return Err(Error::Invalid(path, "a record is a JSON object".to_string()));
                };
                let stamp = written::take(&mut record);
                out.written
                    .insert((kind.clone(), id.to_string()), Written::of(stamp, &record));
                out.kinds
                    .entry(kind.clone())
                    .or_default()
                    .insert(id.to_string(), record);
            }
        }
        Ok(out)
    }

    /// The records of kind `kind` under folder `dir` of the package, by id in order, reading no
    /// other kind's; none when it hasn't got them.
    pub fn read_kind(folder: &Folder, dir: &str, kind: &str) -> Result<Vec<(String, Record)>, Error> {
        if let Some(contents) = folder.release_contents() {
            let texts = contents?.texts_in(dir);
            return Ok(texts.of(kind).map(|(id, r)| (id.to_string(), r)).collect());
        }
        if !folder.folders(dir)?.iter().any(|k| k == kind) {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for file in folder.walk(&format!("{dir}/{kind}"))? {
            let path = format!("{dir}/{kind}/{file}");
            let Some(id) = file.strip_suffix(EXT).filter(|id| is_id(id)) else {
                return Err(Error::Name(path));
            };
            let bytes = folder.read(&path)?.expect("a file just listed is there");
            let value: Value = serde_json::from_slice(&bytes).map_err(|e| Error::Json(path.clone(), e))?;
            let Value::Object(mut record) = value else {
                return Err(Error::Invalid(path, "a record is a JSON object".to_string()));
            };
            written::take(&mut record);
            out.push((id.to_string(), record));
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
                let there = folder.read(&path)?;
                let held = self.written.get(&(kind.clone(), id.clone()));
                let bytes = pretty(&written::to_write(record, there.as_deref(), held));
                if there.as_deref() != Some(&bytes[..]) {
                    folder.write(&path, &bytes)?;
                }
            }
        }
        Ok(())
    }

    /// A record's stamp, as it was read: which build last wrote it, and when.
    pub fn written(&self, kind: &str, id: &str) -> Option<&Map<String, Value>> {
        self.written
            .get(&(kind.to_string(), id.to_string()))
            .and_then(|w| w.stamp.as_ref())
    }

    /// Sets the stamp a record was read with, as a release's records file keeps it apart.
    pub fn set_written(&mut self, kind: &str, id: &str, stamp: Map<String, Value>) {
        if let Some(record) = self.get(kind, id) {
            let w = Written::of(Some(stamp), record);
            self.written.insert((kind.to_string(), id.to_string()), w);
        }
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
        self.written.remove(&(kind.to_string(), id.to_string()));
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

/// Records kept as their JSON text, by kind and then id, each parsed as it's asked for: what a
/// game keeps of records it reads once, a tenth the size of `Records`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Texts {
    kinds: BTreeMap<String, BTreeMap<String, Box<str>>>,
}

impl Texts {
    /// The records under folder `dir` of the package, as `Records::read` reads them; a release's
    /// are its records file's own, shared.
    pub fn read(folder: &Folder, dir: &str) -> Result<std::sync::Arc<Self>, Error> {
        if let Some(stored) = folder.release_contents() {
            return Ok(stored?.texts_in(dir));
        }
        Ok(std::sync::Arc::new(Texts::from(&Records::read(folder, dir)?)))
    }

    /// Puts in record `id` of kind `kind` as `json`, the text of a JSON object.
    pub(crate) fn insert(&mut self, kind: &str, id: &str, json: &str) {
        self.kinds
            .entry(kind.to_string())
            .or_default()
            .insert(id.to_string(), json.into());
    }

    pub fn get(&self, kind: &str, id: &str) -> Option<Map<String, Value>> {
        self.kinds.get(kind)?.get(id).map(|json| parse(json))
    }

    /// A kind's records, by id in order.
    pub fn of(&self, kind: &str) -> impl Iterator<Item = (&str, Map<String, Value>)> {
        self.kinds
            .get(kind)
            .into_iter()
            .flatten()
            .map(|(id, json)| (id.as_str(), parse(json)))
    }

    /// The kinds it has records of, in order.
    pub fn kinds(&self) -> impl Iterator<Item = &str> {
        self.kinds.keys().map(String::as_str)
    }

    /// A kind's records' ids, in order, without reading the records.
    pub fn ids(&self, kind: &str) -> impl Iterator<Item = &str> {
        self.kinds
            .get(kind)
            .into_iter()
            .flatten()
            .map(|(id, _)| id.as_str())
    }

    /// Its records, read, their stamps from `written` by kind and id: one without a stamp there
    /// has none, and is written without one while it's the same.
    pub(crate) fn records(&self, written: &BTreeMap<(String, String), Map<String, Value>>) -> Records {
        let mut out = Records::default();
        for (kind, ids) in &self.kinds {
            for (id, json) in ids {
                let ids = out.kinds.entry(kind.clone()).or_default();
                let record = parse(json);
                let key = (kind.clone(), id.clone());
                let stamp = written.get(&key).cloned();
                out.written.insert(key, Written::of(stamp, &record));
                ids.insert(id.clone(), record);
            }
        }
        out
    }
}

impl From<&Records> for Texts {
    fn from(records: &Records) -> Self {
        let mut out = Texts::default();
        for (kind, ids) in &records.kinds {
            for (id, record) in ids {
                out.insert(kind, id, &serde_json::to_string(record).unwrap_or_default());
            }
        }
        out
    }
}

/// A JSON object's text, parsed; empty for text that isn't one, which a `Texts` never holds.
fn parse(json: &str) -> Map<String, Value> {
    serde_json::from_str(json).unwrap_or_default()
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
        assert!(
            text.starts_with(
                "{\n  \"id\": \"warden-elsa\",\n  \"name\": \"Elsa\",\n  \"a\": 1,\n  \"$written\": {\n    \"build\": "
            ),
            "{text}"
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
    fn a_stamp_is_read_apart_and_kept_till_the_record_changes() {
        let (_dir, f) = folder();
        let stamped = "{\n  \"name\": \"Elsa\",\n  \"$written\": {\n    \"build\": \"0.0.1+old\",\n    \"at\": \"2026-01-01T00:00:00Z\"\n  }\n}\n";
        f.write("records/npcs/elsa.json", stamped.as_bytes()).unwrap();
        f.write("records/npcs/bo.json", b"{\n  \"name\": \"Bo\"\n}\n")
            .unwrap();
        let mut r = Records::read(&f, "records").unwrap();
        assert_eq!(r.get("npcs", "elsa").unwrap(), &object(json!({"name": "Elsa"})));
        assert_eq!(r.written("npcs", "elsa").unwrap()["build"], "0.0.1+old");
        assert!(r.written("npcs", "bo").is_none());

        // Unchanged, both files stay as they were, the one without a stamp too.
        r.write(&f, "records").unwrap();
        assert_eq!(
            f.read("records/npcs/elsa.json").unwrap().unwrap(),
            stamped.as_bytes()
        );
        assert_eq!(
            f.read("records/npcs/bo.json").unwrap().unwrap(),
            b"{\n  \"name\": \"Bo\"\n}\n"
        );

        // Changed, it gets this build's stamp.
        r.get_mut("npcs", "elsa")
            .unwrap()
            .insert("level".into(), json!(3));
        r.write(&f, "records").unwrap();
        let back = Records::read(&f, "records").unwrap();
        assert_ne!(
            back.written("npcs", "elsa").unwrap()["at"],
            "2026-01-01T00:00:00Z"
        );
        assert_eq!(back.get("npcs", "elsa").unwrap()["level"], 3);

        // Written to a fresh folder, an unchanged record keeps the stamp it was read with, or
        // its having none.
        let (_other, g) = folder();
        let mut moved = Records::read(&f, "records").unwrap();
        moved.write(&g, "records").unwrap();
        assert_eq!(
            g.read("records/npcs/bo.json").unwrap().unwrap(),
            b"{\n  \"name\": \"Bo\"\n}\n"
        );
        let (_third, h) = folder();
        moved.set_written("npcs", "bo", object(json!({"build": "0.0.2+mid", "at": "t"})));
        moved.write(&h, "records").unwrap();
        let back = Records::read(&h, "records").unwrap();
        assert_eq!(back.written("npcs", "bo").unwrap()["build"], "0.0.2+mid");
        assert_eq!(back.written("npcs", "elsa"), moved.written("npcs", "elsa"));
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

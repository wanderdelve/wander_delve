//! Assets: files read as they are, such as object definitions, baked meshes, music and icons,
//! each with a JSON metadata file beside it. Under `assets/<kind>/`, `<id>.json` is asset `<id>`'s
//! metadata, which names its file in `file`, in the same folder and usually named from the id
//! (`barrel.json` names `barrel.object.json`). An id may have folders in it, as a record's may.
//! Every other file there is some asset's file.
//!
//! Metadata is kept as JSON values, fields in their order, as records are; files as their bytes.
//! Writing leaves alone each file that's already as it would be written.

use crate::files::Folder;
use crate::records::{is_id, is_word};
use crate::written::{self, Written};
use crate::{Error, pretty};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const DIR: &str = "assets";
const EXT: &str = ".json";

/// One asset: its metadata, and its file's name and bytes. Two are equal when those are, whatever
/// their stamps.
#[derive(Debug, Clone)]
pub struct Asset {
    pub meta: Map<String, Value>,
    /// Its file's name, in the folder its metadata's in.
    pub file: String,
    pub bytes: Vec<u8>,
    /// Its metadata's stamp as it was read: which build last wrote it, and when.
    pub written: Option<Written>,
}

impl PartialEq for Asset {
    fn eq(&self, other: &Self) -> bool {
        (&self.meta, &self.file, &self.bytes) == (&other.meta, &other.file, &other.bytes)
    }
}

impl Asset {
    /// An asset with metadata `meta`, whose `file` gets set to `file`, holding `bytes`.
    pub fn new(mut meta: Map<String, Value>, file: &str, bytes: Vec<u8>) -> Self {
        meta.insert("file".into(), Value::String(file.into()));
        Asset {
            meta,
            file: file.into(),
            bytes,
            written: None,
        }
    }
}

/// A package's assets, by kind and then id.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Assets {
    kinds: BTreeMap<String, BTreeMap<String, Asset>>,
}

/// Whether a file's name is a metadata file's: `<id>.json`.
fn is_meta(name: &str) -> bool {
    name.strip_suffix(EXT).is_some_and(is_id)
}

/// The folder an asset's files are in, from the package: `assets/objects/trees` for `trees/oak`.
fn folder_of(kind: &str, id: &str) -> String {
    match id.rsplit_once('/') {
        Some((dirs, _)) => format!("{DIR}/{kind}/{dirs}"),
        None => format!("{DIR}/{kind}"),
    }
}

/// An asset found, without its file read: its id, metadata, its file's name, and the file's path
/// in the package.
#[derive(Debug, Clone, PartialEq)]
pub struct Listed {
    pub id: String,
    pub meta: Map<String, Value>,
    pub file: String,
    pub path: String,
    /// Its metadata's stamp, kept apart from the metadata.
    pub written: Option<Map<String, Value>>,
}

impl Listed {
    /// What things name it by, kind `kind` being its own: a sound's recordings by the `sound`
    /// their metadata says they're of, or by their own id where it says none; any other asset by
    /// its id.
    pub fn name(&self, kind: &str) -> &str {
        match (kind, self.meta.get("sound").and_then(Value::as_str)) {
            ("sounds", Some(sound)) => sound,
            _ => &self.id,
        }
    }
}

/// The package's assets of kind `kind`, their metadata read and checked but not their files; none
/// when it hasn't got the kind.
pub fn list(folder: &Folder, kind: &str) -> Result<Vec<Listed>, Error> {
    if let Some(contents) = folder.release_contents() {
        return released(folder, &*contents?, kind, true);
    }
    let files = folder.walk(&format!("{DIR}/{kind}"))?;
    let out = listed(folder, kind, &files)?;
    let named: BTreeSet<&str> = out.iter().map(|l| l.path.as_str()).collect();
    for file in &files {
        let path = format!("{DIR}/{kind}/{file}");
        if !is_meta(file) && !named.contains(path.as_str()) {
            return Err(Error::Invalid(path, "no asset's metadata names it".into()));
        }
    }
    Ok(out)
}

/// The package's assets of kind `kind` whose ids have no folders in them, as `list` gives them,
/// leaving the rest of the kind's files unread and unchecked.
pub fn list_top(folder: &Folder, kind: &str) -> Result<Vec<Listed>, Error> {
    if let Some(contents) = folder.release_contents() {
        return released(folder, &*contents?, kind, false);
    }
    let files = folder.files(&format!("{DIR}/{kind}"))?;
    listed(folder, kind, &files)
}

/// The variant set an object asset's metadata puts it in, `<collection>/<set>`, as biomes and
/// placements name a set within its package; None for one in no set.
pub fn set_name(meta: &Map<String, Value>) -> Option<String> {
    let field = |f: &str| meta.get(f).and_then(Value::as_str);
    Some(format!("{}/{}", field("collection")?, field("set")?))
}

/// Asset `id` of kind `kind`'s metadata, or None where the package hasn't got it: from beside its
/// file in a package's source, from the records file in a release.
pub fn meta(folder: &Folder, kind: &str, id: &str) -> Result<Option<Map<String, Value>>, Error> {
    if !is_word(kind) || !is_id(id) {
        return Err(Error::Name(format!("{DIR}/{kind}/{id}")));
    }
    if let Some(contents) = folder.release_contents() {
        return Ok(contents?.meta(kind, id));
    }
    let path = format!("{DIR}/{kind}/{id}{EXT}");
    let Some(bytes) = folder.read(&path)? else {
        return Ok(None);
    };
    match serde_json::from_slice(&bytes).map_err(|e| Error::Json(path.clone(), e))? {
        Value::Object(mut meta) => {
            written::take(&mut meta);
            Ok(Some(meta))
        }
        _ => Err(Error::Invalid(path, "metadata is a JSON object".into())),
    }
}

/// Asset `id` of kind `kind` in a package, its file read, or None where it hasn't one.
pub fn read_one(folder: &Folder, kind: &str, id: &str) -> Result<Option<Asset>, Error> {
    let Some(meta) = meta(folder, kind, id)? else {
        return Ok(None);
    };
    let Some(file) = meta.get("file").and_then(Value::as_str).map(str::to_string) else {
        return Err(Error::Invalid(
            format!("{DIR}/{kind}/{id}{EXT}"),
            "it names no file".into(),
        ));
    };
    let path = format!("{}/{file}", folder_of(kind, id));
    match folder.read(&path)? {
        Some(bytes) => Ok(Some(Asset {
            meta,
            file,
            bytes,
            written: None,
        })),
        None => Err(Error::Invalid(path, "its asset's file isn't there".into())),
    }
}

/// A release's assets of kind `kind`, from its records file, all or only those whose ids have no
/// folders in them; each has to name a file the release has.
fn released(
    folder: &Folder,
    contents: &crate::release_db::Stored,
    kind: &str,
    all: bool,
) -> Result<Vec<Listed>, Error> {
    if !is_word(kind) {
        return Err(Error::Name(format!("{DIR}/{kind}")));
    }
    let mut out = Vec::new();
    for (id, meta, written) in contents.assets(kind) {
        if !all && id.contains('/') {
            continue;
        }
        let file = meta
            .get("file")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let path = format!("{}/{file}", folder_of(kind, id));
        let dir = path.rsplit_once('/').map_or("", |(d, _)| d);
        if !folder.files(dir)?.contains(&file) {
            return Err(Error::Invalid(
                format!("{DIR}/{kind}/{id}"),
                format!("names {file}, which isn't there"),
            ));
        }
        out.push(Listed {
            id: id.to_string(),
            meta,
            file,
            path,
            written,
        });
    }
    Ok(out)
}

/// The assets whose metadata is among `files`, each a path under the kind's folder, checking each
/// names a file of its own among them.
fn listed(folder: &Folder, kind: &str, files: &[String]) -> Result<Vec<Listed>, Error> {
    if !is_word(kind) {
        return Err(Error::Name(format!("{DIR}/{kind}")));
    }
    let all: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let mut out = Vec::new();
    for file in files {
        let Some(id) = file.strip_suffix(EXT).filter(|id| is_id(id)) else {
            continue;
        };
        let path = format!("{DIR}/{kind}/{file}");
        let bytes = folder.read(&path)?.expect("a file just listed is there");
        let value: Value = serde_json::from_slice(&bytes).map_err(|e| Error::Json(path.clone(), e))?;
        let Value::Object(mut meta) = value else {
            return Err(Error::Invalid(path, "metadata is a JSON object".into()));
        };
        let stamp = written::take(&mut meta);
        let name = meta
            .get("file")
            .and_then(Value::as_str)
            .filter(|f| crate::files::is_name(f) && !is_meta(f))
            .ok_or_else(|| Error::Invalid(path.clone(), "names no file of its own in `file`".into()))?
            .to_string();
        let at = format!("{}/{name}", folder_of(kind, id));
        let within = at.strip_prefix(&format!("{DIR}/{kind}/")).unwrap_or(&at);
        if !all.contains(within) {
            return Err(Error::Invalid(path, format!("names {name}, which isn't there")));
        }
        out.push(Listed {
            id: id.to_string(),
            meta,
            file: name,
            path: at,
            written: stamp,
        });
    }
    Ok(out)
}

impl Assets {
    /// The package's assets; none when it hasn't got the folder.
    pub fn read(folder: &Folder) -> Result<Self, Error> {
        let kinds = folder.folders(DIR)?;
        Self::read_kinds(folder, &kinds.iter().map(String::as_str).collect::<Vec<_>>())
    }

    /// The package's assets of kinds `kinds` alone, files and all.
    pub fn read_kinds(folder: &Folder, kinds: &[&str]) -> Result<Self, Error> {
        let mut out = Assets::default();
        for kind in kinds {
            let listed = list(folder, kind)?;
            for l in listed {
                let bytes = folder.read(&l.path)?.expect("a file just listed is there");
                out.kinds.entry(kind.to_string()).or_default().insert(
                    l.id,
                    Asset {
                        written: Some(Written::of(l.written, &l.meta)),
                        meta: l.meta,
                        file: l.file,
                        bytes,
                    },
                );
            }
        }
        Ok(out)
    }

    /// Writes every asset, leaving alone the files already as they'd be written, and takes away
    /// the files no asset has.
    pub fn write(&self, folder: &Folder) -> Result<(), Error> {
        let mut keep = BTreeSet::new();
        for (kind, ids) in &self.kinds {
            for (id, asset) in ids {
                keep.insert(format!("{DIR}/{kind}/{id}{EXT}"));
                keep.insert(format!("{}/{}", folder_of(kind, id), asset.file));
            }
        }
        for kind in folder.folders(DIR)? {
            for file in folder.walk(&format!("{DIR}/{kind}"))? {
                let path = format!("{DIR}/{kind}/{file}");
                if !keep.contains(&path) {
                    folder.remove(&path)?;
                }
            }
        }
        folder.prune(DIR)?;
        for (kind, ids) in &self.kinds {
            for (id, asset) in ids {
                let mut meta = asset.meta.clone();
                meta.insert("file".into(), Value::String(asset.file.clone()));
                let meta_path = format!("{DIR}/{kind}/{id}{EXT}");
                let there = folder.read(&meta_path)?;
                let meta = written::to_write(&meta, there.as_deref(), asset.written.as_ref());
                let files = [
                    (meta_path, pretty(&meta)),
                    (
                        format!("{}/{}", folder_of(kind, id), asset.file),
                        asset.bytes.clone(),
                    ),
                ];
                for (path, bytes) in files {
                    if folder.read(&path)?.as_deref() != Some(&bytes[..]) {
                        folder.write(&path, &bytes)?;
                    }
                }
            }
        }
        Ok(())
    }

    pub fn get(&self, kind: &str, id: &str) -> Option<&Asset> {
        self.kinds.get(kind)?.get(id)
    }

    /// Adds asset `id` of `kind`, in place of any it had. Its file can't be another asset's
    /// metadata.
    pub fn insert(&mut self, kind: &str, id: &str, asset: Asset) -> Result<(), Error> {
        let path = format!("{}/{}", folder_of(kind, id), asset.file);
        if !is_word(kind) || !is_id(id) || !crate::files::is_name(&asset.file) {
            return Err(Error::Name(path));
        }
        if is_meta(&asset.file) {
            return Err(Error::Invalid(
                path,
                "an asset's file can't be named as metadata is".into(),
            ));
        }
        self.kinds
            .entry(kind.to_string())
            .or_default()
            .insert(id.to_string(), asset);
        Ok(())
    }

    /// The assets of `kind`, by id, in order.
    pub fn of(&self, kind: &str) -> impl Iterator<Item = (&str, &Asset)> {
        self.kinds
            .get(kind)
            .into_iter()
            .flat_map(|ids| ids.iter().map(|(id, a)| (id.as_str(), a)))
    }

    pub fn len(&self) -> usize {
        self.kinds.values().map(BTreeMap::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_objects_set_is_named_by_its_collection_and_set() {
        let named = meta(json!({"collection": "trees", "set": "great oak"}));
        assert_eq!(set_name(&named).as_deref(), Some("trees/great oak"));
        assert_eq!(set_name(&meta(json!({"collection": "trees"}))), None);
        assert_eq!(set_name(&meta(json!({}))), None);
    }
    use serde_json::json;

    fn meta(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    fn folder() -> (tempfile::TempDir, Folder) {
        let dir = tempfile::tempdir().unwrap();
        let f = Folder::open(dir.path()).unwrap();
        (dir, f)
    }

    #[test]
    fn round_trips_each_file_beside_its_metadata() {
        let (_dir, f) = folder();
        let mut assets = Assets::default();
        let barrel = Asset::new(
            meta(json!({"name": "Barrel", "tags": ["wood"]})),
            "barrel.object.json",
            b"{\"pieces\": []}\n".to_vec(),
        );
        assets.insert("objects", "barrel", barrel).unwrap();
        let oak = Asset::new(meta(json!({"name": "Oak"})), "oak.object.json", b"{}".to_vec());
        assets.insert("objects", "trees/oak", oak).unwrap();
        assets.write(&f).unwrap();
        let text = String::from_utf8(f.read("assets/objects/barrel.json").unwrap().unwrap()).unwrap();
        assert!(
            text.starts_with(
                "{\n  \"name\": \"Barrel\",\n  \"tags\": [\"wood\"],\n  \"file\": \"barrel.object.json\",\n  \"$written\": {\n    \"build\": "
            ),
            "{text}"
        );
        assert!(f.read("assets/objects/trees/oak.object.json").unwrap().is_some());
        let back = Assets::read(&f).unwrap();
        assert_eq!(back, assets);
        let barrel = back.get("objects", "barrel").unwrap();
        assert!(
            !barrel.meta.contains_key(crate::written::FIELD),
            "read, the stamp's kept apart"
        );
        assert!(barrel.written.as_ref().unwrap().stamp.is_some());
        assert!(
            !super::meta(&f, "objects", "barrel")
                .unwrap()
                .unwrap()
                .contains_key(crate::written::FIELD)
        );
        assert_eq!(
            back.of("objects").map(|(id, _)| id).collect::<Vec<_>>(),
            ["barrel", "trees/oak"]
        );

        let mut fewer = back.clone();
        fewer.kinds.get_mut("objects").unwrap().remove("barrel");
        fewer.write(&f).unwrap();
        assert!(f.read("assets/objects/barrel.object.json").unwrap().is_none());
        assert_eq!(Assets::read(&f).unwrap().len(), 1);
    }

    #[test]
    fn metadata_must_name_a_file_that_is_there_and_every_file_needs_metadata() {
        let (_dir, f) = folder();
        f.write("assets/objects/crate.json", b"{\"name\": \"Crate\"}")
            .unwrap();
        assert!(
            matches!(Assets::read(&f), Err(Error::Invalid(..))),
            "names no file"
        );
        f.write("assets/objects/crate.json", b"{\"file\": \"crate.object.json\"}")
            .unwrap();
        assert!(
            matches!(Assets::read(&f), Err(Error::Invalid(..))),
            "its file isn't there"
        );
        f.write("assets/objects/crate.object.json", b"{}").unwrap();
        assert_eq!(Assets::read(&f).unwrap().len(), 1);
        f.write("assets/objects/stray.mesh", b"x").unwrap();
        assert!(
            matches!(Assets::read(&f), Err(Error::Invalid(..))),
            "a file no metadata names"
        );
    }

    #[test]
    fn an_assets_file_cant_be_named_as_metadata_is() {
        let mut assets = Assets::default();
        let bad = Asset::new(Map::new(), "other.json", Vec::new());
        assert!(matches!(
            assets.insert("objects", "a", bad),
            Err(Error::Invalid(..))
        ));
        assert!(matches!(
            assets.insert("Objects", "a", Asset::new(Map::new(), "a.mesh", Vec::new())),
            Err(Error::Name(..))
        ));
    }
}

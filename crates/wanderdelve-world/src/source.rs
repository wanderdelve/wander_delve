//! Where a world's content comes from: old-format world files (`Files`), or a World package
//! (`.agents/package-source.md`). Either way it answers in records, a JSON object each with an id:
//! the world's settings, the game's records of a kind, a Land's records of a kind, and its assets'
//! bytes. World files are mapped to kinds as a package would keep them.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::{Map, Value};
use wanderdelve_source::PackageSet;
use wanderdelve_source::files::Folder;
use wanderdelve_source::land::Land;
use wanderdelve_source::records::Texts;

use crate::files::Files;

/// Folders of world files whose files are a record each: the kind is the folder and the id the
/// path under it, without `.json`.
const FOLDER_KINDS: [&str; 10] = [
    "classes",
    "creatures",
    "dialogues",
    "npcs",
    "professions",
    "structures",
    "kits",
    "origins",
    "abilities",
    "statuses",
];

/// World files that are one list of records, the kind they're records of, and the field each
/// record's id is in.
const LIST_FILES: [(&str, &str); 3] = [
    ("structure-collections.json", "structure-collections"),
    ("loot-tables.json", "loot-tables"),
    ("factions.json", "factions"),
];

/// Each of a continent's files, its lists' fields, the kinds they're records of, and the field
/// each record's id is in.
const LAND_LISTS: [(&str, &str, &str, &str); 19] = [
    ("quests.json", "quests", "quests", "id"),
    ("spawns.json", "spawnAreas", "spawn-areas", "id"),
    ("spawns.json", "placed", "spawns", "id"),
    ("regions.json", "areas", "regions", "id"),
    ("roads.json", "roads", "roads", "id"),
    ("worn.json", "areas", "worn", "id"),
    ("gathering.json", "points", "gathering-points", "id"),
    ("gathering.json", "targets", "gathering-targets", "id"),
    ("layout.json", "zones", "zones", "id"),
    ("layout.json", "hubs", "hubs", "id"),
    ("layout.json", "dungeons", "dungeons", "id"),
    ("layout.json", "camps", "camps", "id"),
    ("layout.json", "locations", "locations", "id"),
    ("layout.json", "routes", "routes", "id"),
    ("layout.json", "connections", "connections", "id"),
    ("planning.json", "lines", "planning-lines", "id"),
    ("planning.json", "pins", "planning-pins", "id"),
    ("caves/layout.json", "networks", "cave-networks", "slug"),
    ("caves/layout.json", "entrances", "cave-entrances", "id"),
];

/// A World package's content, its records kept as their text (a release's shared with its records
/// file) and parsed as each is asked for, since the game reads them once into its own types; its
/// ground left for the ground to read.
pub struct PackageWorld {
    pub set: Arc<PackageSet>,
    pub slug: String,
    pub folder: Folder,
    /// Its name and settings, `records/world/settings.json`.
    pub settings: Map<String, Value>,
    pub records: Arc<Texts>,
    /// Each Land's key, settings and records, in order of key.
    pub lands: Vec<(String, Map<String, Value>, Arc<Texts>)>,
}

/// Where a world's content comes from.
pub enum Source {
    Files(Arc<Files>),
    Package(Box<PackageWorld>),
}

impl From<Files> for Source {
    fn from(files: Files) -> Source {
        Source::Files(Arc::new(files))
    }
}

impl From<Arc<Files>> for Source {
    fn from(files: Arc<Files>) -> Source {
        Source::Files(files)
    }
}

fn object(value: Value) -> Option<Map<String, Value>> {
    match value {
        Value::Object(map) => Some(map),
        _ => None,
    }
}

impl Source {
    /// World package `slug` of set `set`, its records read.
    pub fn package(set: Arc<PackageSet>, slug: &str) -> Result<Source, wanderdelve_source::Error> {
        let member = set.get(slug).ok_or_else(|| {
            wanderdelve_source::Error::Invalid(slug.to_string(), "isn't one of the packages".into())
        })?;
        let folder = member.folder.clone();
        let records = Texts::read(&folder, "records")?;
        let settings = records.get("world", "settings").unwrap_or_default();
        let mut lands = Vec::new();
        for key in folder.folders("lands")? {
            let settings = Land::settings(&folder, &key)?;
            let records = Texts::read(&folder, &format!("lands/{key}/records"))?;
            lands.push((key, settings, records));
        }
        Ok(Source::Package(Box::new(PackageWorld {
            set: set.clone(),
            slug: slug.to_string(),
            folder,
            settings,
            records,
            lands,
        })))
    }

    /// World files, when it's them.
    pub fn files(&self) -> Option<&Arc<Files>> {
        match self {
            Source::Files(files) => Some(files),
            Source::Package(_) => None,
        }
    }

    /// The world's settings as world.json has them, its continents the Lands, each with its key;
    /// none where there's no world.json.
    pub fn settings(&self) -> Result<Option<Value>, crate::Error> {
        match self {
            Source::Files(files) => files.json("world.json"),
            Source::Package(p) => {
                let mut out = p.settings.clone();
                out.entry("version").or_insert(Value::from(2));
                let continents = p
                    .lands
                    .iter()
                    .map(|(key, settings, _)| {
                        let mut c = Map::new();
                        c.insert("key".into(), Value::from(key.as_str()));
                        c.extend(settings.clone());
                        Value::Object(c)
                    })
                    .collect();
                out.insert("continents".into(), Value::Array(continents));
                Ok(Some(Value::Object(out)))
            }
        }
    }

    /// The game's records of kind `kind`, each with its id, in order of id. What doesn't read is
    /// left out, with a warning.
    pub fn records(&self, kind: &str) -> Vec<(String, Value)> {
        match self {
            Source::Files(files) => files_records(files, kind),
            Source::Package(p) => p
                .records
                .of(kind)
                .map(|(id, r)| (id.to_string(), Value::Object(r)))
                .collect(),
        }
    }

    /// The record a world.json field names by its file today, such as `professions/mine.json`,
    /// record `mine` of kind `professions`; none where there isn't one.
    pub fn named(&self, path: &str) -> Result<Option<Value>, String> {
        match self {
            Source::Files(files) => files.json(path).map_err(|e| e.to_string()),
            Source::Package(p) => {
                let Some((kind, id)) = path.strip_suffix(".json").and_then(|p| p.split_once('/')) else {
                    return Ok(None);
                };
                Ok(p.records.get(kind, id).map(Value::Object))
            }
        }
    }

    /// Land `land`'s records of kind `kind`, each with its id, in order of id.
    pub fn land_records(&self, land: &str, kind: &str) -> Vec<(String, Value)> {
        match self {
            Source::Files(files) => files_land_records(files, land, kind),
            Source::Package(p) => p
                .lands
                .iter()
                .find(|(key, _, _)| key == land)
                .map(|(_, _, records)| {
                    records
                        .of(kind)
                        .map(|(id, r)| (id.to_string(), Value::Object(r)))
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    /// Land `land`'s records of each kind, as a JSON object of lists the way its files have them
    /// today: `lists` pairs each field with its kind, such as `("spawnAreas", "spawn-areas")`. Each
    /// list is in order of id.
    pub fn land_lists(&self, land: &str, lists: &[(&str, &str)]) -> Value {
        let mut out = Map::new();
        for (field, kind) in lists {
            let list = self
                .land_records(land, kind)
                .into_iter()
                .map(|(_, v)| v)
                .collect();
            out.insert(field.to_string(), Value::Array(list));
        }
        Value::Object(out)
    }

    /// The bytes of a file the world keeps as it is, such as `lore/<id>.md` or
    /// `music/<score>/score.json`: in world files at that path, in a package under `assets/`.
    pub fn asset(&self, path: &str) -> Option<Vec<u8>> {
        match self {
            Source::Files(files) => files.read(path).ok().flatten(),
            Source::Package(p) => p.folder.read(&format!("assets/{path}")).ok().flatten(),
        }
    }
}

impl Source {
    /// The key object kind `kind` is known by in this world, or None for an object a package World
    /// hasn't. In a package World it's `<slug>:<id>`: a bare id is its own, `<slug>:<id>` another
    /// package's, and `built:<id>`, as world files and the built-in data name objects, whichever
    /// package has it. In world files it's the kind as it is.
    pub fn object_key(&self, kind: &str) -> Option<String> {
        let Source::Package(world) = self else {
            return Some(kind.to_string());
        };
        let has = |slug: &str, id: &str| {
            world.set.get(slug).is_some_and(|m| {
                matches!(
                    wanderdelve_source::assets::meta(&m.folder, "objects", id),
                    Ok(Some(_))
                )
            })
        };
        let found = match kind.strip_prefix("built:") {
            Some(id) => world
                .set
                .members()
                .iter()
                .find(|m| has(m.slug(), id))
                .map(|m| (m.slug(), id)),
            None => world
                .set
                .resolve(&world.slug, kind)
                .ok()
                .filter(|(slug, id)| has(slug, id)),
        };
        found.map(|(slug, id)| format!("{slug}:{id}"))
    }

    /// The world's own score `name`: its `score.json`, and the folder its pieces are in, for
    /// `asset`. In world files it's `music/<name>/`; a package keeps it as the stock music does,
    /// asset `<name>` of kind `scores` naming its score, its pieces in `assets/scores/<name>/`.
    pub fn score(&self, name: &str) -> Option<(Vec<u8>, String)> {
        match self {
            Source::Files(_) => Some((
                self.asset(&format!("music/{name}/score.json"))?,
                format!("music/{name}"),
            )),
            Source::Package(p) => {
                let meta = wanderdelve_source::assets::meta(&p.folder, "scores", name).ok()??;
                let file = meta.get("file")?.as_str()?;
                Some((self.asset(&format!("scores/{file}"))?, format!("scores/{name}")))
            }
        }
    }
}

/// Reads a world file of JSON, warning where it doesn't read.
fn json(files: &Files, path: &str) -> Option<Value> {
    match files.json::<Value>(path) {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!("worlds: skipping {path}: {e}");
            None
        }
    }
}

/// The records in `list`, each by its `field`, in order of id; those without one, or with one an
/// earlier record has, are left out.
fn by_id(list: Vec<Value>, field: &str, at: &str) -> Vec<(String, Value)> {
    let mut out: BTreeMap<String, Value> = BTreeMap::new();
    for record in list {
        match record.get(field).and_then(Value::as_str) {
            Some(id) if out.contains_key(id) => {
                tracing::warn!("worlds: skipping a record in {at}: its {field}, {id}, is taken")
            }
            Some(id) if !id.is_empty() => {
                out.insert(id.to_string(), record);
            }
            _ => tracing::warn!("worlds: skipping a record in {at}: it has no {field}"),
        }
    }
    out.into_iter().collect()
}

fn files_records(files: &Files, kind: &str) -> Vec<(String, Value)> {
    if FOLDER_KINDS.contains(&kind) {
        let prefix = format!("{kind}/");
        let mut out = Vec::new();
        for path in files.all().unwrap_or_default() {
            let Some(id) = path.strip_prefix(&prefix).and_then(|p| p.strip_suffix(".json")) else {
                continue;
            };
            if let Some(v) = json(files, &path) {
                out.push((id.to_string(), v));
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        return out;
    }
    if kind == "items" {
        let mut out = Vec::new();
        for path in files.list("items").unwrap_or_default() {
            let Some(collection) = path.strip_prefix("items/").and_then(|p| p.strip_suffix(".json")) else {
                continue;
            };
            let items = json(files, &path)
                .and_then(|v| v.get("items").cloned())
                .and_then(|v| match v {
                    Value::Array(list) => Some(list),
                    _ => None,
                })
                .unwrap_or_default();
            for (id, item) in by_id(items, "id", &path) {
                out.push((format!("{collection}/{id}"), item));
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        return out;
    }
    if let Some((path, _)) = LIST_FILES.iter().find(|(_, k)| *k == kind) {
        return match json(files, path) {
            Some(Value::Array(list)) => by_id(list, "id", path),
            _ => Vec::new(),
        };
    }
    if kind == "world" {
        return json(files, "achievements.json")
            .map(|a| vec![("achievements".to_string(), a)])
            .unwrap_or_default();
    }
    // The rest are models.json's, a kind a key.
    json(files, "models.json")
        .and_then(|m| m.get(kind).cloned())
        .and_then(object)
        .map(|entries| entries.into_iter().collect())
        .unwrap_or_default()
}

fn files_land_records(files: &Files, land: &str, kind: &str) -> Vec<(String, Value)> {
    let Some((file, field, _, id)) = LAND_LISTS.iter().find(|(_, _, k, _)| *k == kind) else {
        return Vec::new();
    };
    let path = format!("places/continents/{land}/{file}");
    let list = json(files, &path)
        .and_then(|v| v.get(*field).cloned())
        .and_then(|v| match v {
            Value::Array(list) => Some(list),
            _ => None,
        })
        .unwrap_or_default();
    by_id(list, id, &path)
}

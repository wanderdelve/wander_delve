//! Where a world's content comes from: a World package (`.agents/package-source.md`), answering
//! in records, a JSON object each with an id: the world's settings, the game's records of a kind, a
//! Land's records of a kind, and its assets' bytes.

use std::sync::Arc;

use serde_json::{Map, Value};
use wanderdelve_source::PackageSet;
use wanderdelve_source::files::Folder;
use wanderdelve_source::land::Land;
use wanderdelve_source::records::Texts;

/// A World package's content, its records kept as their text (a release's shared with its records
/// file) and parsed as each is asked for, since the game reads them once into its own types; its
/// ground left for the ground to read.
pub struct Source {
    pub set: Arc<PackageSet>,
    pub slug: String,
    pub folder: Folder,
    /// Its name and settings, `records/world/settings.json`.
    pub settings: Map<String, Value>,
    pub records: Arc<Texts>,
    /// Each Land's key, settings and records, in order of key.
    pub lands: Vec<(String, Map<String, Value>, Arc<Texts>)>,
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
        Ok(Source {
            set: set.clone(),
            slug: slug.to_string(),
            folder,
            settings,
            records,
            lands,
        })
    }

    /// A hash of every file of the World's package, by its path in it, for a server to say what
    /// it runs.
    pub fn hash(&self) -> Result<String, wanderdelve_source::Error> {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        for path in self.folder.walk("")? {
            let bytes = self.folder.read(&path)?.unwrap_or_default();
            h.update(path.as_bytes());
            h.update([0]);
            h.update((bytes.len() as u64).to_le_bytes());
            h.update(&bytes);
        }
        Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
    }

    /// The world's settings, its continents the Lands, each with its key.
    pub fn settings(&self) -> Result<Option<Value>, crate::Error> {
        let mut out = self.settings.clone();
        out.entry("version").or_insert(Value::from(2));
        let continents = self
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

    /// The game's records of kind `kind`, each with its id, in order of id. What doesn't read is
    /// left out, with a warning.
    pub fn records(&self, kind: &str) -> Vec<(String, Value)> {
        self.records
            .of(kind)
            .map(|(id, r)| (id.to_string(), Value::Object(r)))
            .collect()
    }

    /// The record a world.json field names by its file today, such as `professions/mine.json`,
    /// record `mine` of kind `professions`; none where there isn't one.
    pub fn named(&self, path: &str) -> Result<Option<Value>, String> {
        let Some((kind, id)) = path.strip_suffix(".json").and_then(|p| p.split_once('/')) else {
            return Ok(None);
        };
        Ok(self.records.get(kind, id).map(Value::Object))
    }

    /// Land `land`'s records of kind `kind`, each with its id, in order of id.
    pub fn land_records(&self, land: &str, kind: &str) -> Vec<(String, Value)> {
        self.lands
            .iter()
            .find(|(key, _, _)| key == land)
            .map(|(_, _, records)| {
                records
                    .of(kind)
                    .map(|(id, r)| (id.to_string(), Value::Object(r)))
                    .collect()
            })
            .unwrap_or_default()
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

    /// The bytes of a file the world keeps as it is, under its `assets/`, such as `lore/<id>.md`.
    pub fn asset(&self, path: &str) -> Option<Vec<u8>> {
        self.folder.read(&format!("assets/{path}")).ok().flatten()
    }
}

impl Source {
    /// The key object kind `kind` is known by in this world, `<slug>:<id>`, or None for an object
    /// it hasn't: a bare id is its own, `<slug>:<id>` another package's, and `built:<id>`, as the
    /// built-in data names objects, whichever package has it.
    pub fn object_key(&self, kind: &str) -> Option<String> {
        let world = self;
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
    /// `asset`. It keeps it as the stock music does, asset `<name>` of kind `scores` naming its
    /// score, its pieces in `assets/scores/<name>/`.
    pub fn score(&self, name: &str) -> Option<(Vec<u8>, String)> {
        let meta = wanderdelve_source::assets::meta(&self.folder, "scores", name).ok()??;
        let file = meta.get("file")?.as_str()?;
        Some((self.asset(&format!("scores/{file}"))?, format!("scores/{name}")))
    }
}

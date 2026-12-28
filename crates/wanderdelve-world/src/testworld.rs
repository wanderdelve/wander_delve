//! Worlds for tests: a bare World package given the settings, records and Lands a test names,
//! written into a temp dir and read among the test package set (`wanderdelve_source::testing`).

use serde_json::{Map, Value};
use tempfile::TempDir;
use wanderdelve_source::land::Land;
use wanderdelve_source::{Package, testing};

use crate::source::Source;
use crate::{Error, World};

/// A World package a test builds.
pub(crate) struct TestWorld(Package);

fn object(json: &str) -> Map<String, Value> {
    match serde_json::from_str(json) {
        Ok(Value::Object(map)) => map,
        _ => panic!("not a JSON object: {json}"),
    }
}

fn list(json: &str) -> Vec<Map<String, Value>> {
    match serde_json::from_str(json) {
        Ok(Value::Array(list)) => list
            .into_iter()
            .map(|v| match v {
                Value::Object(map) => map,
                _ => panic!("not a JSON object: {v}"),
            })
            .collect(),
        _ => panic!("not a JSON list: {json}"),
    }
}

/// A record's id, its `id` field.
fn id(record: &Map<String, Value>) -> String {
    record
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("a record with no id: {record:?}"))
        .to_string()
}

impl TestWorld {
    /// A World with settings `settings`, a JSON object, and an empty Land for each of `lands`.
    pub(crate) fn new(settings: &str, lands: &[&str]) -> Self {
        let mut world = testing::bare();
        world
            .records
            .insert("world", "settings", object(settings))
            .unwrap();
        world.lands.clear();
        for key in lands {
            world.lands.insert(key.to_string(), Land::new(key).unwrap());
        }
        TestWorld(world)
    }

    /// Gives it record `id` of kind `kind`, a JSON object.
    pub(crate) fn record(mut self, kind: &str, id: &str, json: &str) -> Self {
        self.0.records.insert(kind, id, object(json)).unwrap();
        self
    }

    /// Gives it each record in `json`, a JSON list, of kind `kind`, by its id.
    pub(crate) fn records(mut self, kind: &str, json: &str) -> Self {
        for record in list(json) {
            self.0.records.insert(kind, &id(&record), record).unwrap();
        }
        self
    }

    /// Gives Land `land` each record in `json`, a JSON list, of kind `kind`, by its id.
    pub(crate) fn land(mut self, land: &str, kind: &str, json: &str) -> Self {
        let records = &mut self.0.lands.get_mut(land).expect("a Land it has").records;
        for record in list(json) {
            records.insert(kind, &id(&record), record).unwrap();
        }
        self
    }

    /// Gives Land `land` the settings `json`, a JSON object, as its `land.json`.
    pub(crate) fn land_settings(mut self, land: &str, json: &str) -> Self {
        self.0.lands.get_mut(land).expect("a Land it has").settings = object(json);
        self
    }

    /// Gives it dungeon `id`, `instanced` made of `json`.
    pub(crate) fn dungeon(mut self, id: &str, json: &str) -> Self {
        self.0.lands.insert(id.to_string(), instanced(id, json));
        self
    }

    /// Gives dungeon `dungeon` each record in `json`, a JSON list, of kind `kind`, by its id.
    pub(crate) fn dungeon_records(self, dungeon: &str, kind: &str, json: &str) -> Self {
        self.land(dungeon, kind, json)
    }

    /// Its content, the temp dir it's written in going when the first is dropped.
    pub(crate) fn source(mut self) -> (TempDir, Source) {
        let (dir, _, set) = testing::set_with(&mut self.0);
        let source = Source::package(set, &self.0.manifest.slug).unwrap();
        (dir, source)
    }

    /// The World, read.
    pub(crate) fn try_open(mut self) -> Result<World, Error> {
        let (_dir, _, set) = testing::set_with(&mut self.0);
        World::read_package(set, &self.0.manifest.slug)
    }

    /// The World, read, which has to read.
    pub(crate) fn open(self) -> World {
        self.try_open().unwrap()
    }
}

/// Instanced Land `id` with no ground, its dungeon settings the JSON object `json` but for its name,
/// which is the Land's.
pub(crate) fn instanced(id: &str, json: &str) -> wanderdelve_source::Land {
    let mut land = wanderdelve_source::Land::new(id).unwrap();
    let mut settings = object(json);
    if let Some(name) = settings.remove("name") {
        land.settings.insert("name".into(), name);
    }
    land.settings
        .insert(crate::source::INSTANCED.into(), settings.into());
    land
}

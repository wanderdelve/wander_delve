//! Where a World package's records name other things, and whether those are there. Each record
//! kind that names things has the part of its schema that describes one record (`KINDS`); where
//! the schema marks a field `x-refers`, the field names a thing of that kind. `record-refs.json`
//! is those maps compiled (`schemarefs::compile_at`), kept up to date by a test.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde_json::Value;
use wanderdelve_rules::schemarefs::{self, Map};

use crate::World;

/// Each record kind whose records name things: its schema, and the part of it one record is.
pub const KINDS: [(&str, &str, &str); 10] = [
    ("quests", "quests.schema.json", "/$defs/quest"),
    ("spawns", "spawns.schema.json", "/properties/placed/items"),
    (
        "spawn-areas",
        "spawns.schema.json",
        "/properties/spawnAreas/items",
    ),
    ("creatures", "creature.schema.json", ""),
    ("npcs", "npc.schema.json", ""),
    ("items", "item.schema.json", ""),
    ("loot-tables", "loot-tables.schema.json", "/$defs/table"),
    ("professions", "profession.schema.json", ""),
    ("gathering-points", "gathering.schema.json", "/$defs/point"),
    ("gathering-targets", "gathering.schema.json", "/$defs/target"),
];

const RECORD_REFS_JSON: &str = include_str!("record-refs.json");

static RECORD_REFS: LazyLock<BTreeMap<String, Map>> =
    LazyLock::new(|| serde_json::from_str(RECORD_REFS_JSON).expect("record-refs.json reads"));

/// The maps of `KINDS`, compiled from the schemas in folder `dir`, as `record-refs.json` holds them.
pub fn compile(dir: &std::path::Path) -> wanderdelve_rules::Result<BTreeMap<String, Map>> {
    KINDS
        .iter()
        .map(|(kind, file, pointer)| Ok((kind.to_string(), schemarefs::compile_at(dir, file, pointer)?)))
        .collect()
}

/// What record `record`, of kind `kind`, names that isn't there, a sentence each saying which
/// field; `has` says whether a thing is, as `World::has` does.
pub fn missing(kind: &str, record: &Value, has: &dyn Fn(&str, &str) -> Option<bool>) -> Vec<String> {
    match RECORD_REFS.get(kind) {
        Some(map) => schemarefs::missing(map, record, has),
        None => Vec::new(),
    }
}

impl World {
    /// Whether the world has a thing of kind `kind` (as the schemas' `x-refers` name kinds) by id
    /// `id`, named from Land `land`, or None for a kind it can't say of.
    pub fn has(&self, kind: &str, id: &str, land: Option<&str>) -> Option<bool> {
        Some(match kind {
            "item" => self.items.item(id).is_some(),
            "creature" => self.creature(id).is_some(),
            "npc" => self.npc(id).is_some(),
            "dialogue" => self.dialogues.contains_key(id),
            "faction" => self.faction(id).is_some(),
            "profession" => self.professions.contains_key(id),
            "class" => self.class(id).is_some(),
            "zone" => self
                .zones
                .get(land?)
                .is_some_and(|zones| zones.iter().any(|z| z.id == id)),
            "placed-npc" => {
                let (continent, id) = crate::quests::there(land?, id);
                self.placed
                    .iter()
                    .any(|p| p.continent == continent && p.id == id && !p.npc.is_empty())
            }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    #[test]
    fn record_refs_json_is_the_schemas_compiled() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schema");
        let compiled = super::compile(&dir).unwrap();
        let text = serde_json::to_string_pretty(&compiled).unwrap() + "\n";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/record-refs.json");
        if std::env::var_os("WRITE_RECORD_REFS").is_some() {
            std::fs::write(&path, &text).unwrap();
        }
        assert!(
            text == super::RECORD_REFS_JSON,
            "src/record-refs.json is out of date with schema/: run this test with WRITE_RECORD_REFS=1"
        );
    }
}

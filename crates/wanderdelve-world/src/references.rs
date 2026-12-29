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
pub const KINDS: [(&str, &str, &str); 23] = [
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
    ("structures", "structure.schema.json", ""),
    ("cave-networks", "cave-layout.schema.json", "/$defs/network"),
    ("cave-joins", "cave-layout.schema.json", "/$defs/join"),
    ("dialogues", "dialogue.schema.json", ""),
    ("factions", "factions.schema.json", "/$defs/faction"),
    ("placed-structures", "placed-structure.schema.json", ""),
    ("zones", "layout.schema.json", "/properties/zones/items"),
    ("locations", "layout.schema.json", "/properties/locations/items"),
    ("classes", "class.schema.json", ""),
    ("origins", "origin.schema.json", ""),
    ("kits", "kit.schema.json", ""),
    ("names", "names.schema.json", ""),
    ("world", "world.schema.json", ""),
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

/// What record `record` of kind `kind` names that isn't there, a sentence each saying which field;
/// `has` says whether a thing is, as `World::has` does.
pub fn missing(kind: &str, record: &Value, has: &dyn Fn(&str, &str) -> Option<bool>) -> Vec<String> {
    match RECORD_REFS.get(kind) {
        Some(map) => schemarefs::missing(map, record, has),
        None => Vec::new(),
    }
}

/// Renames what record `record` of kind `kind` names, where the schemas mark it: `rename(kind,
/// id)` gives a thing's new name, or None to leave it.
pub fn rename(kind: &str, record: &mut Value, rename: &dyn Fn(&str, &str) -> Option<String>) {
    if let Some(map) = RECORD_REFS.get(kind) {
        schemarefs::rename(map, record, rename);
    }
}

impl World {
    /// Whether the World has a thing of kind `kind` (as the schemas' `x-refers` name kinds) by id
    /// `id`, named from Land `land`, or None for a kind it can't say of. Its own thing may be named
    /// with its own slug, as `<slug>:<id>`, or bare.
    pub fn has(&self, kind: &str, id: &str, land: Option<&str>) -> Option<bool> {
        let id = &*self.source.as_seen(&self.source.slug, id);
        Some(match kind {
            "item" => self.items.item(id).is_some(),
            "creature" => self.creature(id).is_some(),
            "npc" => self.npc(id).is_some(),
            "dialogue" => self.dialogues.contains_key(id),
            "faction" => self.faction(id).is_some(),
            "flag" => self.flags.contains_key(id),
            "profession" => self.professions.contains_key(id),
            "class" => self.class(id).is_some(),
            "origin" => self.all_origins.contains_key(id),
            "quest" => self.quests.get(id).is_some(),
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
            "asset:scores" if id == "none" => true,
            _ => return self.has_asset(kind.strip_prefix("asset:")?, id),
        })
    }

    /// Whether the World has an asset of kind `kind` named `id`, as the World names it:
    /// `<slug>:<id>` in package `<slug>` of its set, a bare id among its own. None where its
    /// package or its list of assets doesn't read.
    pub fn has_asset(&self, kind: &str, id: &str) -> Option<bool> {
        let world = &*self.source;
        let Ok((slug, id)) = world.set.resolve(&world.slug, id) else {
            return Some(false);
        };
        let member = world.set.get(slug)?;
        let listed = wanderdelve_source::assets::list(&member.folder, kind).ok()?;
        Some(listed.iter().any(|l| l.name(kind) == id))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;

    use wanderdelve_source::{Manifest, Package, PackageSet};

    /// Writes package `slug`, a World when `world`, in `root`, with a recording `<id>-1` of a sound
    /// `id` of its own.
    fn package_with_sound(root: &Path, slug: &str, world: bool, id: &str) -> std::path::PathBuf {
        let mut package = Package::new(Manifest::new(slug, slug));
        if world {
            let serde_json::Value::Object(settings) = serde_json::json!({"name": slug}) else {
                unreachable!()
            };
            package.records.insert("world", "settings", settings).unwrap();
        }
        let serde_json::Value::Object(meta) = serde_json::json!({"sound": id}) else {
            unreachable!()
        };
        let asset = wanderdelve_source::assets::Asset {
            meta,
            file: format!("{id}-1.ogg"),
            bytes: b"sound".to_vec(),
            written: None,
        };
        package
            .assets
            .insert("sounds", &format!("{id}-1"), asset)
            .unwrap();
        let path = root.join(slug);
        package.write(&path).unwrap();
        path
    }

    #[test]
    fn an_asset_named_with_its_package_is_found_there_and_a_bare_one_among_the_worlds_own() {
        let dir = tempfile::tempdir().unwrap();
        let world = package_with_sound(dir.path(), "small", true, "creak");
        let stock = package_with_sound(dir.path(), "stock-audio", false, "thud");
        let set = Arc::new(PackageSet::open(&[world, stock]).unwrap());
        let world = crate::World::read_package(set, "small").unwrap();

        assert_eq!(world.has("asset:sounds", "stock-audio:thud", None), Some(true));
        assert_eq!(world.has("asset:sounds", "creak", None), Some(true));
        assert_eq!(
            world.has("asset:sounds", "thud", None),
            Some(false),
            "bare is the World's own"
        );
        assert_eq!(world.has("asset:sounds", "stock-audio:creak", None), Some(false));
        assert_eq!(
            world.has("asset:sounds", "stock-audio:thud-1", None),
            Some(false),
            "a sound is named by what its recordings are of"
        );
        assert_eq!(
            world.has("asset:sounds", "stock-nope:thud", None),
            Some(false),
            "no such package"
        );
        assert_eq!(world.has("asset:scores", "stock-audio:thud", None), Some(false));
    }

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

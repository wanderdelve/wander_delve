//! A world's JSON as records: the game's in the package, each continent's in its Land. Every
//! file and field is placed or refused, so nothing is left behind unseen.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde_json::{Map, Value};
use wanderdelve_source::Records;

/// What a world's files come to, all but its ground, placements and caves.
#[derive(Debug, Default)]
pub struct World {
    pub name: String,
    /// The world's own settings: world.json but its continents.
    pub settings: Map<String, Value>,
    pub records: Records,
    /// Each continent's settings and records, by key, in world.json's order.
    pub lands: Vec<(String, Map<String, Value>, Records)>,
    /// Files kept as they are, by their paths in the world.
    pub assets: Vec<String>,
}

/// Folders whose files are a record each, the kind the folder and the id the path under it.
const RECORD_FOLDERS: [&str; 6] = [
    "classes",
    "creatures",
    "dialogues",
    "npcs",
    "professions",
    "structures",
];
/// Folders kept as assets.
const ASSET_FOLDERS: [&str; 3] = ["icons", "lore", "music"];

/// Each of a continent's list files, its lists' keys and the kinds they're records of.
const LAND_LISTS: [(&str, &[(&str, &str)]); 9] = [
    ("quests.json", &[("quests", "quests")]),
    (
        "spawns.json",
        &[("spawnAreas", "spawn-areas"), ("placed", "spawns")],
    ),
    ("regions.json", &[("areas", "regions")]),
    ("roads.json", &[("roads", "roads")]),
    ("worn.json", &[("areas", "worn")]),
    (
        "gathering.json",
        &[("points", "gathering-points"), ("targets", "gathering-targets")],
    ),
    (
        "layout.json",
        &[
            ("zones", "zones"),
            ("hubs", "hubs"),
            ("dungeons", "dungeons"),
            ("camps", "camps"),
            ("locations", "locations"),
            ("routes", "routes"),
            ("connections", "connections"),
        ],
    ),
    (
        "planning.json",
        &[("lines", "planning-lines"), ("pins", "planning-pins")],
    ),
    (
        "placed",
        &[
            ("objects", ""),
            ("slabs", "slabs"),
            ("structures", "placed-structures"),
        ],
    ),
];

/// Continent files the ground, placements and caves come from, or derived and left behind.
const LAND_OTHERS: [&str; 3] = ["plates", "platters", "seeds"];

pub fn read_world(root: &Path) -> Result<World> {
    let mut world = World::default();
    let mut lands: BTreeMap<String, Records> = BTreeMap::new();
    let mut files = Vec::new();
    walk(root, &mut files)?;
    for path in files {
        let rel = path.strip_prefix(root)?.to_string_lossy().replace('\\', "/");
        let parts: Vec<&str> = rel.split('/').collect();
        let at = || rel.clone();
        match parts.as_slice() {
            ["README.md"] => {}
            ["world.json"] => read_settings(&mut world, &json(&path)?).with_context(at)?,
            ["structure-collections.json"] => {
                let Value::Array(list) = json(&path)? else {
                    bail!("{rel} isn't a list")
                };
                put_list(&mut world.records, "structure-collections", list, "id").with_context(at)?;
            }
            ["models.json"] => {
                for (kind, entries) in object(json(&path)?).with_context(at)? {
                    for (id, record) in object(entries).with_context(at)? {
                        put(&mut world.records, &kind, &id, record).with_context(at)?;
                    }
                }
            }
            ["notes.json"] => put_notes(&mut world.records, json(&path)?).with_context(at)?,
            ["items", file] if file.ends_with(".json") => {
                let collection = &file[..file.len() - 5];
                let mut fields = object(json(&path)?).with_context(at)?;
                let Some(Value::Array(items)) = fields.remove("items") else {
                    bail!("{rel} has no items")
                };
                if !fields.is_empty() {
                    bail!(
                        "{rel} has fields besides its items: {:?}",
                        fields.keys().collect::<Vec<_>>()
                    );
                }
                for item in items {
                    let id = id_of(&item, "id").with_context(at)?;
                    put(&mut world.records, "items", &format!("{collection}/{id}"), item).with_context(at)?;
                }
            }
            [folder, ..] if ASSET_FOLDERS.contains(folder) => world.assets.push(rel.clone()),
            [folder, rest @ ..] if RECORD_FOLDERS.contains(folder) && rel.ends_with(".json") => {
                let id = rest.join("/");
                put(&mut world.records, folder, &id[..id.len() - 5], json(&path)?).with_context(at)?;
            }
            ["places", "continents", land, rest @ ..] => {
                let records = lands.entry((*land).to_string()).or_default();
                read_land_file(records, rest, &path).with_context(at)?;
            }
            _ => bail!("{rel} isn't a file the converter knows"),
        }
    }
    for (key, _, records) in &mut world.lands {
        *records = lands.remove(key.as_str()).unwrap_or_default();
    }
    if let Some(key) = lands.keys().next() {
        bail!("places/continents/{key} isn't one of world.json's continents");
    }
    Ok(world)
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    let mut entries: Vec<_> = fs::read_dir(dir)?.collect::<std::io::Result<_>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            walk(&path, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}

fn json(path: &Path) -> Result<Value> {
    let bytes = fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_slice(&bytes).with_context(|| format!("{} isn't JSON", path.display()))
}

fn object(value: Value) -> Result<Map<String, Value>> {
    match value {
        Value::Object(map) => Ok(map),
        _ => bail!("isn't a JSON object"),
    }
}

fn id_of(record: &Value, field: &str) -> Result<String> {
    match record.get(field) {
        Some(Value::String(id)) => Ok(id.clone()),
        _ => bail!("a record has no {field}: {}", short(record)),
    }
}

fn short(value: &Value) -> String {
    value.to_string().chars().take(120).collect()
}

/// Puts `record` in as `kind`/`id`, refusing a second with the same id.
fn put(records: &mut Records, kind: &str, id: &str, record: Value) -> Result<()> {
    if records.get(kind, id).is_some() {
        bail!("there are two {kind} {id}");
    }
    records.insert(kind, id, object(record).with_context(|| format!("{kind} {id}"))?)?;
    Ok(())
}

fn put_list(records: &mut Records, kind: &str, list: Vec<Value>, field: &str) -> Result<()> {
    for record in list {
        let id = id_of(&record, field)?;
        put(records, kind, &id, record)?;
    }
    Ok(())
}

/// Takes a file's `version` field, refusing any but `versions`.
fn take_version(fields: &mut Map<String, Value>, versions: &[u64]) -> Result<()> {
    match fields.remove("version") {
        Some(Value::Number(n)) if n.as_u64().is_some_and(|v| versions.contains(&v)) => Ok(()),
        v => bail!("its version {v:?} isn't one of {versions:?}"),
    }
}

/// world.json: its name, its continents as Lands, and the rest as the world's settings.
fn read_settings(world: &mut World, value: &Value) -> Result<()> {
    let mut fields = object(value.clone())?;
    take_version(&mut fields, &[2])?;
    let Some(Value::Array(continents)) = fields.remove("continents") else {
        bail!("it has no continents")
    };
    for continent in continents {
        let mut settings = object(continent)?;
        let Some(Value::String(key)) = settings.remove("key") else {
            bail!("a continent has no key")
        };
        world.lands.push((key, settings, Records::default()));
    }
    world.name = match fields.get("name") {
        Some(Value::String(name)) => name.clone(),
        _ => bail!("it has no name"),
    };
    world.settings = fields;
    Ok(())
}

/// A notes file, `{ version, <section>: { <id>: note } }`, as records `notes/<section>/<id>`.
fn put_notes(records: &mut Records, value: Value) -> Result<()> {
    let mut fields = object(value)?;
    take_version(&mut fields, &[1])?;
    for (section, notes) in fields {
        for (id, note) in object(notes).with_context(|| format!("notes' {section}"))? {
            put(records, "notes", &format!("{section}/{id}"), note)?;
        }
    }
    Ok(())
}

/// One of a continent's files, `rest` its path in the continent's folder.
fn read_land_file(records: &mut Records, rest: &[&str], path: &Path) -> Result<()> {
    match rest {
        [folder, ..] if LAND_OTHERS.contains(folder) => Ok(()),
        ["caves", name]
            if name.ends_with(".cave") || name.ends_with(".objects") || name.ends_with(".bake") =>
        {
            Ok(())
        }
        ["caves", "layout.json"] => read_cave_layout(records, json(path)?),
        ["notes.json"] => put_notes(records, json(path)?),
        ["zones", file] => {
            let zone = file.strip_suffix(".json").unwrap_or(file);
            let mut fields = object(json(path)?)?;
            take_version(&mut fields, &[1])?;
            let Some(notes) = fields.remove("notes") else {
                bail!("it has no notes")
            };
            // A zone's forces, as records under it, so each keeps which zone's it is.
            if let Some(forces) = fields.remove("forces") {
                let Value::Array(list) = forces else {
                    bail!("its forces aren't a list")
                };
                for force in list {
                    let id = id_of(&force, "id")?;
                    put(records, "forces", &format!("{zone}/{id}"), force)?;
                }
            }
            if !fields.is_empty() {
                bail!(
                    "it has fields besides its notes: {:?}",
                    fields.keys().collect::<Vec<_>>()
                );
            }
            let mut wrapped = Map::new();
            wrapped.insert("version".into(), 1.into());
            wrapped.extend(object(notes)?);
            put_notes(records, Value::Object(wrapped))
        }
        [file] | ["placed", file] => {
            let key = if rest.len() == 2 { "placed" } else { *file };
            let Some((_, lists)) = LAND_LISTS.iter().find(|(name, _)| *name == key) else {
                bail!("isn't a file the converter knows");
            };
            let mut fields = object(json(path)?)?;
            take_version(&mut fields, &[1, 2])?;
            for (field, value) in fields {
                let Some((_, kind)) = lists.iter().find(|(name, _)| *name == field) else {
                    bail!("its {field} isn't a list the converter knows");
                };
                let Value::Array(list) = value else {
                    bail!("its {field} isn't a list")
                };
                match *kind {
                    "" if list.is_empty() => {}
                    "" => bail!("its {field} has {} the converter doesn't take", list.len()),
                    "placed-structures" => put_placed_structures(records, list)?,
                    _ => put_list(records, kind, list, "id")?,
                }
            }
            Ok(())
        }
        _ => bail!("isn't a file the converter knows"),
    }
}

/// Placed structures, kept once a placed file for each tile they reach: one record each, without
/// the tiles, which are worked out.
fn put_placed_structures(records: &mut Records, list: Vec<Value>) -> Result<()> {
    for record in list {
        let id = id_of(&record, "id")?;
        let mut fields = object(record)?;
        fields.remove("tiles");
        match records.get("placed-structures", &id) {
            Some(had) if *had == fields => {}
            Some(had) => bail!(
                "placed structure {id} is kept twice, differently: {} and {}",
                short(&Value::Object(had.clone())),
                short(&Value::Object(fields))
            ),
            None => records.insert("placed-structures", &id, fields)?,
        }
    }
    Ok(())
}

/// A continent's cave layout: its networks, and its entrances with how each was last carved.
fn read_cave_layout(records: &mut Records, value: Value) -> Result<()> {
    let mut fields = object(value)?;
    take_version(&mut fields, &[3])?;
    let carved = match fields.remove("carved") {
        Some(v) => object(v)?,
        None => Map::new(),
    };
    for (field, value) in fields {
        let Value::Array(list) = value else {
            bail!("its {field} isn't a list")
        };
        match field.as_str() {
            "networks" => put_list(records, "cave-networks", list, "slug")?,
            "entrances" => put_list(records, "cave-entrances", list, "id")?,
            _ => bail!("its {field} isn't a list the converter knows"),
        }
    }
    for (id, was) in carved {
        let Some(entrance) = records.get_mut("cave-entrances", &id) else {
            bail!("entrance {id} was carved, but isn't an entrance");
        };
        entrance.insert("carved".into(), was);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(files: &[(&str, &str)]) -> (tempfile::TempDir, Result<World>) {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let at = dir.path().join(path);
            fs::create_dir_all(at.parent().unwrap()).unwrap();
            fs::write(at, text).unwrap();
        }
        let w = read_world(dir.path());
        (dir, w)
    }

    const WORLD: &str = r#"{"version":2,"name":"Testbed","continents":[{"key":"verdant","name":"Verdant","score":"x"}],"levelCap":20}"#;

    #[test]
    fn reads_records_lands_and_assets() {
        let (_dir, w) = world(&[
            ("world.json", WORLD),
            ("README.md", "hi"),
            ("creatures/stock/wolf.json", r#"{"name":"Wolf"}"#),
            (
                "items/custom_items.json",
                r#"{"items":[{"id":"ring","name":"Ring"}]}"#,
            ),
            ("models.json", r#"{"colorations":{"piranha":{"colorations":[]}}}"#),
            ("notes.json", r#"{"version":1,"leveling":{"paths":{"text":"t"}}}"#),
            ("structure-collections.json", r#"[{"id":"c1","name":"ruins"}]"#),
            ("lore/a.md", "lore"),
            (
                "places/continents/verdant/quests.json",
                r#"{"version":1,"quests":[{"id":"q1","name":"Q"}]}"#,
            ),
            (
                "places/continents/verdant/spawns.json",
                r#"{"version":1,"spawnAreas":[{"id":"a"}],"placed":[{"id":"s"}]}"#,
            ),
            (
                "places/continents/verdant/zones/z1.json",
                r#"{"version":1,"notes":{"zones":{"z1":{"name":"Z"}}},"forces":[{"id":"f1"}]}"#,
            ),
            ("places/continents/verdant/plates/0_0.plate", "plate"),
            (
                "places/continents/verdant/caves/layout.json",
                r#"{"version":3,"networks":[{"slug":"mine"}],"entrances":[{"id":"e1","net":"mine"}],"carved":{"e1":{"id":"e1"}}}"#,
            ),
        ]);
        let w = w.unwrap();
        assert_eq!(w.name, "Testbed");
        assert_eq!(w.settings.get("levelCap"), Some(&Value::from(20)));
        assert!(!w.settings.contains_key("continents"));
        assert!(w.records.get("creatures", "stock/wolf").is_some());
        assert!(w.records.get("items", "custom_items/ring").is_some());
        assert!(w.records.get("colorations", "piranha").is_some());
        assert!(w.records.get("notes", "leveling/paths").is_some());
        assert!(w.records.get("structure-collections", "c1").is_some());
        assert_eq!(w.assets, ["lore/a.md"]);
        let (key, settings, records) = &w.lands[0];
        assert_eq!(key, "verdant");
        assert_eq!(settings.get("name"), Some(&Value::from("Verdant")));
        assert!(!settings.contains_key("key"));
        assert!(records.get("quests", "q1").is_some());
        assert!(records.get("spawn-areas", "a").is_some());
        assert!(records.get("spawns", "s").is_some());
        assert!(records.get("notes", "zones/z1").is_some());
        assert!(records.get("forces", "z1/f1").is_some());
        assert!(records.get("cave-networks", "mine").is_some());
        assert_eq!(
            records.get("cave-entrances", "e1").unwrap()["carved"],
            serde_json::json!({"id":"e1"})
        );
    }

    #[test]
    fn placed_structures_kept_for_each_tile_come_to_one() {
        let one = r#"{"version":2,"objects":[],"slabs":[],"structures":[{"id":"s1","at":[1,2,3],"tiles":[[0,0]]},{"id":"s1","at":[1,2,3],"tiles":[[1,0]]}]}"#;
        let (_dir, w) = world(&[
            ("world.json", WORLD),
            ("places/continents/verdant/placed/0_0.json", one),
        ]);
        let w = w.unwrap();
        let s = w.lands[0].2.get("placed-structures", "s1").unwrap();
        assert!(!s.contains_key("tiles"));
        let two = one.replace(
            r#""at":[1,2,3],"tiles":[[1,0]]"#,
            r#""at":[9,2,3],"tiles":[[1,0]]"#,
        );
        let (_dir, w) = world(&[
            ("world.json", WORLD),
            ("places/continents/verdant/placed/0_0.json", &two),
        ]);
        assert!(format!("{:#}", w.unwrap_err()).contains("differently"));
    }

    #[test]
    fn refuses_what_it_doesnt_know() {
        let refused = |files: &[(&str, &str)], says: &str| {
            let mut all = vec![("world.json", WORLD)];
            all.extend_from_slice(files);
            let (_dir, w) = world(&all);
            let e = format!("{:#}", w.unwrap_err());
            assert!(e.contains(says), "{e}");
        };
        refused(&[("odd.json", "{}")], "isn't a file the converter knows");
        refused(
            &[(
                "places/continents/verdant/quests.json",
                r#"{"version":9,"quests":[]}"#,
            )],
            "version",
        );
        refused(
            &[(
                "places/continents/verdant/roads.json",
                r#"{"version":1,"lanes":[]}"#,
            )],
            "lanes",
        );
        refused(
            &[(
                "places/continents/verdant/roads.json",
                r#"{"version":1,"roads":[{"id":"r"},{"id":"r"}]}"#,
            )],
            "two roads r",
        );
        refused(
            &[(
                "places/continents/verdant/placed/0_0.json",
                r#"{"version":2,"objects":[{"id":"o"}]}"#,
            )],
            "doesn't take",
        );
        refused(
            &[(
                "places/continents/other/quests.json",
                r#"{"version":1,"quests":[]}"#,
            )],
            "isn't one of",
        );
        refused(
            &[("items/x.json", r#"{"items":[],"more":1}"#)],
            "besides its items",
        );
        refused(&[("creatures/a.json", "[]")], "isn't a JSON object");
    }
}

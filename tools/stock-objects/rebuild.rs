//! Writing what the recipes make over a package's objects.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};

use crate::collections::Collection;

const OBJECTS: &str = "assets/objects";

/// An object already in the package: its definition's file, and its collection and name.
struct There {
    file: String,
    collection: String,
    name: String,
}

/// The objects in `assets/objects` and its folders, each `file` relative to `assets/objects`.
fn objects_there(folder: &Path) -> Result<Vec<There>> {
    let mut out = vec![];
    objects_in(&folder.join(OBJECTS), "", &mut out)?;
    Ok(out)
}

fn objects_in(dir: &Path, prefix: &str, out: &mut Vec<There>) -> Result<()> {
    for entry in std::fs::read_dir(dir).with_context(|| format!("couldn't read {}", dir.display()))? {
        let path = entry?.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        if path.is_dir() {
            objects_in(&path, &format!("{prefix}{name}/"), out)?;
            continue;
        }
        if !name.ends_with(".json") || name.ends_with(".object.json") {
            continue;
        }
        let text = std::fs::read_to_string(&path)?;
        let meta: Map<String, Value> =
            serde_json::from_str(&text).with_context(|| format!("couldn't read {}", path.display()))?;
        let field = |key: &str| {
            meta.get(key)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        out.push(There {
            file: format!("{prefix}{}", field("file")),
            collection: field("collection"),
            name: field("name"),
        });
    }
    Ok(())
}

/// Builds `only` of `collections`, or all of them, over the package in `folder`, and reports
/// what each wrote and what of each has no recipe yet. With `add`, an object the package doesn't
/// have yet is added under a new id, with metadata naming its collection, set and tags; without
/// it, nothing is written.
pub fn rebuild(folder: &Path, collections: &[Collection], only: &[String], add: bool) -> Result<Value> {
    for name in only {
        if !collections.iter().any(|c| c.name == name) {
            bail!("there are no recipes for collection {name}");
        }
    }
    let there = objects_there(folder)?;
    let mut taken: BTreeSet<String> = there
        .iter()
        .map(|t| t.file.trim_end_matches(".object.json").to_owned())
        .collect();
    let mut writes = vec![];
    let mut metas = vec![];
    let mut report = Map::new();
    for c in collections
        .iter()
        .filter(|c| only.is_empty() || only.iter().any(|n| n == c.name))
    {
        let made = (c.build)();
        let mut names = BTreeSet::new();
        for m in &made {
            if !names.insert(m.name.as_str()) {
                bail!("{} makes {} twice", c.name, m.name);
            }
        }
        let theirs: BTreeMap<&str, &There> = there
            .iter()
            .filter(|t| t.collection == c.name)
            .map(|t| (t.name.as_str(), t))
            .collect();
        let mut added = 0;
        for m in &made {
            let file = match theirs.get(m.name.as_str()) {
                Some(t) => t.file.clone(),
                None if add => {
                    let id = new_id(c.name, &m.name, &mut taken);
                    metas.push((format!("{id}.json"), metadata(c.name, m, &id)));
                    added += 1;
                    format!("{id}.object.json")
                }
                None => bail!("{} has no {} to replace", c.name, m.name),
            };
            let mut definition = m.definition().map_err(anyhow::Error::msg)?;
            // What it replaces, so a recipe that keeps its shapes keeps their baked geometry.
            let before: Option<Map<String, Value>> =
                std::fs::read_to_string(folder.join(OBJECTS).join(&file))
                    .ok()
                    .and_then(|text| serde_json::from_str(&text).ok());
            wanderdelve_edit::catalog_objects::prepare_object(&mut definition, before.as_ref())
                .map_err(|e| anyhow::anyhow!("{}: {e}", m.name))?;
            writes.push((file, Value::Object(definition)));
        }
        let left: Vec<&str> = theirs.keys().filter(|n| !names.contains(*n)).copied().collect();
        let mut said = json!({"built": made.len(), "left": left});
        if add {
            said["added"] = json!(added);
        }
        report.insert(c.name.into(), said);
    }
    writes.extend(metas);
    for (file, value) in writes {
        let path = folder.join(OBJECTS).join(&file);
        std::fs::write(&path, wanderdelve_source::pretty(&value))
            .with_context(|| format!("couldn't write {}", path.display()))?;
    }
    Ok(Value::Object(report))
}

/// A new object's metadata: its name, tags, set, collection and definition's file. Its set is its
/// name without the number a variant set's members end in.
fn metadata(collection: &str, m: &crate::kit::Made, id: &str) -> Value {
    let set = m
        .name
        .rsplit_once(' ')
        .filter(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        .map(|(set, _)| set);
    let mut meta = Map::new();
    meta.insert("name".into(), json!(m.name));
    meta.insert("tags".into(), json!(m.tags));
    if let Some(set) = set {
        meta.insert("set".into(), json!(set));
    }
    meta.insert("collection".into(), json!(collection));
    meta.insert("file".into(), json!(format!("{id}.object.json")));
    Value::Object(meta)
}

/// A new object id, 8 lowercase letters and digits, the same each time for the same collection
/// and name, and none the package has.
fn new_id(collection: &str, name: &str, taken: &mut BTreeSet<String>) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut salt = 0u64;
    loop {
        let mut h = format!("{collection}/{name}/{salt}")
            .bytes()
            .fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
            });
        let id: String = (0..8)
            .map(|_| {
                let d = DIGITS[(h % 36) as usize] as char;
                h /= 36;
                d
            })
            .collect();
        if taken.insert(id.clone()) {
            return id;
        }
        salt += 1;
    }
}

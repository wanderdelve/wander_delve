//! Writing what the recipes make over a package's objects.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};

use crate::collections::Collection;

const OBJECTS: &str = "assets/objects";

/// An object already in the package: its id, its definition's file, and its collection and name.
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
/// what each wrote and what of each has no recipe yet.
pub fn rebuild(folder: &Path, collections: &[Collection], only: &[String]) -> Result<Value> {
    for name in only {
        if !collections.iter().any(|c| c.name == name) {
            bail!("there are no recipes for collection {name}");
        }
    }
    let there = objects_there(folder)?;
    let mut writes = vec![];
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
        for m in &made {
            let Some(t) = theirs.get(m.name.as_str()) else {
                bail!("{} has no {} to replace", c.name, m.name);
            };
            let mut definition = m.definition().map_err(anyhow::Error::msg)?;
            // What it replaces, so a recipe that keeps its shapes keeps their baked geometry.
            let before: Option<Map<String, Value>> =
                std::fs::read_to_string(folder.join(OBJECTS).join(&t.file))
                    .ok()
                    .and_then(|text| serde_json::from_str(&text).ok());
            wanderdelve_edit::catalog_objects::prepare_object(&mut definition, before.as_ref())
                .map_err(|e| anyhow::anyhow!("{}: {e}", m.name))?;
            writes.push((t.file.clone(), definition));
        }
        let left: Vec<&str> = theirs.keys().filter(|n| !names.contains(*n)).copied().collect();
        report.insert(c.name.into(), json!({"built": made.len(), "left": left}));
    }
    for (file, definition) in writes {
        let path = folder.join(OBJECTS).join(&file);
        std::fs::write(&path, wanderdelve_source::pretty(&Value::Object(definition)))
            .with_context(|| format!("couldn't write {}", path.display()))?;
    }
    Ok(Value::Object(report))
}

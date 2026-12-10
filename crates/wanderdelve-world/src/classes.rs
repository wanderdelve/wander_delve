//! A world's classes and origins, as the Go server reads them (worlds.go's readClasses,
//! stockclasses.go and origins.go): its own classes in `classes/<id>.json`, the stock ones its
//! world.json lists in `stockClasses`, and the origins characters are made as, whose abilities,
//! statuses and passives go with their class's.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Deserialize;
use wanderdelve_rules::combat::{Ability, Class, Passive, Status, reference_problems};

use crate::files::Files;

/// What stock ids start with.
pub const STOCK_PREFIX: &str = "stock/";

/// The classes the game ships, by name, from the Go server's `stock-classes/` (a test keeps the
/// list whole).
const STOCK_CLASSES: &[(&str, &str)] = &[
    ("cleric", include_str!("../../../data/stock/classes/cleric.json")),
    ("druid", include_str!("../../../data/stock/classes/druid.json")),
    ("knight", include_str!("../../../data/stock/classes/knight.json")),
    ("monk", include_str!("../../../data/stock/classes/monk.json")),
];

/// The origins the game ships, by name, from the Go server's `stock-origins/`.
const STOCK_ORIGINS: &[(&str, &str)] = &[
    ("dwarf", include_str!("../../../data/stock/origins/dwarf.json")),
    ("elf", include_str!("../../../data/stock/origins/elf.json")),
    ("gnome", include_str!("../../../data/stock/origins/gnome.json")),
    (
        "halfling",
        include_str!("../../../data/stock/origins/halfling.json"),
    ),
    ("human", include_str!("../../../data/stock/origins/human.json")),
];

/// What a character is made as: a people or kind of being, and what it gives its characters
/// beside their class's, in the class format.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Origin {
    pub id: String,
    pub name: String,
    /// What its people are like, a sentence or two for choosing one.
    pub description: String,
    pub body: String,
    /// How its characters may look: each setting a rule over the person base's
    /// (`data/stock/person-base.json`): a number or a string pins it, `[low, high]` bounds a
    /// slider and a list of strings limits a choice. `colors` holds a rule for each color.
    pub look: serde_json::Map<String, serde_json::Value>,
    pub abilities: Vec<Ability>,
    pub statuses: Vec<Status>,
    pub passives: Vec<Passive>,
}

impl Origin {
    /// Whether it gives its characters anything beside their class's.
    pub fn grants(&self) -> bool {
        !self.abilities.is_empty() || !self.statuses.is_empty() || !self.passives.is_empty()
    }
}

/// A class from its JSON, with what every class has.
fn class_from(raw: &[u8]) -> Result<Class, serde_json::Error> {
    let mut c: Class = serde_json::from_slice(raw)?;
    c.with_builtins();
    Ok(c)
}

/// Where each of the world's classes comes from, and its JSON: its own, `classes/<id>.json` in
/// order of path, leaving out any it can't read, then the stock ones `stock` lists, in its order,
/// once each.
pub(crate) fn class_sources(files: &Files, stock: &[String]) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let paths = files.list("classes").unwrap_or_else(|e| {
        tracing::warn!(err = %e, "worlds: listing the classes");
        Vec::new()
    });
    for path in paths.iter().filter(|p| p.ends_with(".json")) {
        // One bad class shouldn't keep everyone out of the world.
        match files.read(path) {
            Ok(Some(raw)) => out.push((path.clone(), raw)),
            Ok(None) => {}
            Err(e) => tracing::warn!(err = %e, "worlds: skipping a class"),
        }
    }
    let mut seen = Vec::new();
    for id in stock {
        let found = id
            .strip_prefix(STOCK_PREFIX)
            .and_then(|name| STOCK_CLASSES.iter().find(|(n, _)| *n == name));
        let Some((_, raw)) = found else {
            tracing::warn!("worlds: world.json lists a stock class the game doesn't ship: {id}");
            continue;
        };
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        out.push((id.clone(), raw.as_bytes().to_vec()));
    }
    out
}

/// The world's classes, from `class_sources`, leaving out any that don't read.
pub(crate) fn read_classes(files: &Files, stock: &[String]) -> Vec<Arc<Class>> {
    let mut out = Vec::new();
    for (path, raw) in class_sources(files, stock) {
        match class_from(&raw) {
            Ok(c) => {
                // What it names that it doesn't have does nothing in play, but whoever made it
                // should hear. The stock ones are the game's own.
                if !path.starts_with(STOCK_PREFIX)
                    && let Ok(problems) = reference_problems(&String::from_utf8_lossy(&raw))
                {
                    for p in problems {
                        tracing::warn!("worlds: {path}: {p}");
                    }
                }
                out.push(Arc::new(c));
            }
            Err(e) => tracing::warn!("worlds: skipping a class: {path}: {e}"),
        }
    }
    out
}

/// The world's own origins, `origins/<id>.json`, by id, leaving out any it can't read or that lack
/// an id matching the file, a name or a body.
pub(crate) fn read_origins(files: &Files) -> BTreeMap<String, Origin> {
    let mut out = BTreeMap::new();
    for path in files.list("origins").unwrap_or_default() {
        let Some(id) = path
            .strip_prefix("origins/")
            .and_then(|f| f.strip_suffix(".json"))
        else {
            continue;
        };
        match files.json::<Origin>(&path) {
            Ok(Some(o)) if o.id == id && !o.name.is_empty() && !o.body.is_empty() => {
                out.insert(o.id.clone(), o);
            }
            Ok(_) => tracing::warn!("worlds: skipping origin {path}"),
            Err(e) => tracing::warn!("worlds: skipping origin {path}: {e}"),
        }
    }
    out
}

/// A stock origin's JSON by id, or None if the game doesn't ship it.
pub fn stock_origin_json(id: &str) -> Option<serde_json::Value> {
    let name = id.strip_prefix(STOCK_PREFIX)?;
    let (_, raw) = STOCK_ORIGINS.iter().find(|(n, _)| *n == name)?;
    serde_json::from_str(raw).ok()
}

/// A stock origin by id, or None if the game doesn't ship it.
pub fn stock_origin(id: &str) -> Option<Origin> {
    let name = id.strip_prefix(STOCK_PREFIX)?;
    let (_, raw) = STOCK_ORIGINS.iter().find(|(n, _)| *n == name)?;
    serde_json::from_str(raw).ok()
}

/// The class a character made as an origin plays: the class, with the origin's abilities, statuses
/// and passives after the class's own. An origin's ability or status with an id the class already
/// uses is left out, so each id is one thing.
pub fn class_as(class: &Arc<Class>, origin: Option<&Origin>) -> Arc<Class> {
    let Some(o) = origin.filter(|o| o.grants()) else {
        return class.clone();
    };
    let mut c = Class::clone(class);
    for a in &o.abilities {
        if class.ability(&a.id).is_none() {
            c.abilities.push(a.clone());
        }
    }
    for s in &o.statuses {
        if class.status(&s.id).is_none() {
            c.statuses.push(s.clone());
        }
    }
    c.passives.extend(o.passives.iter().cloned());
    Arc::new(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ships_every_stock_class_and_origin() {
        for (dir, list) in [("classes", STOCK_CLASSES), ("origins", STOCK_ORIGINS)] {
            let path = format!("{}/../../data/stock/{dir}", env!("CARGO_MANIFEST_DIR"));
            let mut names: Vec<String> = std::fs::read_dir(&path)
                .unwrap()
                .filter_map(|e| {
                    e.ok()?
                        .file_name()
                        .to_str()?
                        .strip_suffix(".json")
                        .map(String::from)
                })
                .collect();
            names.sort();
            let ours: Vec<&str> = list.iter().map(|(n, _)| *n).collect();
            assert_eq!(names, ours, "{dir}");
        }
        for (name, raw) in STOCK_CLASSES {
            let c = class_from(raw.as_bytes()).unwrap();
            assert_eq!(c.id, format!("stock/{name}"));
        }
        assert_eq!(stock_origin("stock/human").unwrap().id, "stock/human");
        assert!(stock_origin("stock/orc").is_none());
    }

    #[test]
    fn an_origin_adds_what_the_class_hasnt_got() {
        let class: Class =
            serde_json::from_str(r#"{"id": "c", "abilities": [{"id": "jab"}], "statuses": [{"id": "s1"}]}"#)
                .unwrap();
        let class = Arc::new(class);
        let o: Origin = serde_json::from_str(
            r#"{"id": "o", "abilities": [{"id": "jab", "name": "Theirs"}, {"id": "run"}],
                "statuses": [{"id": "s1"}, {"id": "s2"}], "passives": [{"status": "s2", "level": 1}]}"#,
        )
        .unwrap();
        let c = class_as(&class, Some(&o));
        let ids: Vec<&str> = c.abilities.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, vec!["jab", "run"]);
        assert_eq!(c.statuses.len(), 2);
        assert_eq!(c.passives.len(), 1);
        assert!(Arc::ptr_eq(&class_as(&class, None), &class));
    }
}

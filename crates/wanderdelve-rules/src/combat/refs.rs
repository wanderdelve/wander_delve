//! What in a class names something the class doesn't have, by where the class schema marks its
//! references.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use serde_json::Value;

use crate::schemarefs::{Map, Node};
use crate::{Error, Result};

/// Where a class names its statuses, abilities, resources, units and specializations, written from
/// the class schema's "x-refers" marks (schemarefs): data/stock/class-refs.json, as
/// schemarefs::compile(schema dir, "class.schema.json").json() writes it.
const CLASS_REFS_JSON: &str = include_str!("../../../../data/stock/class-refs.json");

static CLASS_REFS: LazyLock<Map> =
    LazyLock::new(|| serde_json::from_str(CLASS_REFS_JSON).expect("classrefs.json reads"));

fn article(kind: &str) -> &'static str {
    if kind == "ability" { "an" } else { "a" }
}

fn needs(place: &str, kind: &str) -> String {
    format!("{place} needs {} {kind} picked.", article(kind))
}

/// What in a class, as JSON, names something the class doesn't have, as sentences: the same check
/// the class editor makes (client/src/classes/classFile.js).
pub fn reference_problems(raw: &str) -> Result<Vec<String>> {
    let made: Value = serde_json::from_str(raw).map_err(|e| Error::new(e.to_string()))?;
    if !(made.is_object() || made.is_null()) {
        return Err(Error::new(format!(
            "json: cannot unmarshal {} into Go value of type map[string]interface {{}}",
            super::kind_of(&made)
        )));
    }
    let mut has: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for (kind, list) in [
        ("status", "statuses"),
        ("ability", "abilities"),
        ("unit", "units"),
        ("specialization", "specializations"),
    ] {
        has.insert(kind, ids(made.get(list), "id"));
    }
    let mut resources = ids(made.get("resources"), "key");
    resources.insert("health".to_string()); // a cost can spend health
    has.insert("resource", resources);
    let mut problems: Vec<String> = Vec::new();
    let mut walker = Walker {
        has: &has,
        problems: &mut problems,
    };
    if made.is_object() {
        walker.walk(CLASS_REFS.root.as_ref(), Some(&made), "The class");
    }
    Ok(problems)
}

struct Walker<'a> {
    has: &'a BTreeMap<&'a str, BTreeSet<String>>,
    problems: &'a mut Vec<String>,
}

impl Walker<'_> {
    fn add(&mut self, p: String) {
        if !self.problems.contains(&p) {
            self.problems.push(p);
        }
    }

    fn walk(&mut self, n: Option<&Node>, v: Option<&Value>, place: &str) {
        let (Some(n), Some(v)) = (n, v.filter(|v| !v.is_null())) else {
            return;
        };
        if !n.r#ref.is_empty() {
            self.walk(CLASS_REFS.defs.get(&n.r#ref), Some(v), place);
        }
        let obj = v.as_object();
        let mut place = place.to_string();
        if !n.what.is_empty()
            && let Some(obj) = obj
        {
            place = n.what.clone();
            if let Some(name) = obj.get("name").and_then(Value::as_str)
                && !name.is_empty()
            {
                place = name.to_string();
            }
        }
        if !n.refers.is_empty() {
            // Only what a class holds is judged here: a sound, say, is a package's.
            let Some(ids) = self.has.get(n.refers.as_str()) else {
                return;
            };
            let id = v.as_str().unwrap_or("");
            if id.is_empty() {
                self.add(needs(&place, &n.refers));
            } else if !ids.contains(id) {
                self.add(format!(
                    "{place} points at {} {} this class doesn't have ({id}).",
                    article(&n.refers),
                    n.refers
                ));
            }
            return;
        }
        if let Some(obj) = obj {
            for (key, p) in &n.props {
                if !obj.contains_key(key) && n.needs.contains(key) {
                    self.add(needs(&place, &p.refers));
                }
                self.walk(Some(p), obj.get(key), &place);
            }
        }
        if let (Some(list), Some(items)) = (v.as_array(), &n.items) {
            for each in list {
                self.walk(Some(items), Some(each), &place);
            }
        }
        if let (Some(obj), Some(values)) = (obj, &n.values) {
            let mut keys: Vec<&String> = obj.keys().collect();
            keys.sort();
            for key in keys {
                self.walk(Some(values), obj.get(key), &place);
            }
        }
    }
}

fn ids(list: Option<&Value>, key: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for each in list.and_then(Value::as_array).into_iter().flatten() {
        if let Some(id) = each.get(key).and_then(Value::as_str) {
            out.insert(id.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::testutil::*;
    use super::*;
    use crate::schemarefs;

    /// The class editor checks the same class against the same answer
    /// (client/src/classes/classFile.test.js).
    #[test]
    fn reference_problems_match_the_editors() {
        let raw = testdata("references.class.json");
        let want: Vec<String> = serde_json::from_str(&testdata("references.problems.json")).unwrap();
        let got = reference_problems(&raw).unwrap();
        assert_eq!(got, want);
        let got = reference_problems(
            r#"{"id":"ok","name":"Fine","statuses":[{"id":"s1"}],"mastery":{"name":"M","status":"s1"}}"#,
        )
        .unwrap();
        assert!(got.is_empty(), "a class with nothing missing: {got:?}");
        let got = reference_problems(
            r#"{"id":"ok","name":"Fine","abilities":[{"id":"a1","name":"Swing","sounds":[{"sound":"stock-audio:whoosh","when":"launch"}]}]}"#,
        )
        .unwrap();
        assert!(
            got.is_empty(),
            "a package's sound isn't the class's to have: {got:?}"
        );
    }

    /// Fails when the class schema has changed since classrefs.json was written.
    #[test]
    fn class_refs_are_current() {
        let dir = format!("{}/../../schema", env!("CARGO_MANIFEST_DIR"));
        let m = schemarefs::compile(dir, "class.schema.json").unwrap();
        if std::env::var_os("WRITE_CLASS_REFS").is_some() {
            let path = format!("{}/../../data/stock/class-refs.json", env!("CARGO_MANIFEST_DIR"));
            std::fs::write(path, m.json()).unwrap();
            return;
        }
        assert!(
            m.json() == CLASS_REFS_JSON,
            "data/stock/class-refs.json is out of date with schema/class.schema.json: run this test with WRITE_CLASS_REFS=1"
        );
    }
}

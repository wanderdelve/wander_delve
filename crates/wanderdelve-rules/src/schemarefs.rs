//! Where a JSON Schema's documents refer to other things, found by the "x-refers" marks on their
//! fields, and written as a Map: a small tree of where those fields are, which a walker follows
//! through a document to check each one. A port of the Go server's `internal/schemarefs`.
//!
//! A Node's refers is what its field names, by id or key. needs are its properties that refer to
//! something and are required, so a missing one is a problem too. props are its object's
//! properties, items an array's, and values an object's for any key. ref is another node, in defs,
//! for the parts of the schema that refer to themselves. what labels the things the problems are
//! about ("An ability"), as its schema's "x-what" says. oneOf, anyOf and allOf merge into one node,
//! so a field means the same in each of them.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Error, Result, bail};

/// Where a schema's documents refer to things.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Map {
    pub root: Option<Node>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub defs: BTreeMap<String, Node>,
}

/// A place in a document, and what's under it that refers to things.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Node {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub refers: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub what: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub r#ref: String,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub props: BTreeMap<String, Node>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub items: Option<Box<Node>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub values: Option<Box<Node>>,
    /// The properties that refer to something and have to be there.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<String>,
}

struct Compiler {
    dir: PathBuf,
    files: HashMap<String, Value>,
    defs: BTreeMap<String, Node>,
}

/// Reads the schema at dir/file and maps where its documents refer to things.
pub fn compile(dir: impl AsRef<Path>, file: &str) -> Result<Map> {
    compile_at(dir, file, "")
}

/// Maps where documents refer to things, as the part of the schema at dir/file that JSON pointer
/// `pointer` names describes them: `/$defs/quest` for one quest of a quests file.
pub fn compile_at(dir: impl AsRef<Path>, file: &str, pointer: &str) -> Result<Map> {
    let mut c = Compiler {
        dir: dir.as_ref().to_path_buf(),
        files: HashMap::new(),
        defs: BTreeMap::new(),
    };
    let (_, at) = c.resolve(file, &format!("{file}#{pointer}"))?;
    let n = c.node(file, &at)?;
    let mut m = Map {
        root: Some(n),
        defs: c.defs,
    };
    m.prune();
    Ok(m)
}

/// An object's keys in order, whatever order serde_json keeps them in.
fn sorted_keys(m: &serde_json::Map<String, Value>) -> Vec<&String> {
    let mut keys: Vec<&String> = m.keys().collect();
    keys.sort();
    keys
}

impl Compiler {
    fn file(&mut self, name: &str) -> Result<Value> {
        if let Some(f) = self.files.get(name) {
            return Ok(f.clone());
        }
        let path = self.dir.join(name);
        let raw = std::fs::read_to_string(&path)
            .map_err(|e| Error::new(format!("open {}: {e}", path.display())))?;
        let f: Value = serde_json::from_str(&raw).map_err(|e| Error::new(format!("{name}: {e}")))?;
        if !f.is_object() {
            bail!("{name}: the schema isn't an object");
        }
        self.files.insert(name.to_string(), f.clone());
        Ok(f)
    }

    /// Finds a $ref from within file: the file it's in, and the schema there.
    fn resolve(&mut self, file: &str, r#ref: &str) -> Result<(String, Value)> {
        let (target, pointer) = r#ref.split_once('#').unwrap_or((r#ref, ""));
        let target = if target.is_empty() { file } else { target };
        let f = self.file(target)?;
        let mut at = &f;
        for part in pointer.strip_prefix('/').unwrap_or(pointer).split('/') {
            if part.is_empty() {
                continue;
            }
            match at {
                Value::Object(x) => at = x.get(part).unwrap_or(&Value::Null),
                Value::Array(x) => match part.parse::<usize>() {
                    Ok(i) if i < x.len() => at = &x[i],
                    _ => bail!("{file}: no {}", r#ref),
                },
                _ => {}
            }
            if at.is_null() {
                bail!("{file}: no {}", r#ref);
            }
        }
        Ok((target.to_string(), at.clone()))
    }

    /// Compiles a schema from file.
    fn node(&mut self, file: &str, s: &Value) -> Result<Node> {
        let Some(m) = s.as_object() else {
            return Ok(Node::default());
        };
        let mut n = Node::default();
        if let Some(r) = m.get("x-refers").and_then(Value::as_str) {
            n.refers = r.to_string();
        }
        if let Some(w) = m.get("x-what").and_then(Value::as_str) {
            n.what = w.to_string();
        }
        if let Some(r#ref) = m.get("$ref").and_then(Value::as_str)
            && n.refers.is_empty()
        {
            let (target, at) = self.resolve(file, r#ref)?;
            let pointer = r#ref.split_once('#').map_or("", |(_, p)| p);
            let name = format!("{target}#{pointer}");
            if !self.defs.contains_key(&name) {
                // while compiling it, for schemas that refer to themselves
                self.defs.insert(name.clone(), Node::default());
                let d = self.node(&target, &at)?;
                self.defs.insert(name.clone(), d);
            }
            n.r#ref = name;
        }
        if let Some(props) = m.get("properties").and_then(Value::as_object) {
            for key in sorted_keys(props) {
                let child = self.node(file, &props[key]).map_err(|e| e.context(key))?;
                n.props.insert(key.clone(), child);
            }
        }
        if let Some(required) = m.get("required").and_then(Value::as_array) {
            for r in required {
                let key = r.as_str().unwrap_or("");
                if n.props.get(key).is_some_and(|p| !p.refers.is_empty()) {
                    n.needs.push(key.to_string());
                }
            }
        }
        if let Some(items) = m.get("items") {
            n.items = Some(Box::new(self.node(file, items)?));
        }
        let mut values: Vec<&Value> = Vec::new();
        if let Some(a) = m.get("additionalProperties").filter(|a| a.is_object()) {
            values.push(a);
        }
        if let Some(pp) = m.get("patternProperties").and_then(Value::as_object) {
            for key in sorted_keys(pp) {
                values.push(&pp[key]);
            }
        }
        for v in values {
            let child = self.node(file, v)?;
            n.values = merge_boxed(n.values.take(), Some(Box::new(child)))?;
        }
        for key in ["oneOf", "anyOf", "allOf"] {
            let Some(list) = m.get(key).and_then(Value::as_array) else {
                continue;
            };
            for each in list {
                let mut child = self.node(file, each)?;
                if key != "allOf" {
                    child.needs = Vec::new(); // each branch's own, not the whole object's
                }
                self.join_refs(&mut n, &mut child).map_err(|e| e.context(key))?;
                merge(&mut n, child).map_err(|e| e.context(key))?;
            }
        }
        Ok(n)
    }
}

impl Compiler {
    /// Where branches `a` and `b` of a field are each another schema, and not the same one, makes
    /// `a` the two of them in one, so the field means both.
    fn join_refs(&mut self, a: &mut Node, b: &mut Node) -> Result<()> {
        if a.r#ref.is_empty() || b.r#ref.is_empty() || a.r#ref == b.r#ref {
            return Ok(());
        }
        let name = format!("{}|{}", a.r#ref, b.r#ref);
        if !self.defs.contains_key(&name) {
            let mut joined = self.defs.get(&a.r#ref).cloned().unwrap_or_default();
            let other = self.defs.get(&b.r#ref).cloned().unwrap_or_default();
            self.join_refs(&mut joined, &mut other.clone())?;
            merge(&mut joined, other)?;
            self.defs.insert(name.clone(), joined);
        }
        a.r#ref = name;
        b.r#ref = String::new();
        Ok(())
    }
}

/// Puts what b has into a.
fn merge(a: &mut Node, b: Node) -> Result<()> {
    for (to, from) in [
        (&mut a.refers, b.refers),
        (&mut a.what, b.what),
        (&mut a.r#ref, b.r#ref),
    ] {
        if from.is_empty() {
            continue;
        }
        if !to.is_empty() && *to != from {
            bail!("one field means both {to:?} and {from:?}");
        }
        *to = from;
    }
    for (key, p) in b.props {
        let merged = match a.props.remove(&key) {
            Some(mut have) => {
                merge(&mut have, p).map_err(|e| e.context(&key))?;
                have
            }
            None => p,
        };
        a.props.insert(key, merged);
    }
    for key in b.needs {
        if !a.needs.contains(&key) {
            a.needs.push(key);
        }
    }
    a.items = merge_boxed(a.items.take(), b.items)?;
    a.values = merge_boxed(a.values.take(), b.values)?;
    Ok(())
}

/// Merges two nodes either of which may be missing.
fn merge_boxed(a: Option<Box<Node>>, b: Option<Box<Node>>) -> Result<Option<Box<Node>>> {
    match (a, b) {
        (None, b) => Ok(b),
        (a, None) => Ok(a),
        (Some(mut a), Some(b)) => {
            merge(&mut a, *b)?;
            Ok(Some(a))
        }
    }
}

impl Map {
    /// Drops what has nothing under it that refers to anything.
    fn prune(&mut self) {
        fn has(n: Option<&Node>, useful: &BTreeSet<String>) -> bool {
            let Some(n) = n else {
                return false;
            };
            let mut found = !n.refers.is_empty() || (!n.r#ref.is_empty() && useful.contains(&n.r#ref));
            for p in n.props.values() {
                found = has(Some(p), useful) || found;
            }
            has(n.items.as_deref(), useful) || has(n.values.as_deref(), useful) || found
        }
        let mut useful = BTreeSet::new();
        let mut changed = true;
        while changed {
            changed = false;
            for (name, d) in &self.defs {
                if !useful.contains(name) && has(Some(d), &useful) {
                    useful.insert(name.clone());
                    changed = true;
                }
            }
        }
        fn cut(mut n: Node, useful: &BTreeSet<String>) -> Option<Node> {
            if !n.r#ref.is_empty() && !useful.contains(&n.r#ref) {
                n.r#ref = String::new();
            }
            n.props = std::mem::take(&mut n.props)
                .into_iter()
                .filter_map(|(key, p)| cut(p, useful).map(|p| (key, p)))
                .collect();
            n.items = n.items.and_then(|i| cut(*i, useful)).map(Box::new);
            n.values = n.values.and_then(|v| cut(*v, useful)).map(Box::new);
            n.needs.sort();
            if n.refers.is_empty()
                && n.r#ref.is_empty()
                && n.props.is_empty()
                && n.items.is_none()
                && n.values.is_none()
            {
                return None;
            }
            Some(n)
        }
        self.defs.retain(|name, _| useful.contains(name));
        for d in self.defs.values_mut() {
            // A useful def always has something left under it.
            *d = cut(std::mem::take(d), &useful).unwrap_or_default();
        }
        self.root = self.root.take().and_then(|r| cut(r, &useful));
    }

    /// The map as JSON, the same each time, as Go's json.MarshalIndent writes it.
    pub fn json(&self) -> String {
        let text = serde_json::to_string_pretty(self).expect("a map always writes");
        let mut out = String::with_capacity(text.len() + 1);
        for c in text.chars() {
            match c {
                '<' | '>' | '&' | '\u{2028}' | '\u{2029}' => {
                    out.push_str(&format!("\\u{:04x}", c as u32));
                }
                c => out.push(c),
            }
        }
        out.push('\n');
        out
    }

    /// Every kind of thing the map refers to.
    pub fn kinds(&self) -> Vec<String> {
        fn walk(n: Option<&Node>, set: &mut BTreeSet<String>) {
            let Some(n) = n else {
                return;
            };
            if !n.refers.is_empty() {
                set.insert(n.refers.clone());
            }
            for p in n.props.values() {
                walk(Some(p), set);
            }
            walk(n.items.as_deref(), set);
            walk(n.values.as_deref(), set);
        }
        let mut set = BTreeSet::new();
        walk(self.root.as_ref(), &mut set);
        for d in self.defs.values() {
            walk(Some(d), &mut set);
        }
        set.into_iter().collect()
    }
}

/// What in `doc` names something that isn't there, as `map` marks where it names things:
/// `has(kind, id)` says whether a thing of that kind is, or None for a kind it doesn't know,
/// which is left unchecked. Each problem gives the field's path in the document.
pub fn missing(map: &Map, doc: &Value, has: &dyn Fn(&str, &str) -> Option<bool>) -> Vec<String> {
    fn walk(
        map: &Map,
        n: Option<&Node>,
        v: Option<&Value>,
        at: &str,
        has: &dyn Fn(&str, &str) -> Option<bool>,
        out: &mut Vec<String>,
    ) {
        let (Some(n), Some(v)) = (n, v.filter(|v| !v.is_null())) else {
            return;
        };
        if !n.r#ref.is_empty() {
            walk(map, map.defs.get(&n.r#ref), Some(v), at, has, out);
        }
        if !n.refers.is_empty() {
            if let Some(id) = v.as_str().filter(|id| !id.is_empty())
                && has(&n.refers, id) == Some(false)
            {
                let problem = format!("{at} names {} {id}, which isn't there", n.refers);
                if !out.contains(&problem) {
                    out.push(problem);
                }
            }
            return;
        }
        let field = |key: &str| {
            if at.is_empty() {
                key.to_string()
            } else {
                format!("{at}.{key}")
            }
        };
        if let Some(obj) = v.as_object() {
            for (key, p) in &n.props {
                walk(map, Some(p), obj.get(key), &field(key), has, out);
            }
            if let Some(values) = &n.values {
                for key in sorted_keys(obj) {
                    walk(map, Some(values), obj.get(key), &field(key), has, out);
                }
            }
        }
        if let (Some(list), Some(items)) = (v.as_array(), &n.items) {
            for (i, each) in list.iter().enumerate() {
                walk(map, Some(items), Some(each), &format!("{at}[{i}]"), has, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(map, map.root.as_ref(), Some(doc), "", has, &mut out);
    out
}

/// Renames what `doc` names, as `map` marks where it names things: `rename(kind, id)` gives the
/// new name of a thing of that kind, or None to leave it.
pub fn rename(map: &Map, doc: &mut Value, rename: &dyn Fn(&str, &str) -> Option<String>) {
    fn walk(map: &Map, n: Option<&Node>, v: &mut Value, rename: &dyn Fn(&str, &str) -> Option<String>) {
        let Some(n) = n else { return };
        if v.is_null() {
            return;
        }
        if !n.r#ref.is_empty() {
            walk(map, map.defs.get(&n.r#ref), v, rename);
        }
        if !n.refers.is_empty() {
            if let Value::String(id) = v
                && !id.is_empty()
                && let Some(new) = rename(&n.refers, id)
            {
                *id = new;
            }
            return;
        }
        if let Value::Object(obj) = v {
            for (key, p) in &n.props {
                if let Some(v) = obj.get_mut(key) {
                    walk(map, Some(p), v, rename);
                }
            }
            if let Some(values) = &n.values {
                for v in obj.values_mut() {
                    walk(map, Some(values), v, rename);
                }
            }
        }
        if let (Value::Array(list), Some(items)) = (v, &n.items) {
            for each in list {
                walk(map, Some(items), each, rename);
            }
        }
    }
    walk(map, map.root.as_ref(), doc, rename);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rename_renames_each_field_that_names_a_thing() {
        let dir = tempfile::tempdir().unwrap();
        let schema = serde_json::json!({
            "type": "object",
            "properties": {
                "giver": {"x-refers": "npc", "type": "string"},
                "items": {"type": "array", "items": {"$ref": "#/$defs/item"}},
                "rest": {"type": "object", "additionalProperties": {"x-refers": "item", "type": "string"}},
                "zone": {"x-refers": "zone", "type": "string"},
                "name": {"type": "string"}
            },
            "$defs": {"item": {"x-refers": "item", "type": "string"}}
        });
        std::fs::write(dir.path().join("q.schema.json"), schema.to_string()).unwrap();
        let map = compile(dir.path(), "q.schema.json").unwrap();
        let mut doc = serde_json::json!({
            "giver": "bo",
            "items": ["ring", "stock:cake", null],
            "rest": {"a": "ring"},
            "zone": "vale",
            "name": "ring",
            "missing": "ring"
        });
        rename(&map, &mut doc, &|kind, id| {
            (kind != "zone" && !id.contains(':')).then(|| format!("isles:{id}"))
        });
        assert_eq!(
            doc,
            serde_json::json!({
                "giver": "isles:bo",
                "items": ["isles:ring", "stock:cake", null],
                "rest": {"a": "isles:ring"},
                "zone": "vale",
                "name": "ring",
                "missing": "ring"
            })
        );
    }

    #[test]
    fn missing_names_each_field_whose_thing_isnt_there() {
        let dir = tempfile::tempdir().unwrap();
        let schema = serde_json::json!({
            "type": "object",
            "properties": {"list": {"type": "array", "items": {"$ref": "#/$defs/one"}}},
            "$defs": {
                "one": {
                    "type": "object",
                    "properties": {
                        "giver": {"x-refers": "npc", "type": "string"},
                        "items": {"type": "array", "items": {"x-refers": "item", "type": "string"}},
                        "about": {"x-refers": "lore", "type": "string"},
                        "rest": {"type": "object", "additionalProperties": {"x-refers": "item", "type": "string"}}
                    }
                }
            }
        });
        std::fs::write(dir.path().join("q.schema.json"), schema.to_string()).unwrap();
        let one = compile_at(dir.path(), "q.schema.json", "/$defs/one").unwrap();
        let has = |kind: &str, id: &str| match kind {
            "npc" => Some(id == "elsa"),
            "item" => Some(id.starts_with("stock/")),
            _ => None,
        };
        let doc = serde_json::json!({
            "giver": "bo",
            "items": ["stock/ring", "nope", "nope"],
            "about": "anything",
            "rest": {"b": "stock/cake", "a": "gone"}
        });
        assert_eq!(
            missing(&one, &doc, &has),
            [
                "giver names npc bo, which isn't there",
                "items[1] names item nope, which isn't there",
                "items[2] names item nope, which isn't there",
                "rest.a names item gone, which isn't there",
            ]
        );
        assert!(missing(&one, &serde_json::json!({"giver": "elsa"}), &has).is_empty());

        let whole = compile(dir.path(), "q.schema.json").unwrap();
        let doc = serde_json::json!({"list": [{"giver": "elsa"}, {"giver": "cy"}]});
        assert_eq!(
            missing(&whole, &doc, &has),
            ["list[1].giver names npc cy, which isn't there"]
        );
    }

    fn testdata() -> String {
        format!("{}/testdata/schemarefs", env!("CARGO_MANIFEST_DIR"))
    }

    #[test]
    fn compile_maps_a_schema() {
        let m = compile(testdata(), "doc.schema.json").unwrap();
        let b = serde_json::to_string(&m).unwrap();
        let want = r#"{"root":{"props":{"byName":{"values":{"ref":"parts.schema.json#/$defs/tag"}},"owner":{"refers":"person"},"parts":{"items":{"ref":"doc.schema.json#/$defs/part"}}},"needs":["owner"]},"#
            .to_string()
            + r#""defs":{"doc.schema.json#/$defs/part":{"what":"A part","props":{"inside":{"ref":"doc.schema.json#/$defs/part"},"maker":{"refers":"person"}}},"parts.schema.json#/$defs/tag":{"props":{"by":{"refers":"person"}}}}}"#;
        assert_eq!(b, want);
        assert_eq!(m.kinds(), vec!["person".to_string()]);
    }

    #[test]
    fn one_field_means_one_thing() {
        let err = compile(testdata(), "clash.schema.json").unwrap_err();
        assert!(err.to_string().contains("both"), "err = {err}");
    }
}

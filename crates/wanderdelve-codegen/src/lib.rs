//! Writes Rust types from the JSON Schemas in `schema/`, as `messagesgen` does for the Go server.
//!
//! Each definition with properties becomes a struct named from its key (`shownItem` is `ShownItem`, and
//! `client.findPath`, one side's own, is `FindPathFromClient`), its fields in the schema's order, snake_case and renamed to the JSON name. A
//! definition listed in a side's `oneOf` (`fromServer`, `fromClient`) is a variant of that side's enum,
//! tagged by its `type` const, and leaves the `type` field to the enum.
//!
//! Types: integers are `i64`, numbers `f64`, `point` is `[f64; 3]`, a fixed-length array an array, an
//! object with `additionalProperties` a `BTreeMap<String, _>`, `{}` and anything else open a
//! `serde_json::Value`, and `oneOf` of a type and null an `Option`.
//!
//! Fields read and write as the Go server's do, since its JSON is the protocol: every field may be
//! missing when read (it takes its default), and an optional field is left out when written if it
//! holds its default, as Go's `omitempty` leaves out zero values, except a struct or a fixed-length
//! array, which Go always writes. A Go pointer (`x-go-type` starting `*`) or a nullable type is an
//! `Option`, left out (optional) or written as null (required) when `None`.

use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Write as _;
use std::process::{Command, Stdio};

/// One schema file to write a module from.
pub struct Source<'a> {
    /// The schema's path under `schema/`, for the header.
    pub name: &'a str,
    pub json: &'a str,
    /// The sides' unions and the enums they become: `("fromServer", "ServerMessage")`.
    pub sides: &'a [(&'a str, &'a str)],
}

/// The module's Rust source, formatted by rustfmt.
pub fn generate(src: &Source) -> Result<String> {
    let doc: Value = serde_json::from_str(src.json).context("reading the schema")?;
    let defs = doc
        .get("$defs")
        .and_then(Value::as_object)
        .ok_or_else(|| anyhow!("{} has no $defs", src.name))?;
    let mut g = Gen {
        defs,
        out: String::new(),
        structs: BTreeMap::new(),
        pending: Vec::new(),
    };
    let header = format!(
        "Written by `cargo run -p wanderdelve-codegen`, from schema/{}. Don't edit it: change the schema.",
        src.name
    );
    for line in wrap(&header, "//! ") {
        g.out.push_str(&line);
    }
    g.out.push_str("\n#![allow(clippy::large_enum_variant)]\n\n");
    g.out.push_str("use serde::{Deserialize, Serialize};\n");
    g.out
        .push_str("#[allow(unused_imports)]\nuse std::collections::BTreeMap;\n\n");

    let side_names: BTreeSet<&str> = src.sides.iter().map(|(s, _)| *s).collect();
    let mut tagged = BTreeSet::new();
    for (side, _) in src.sides {
        for name in g.side(side)? {
            tagged.insert(name);
        }
    }
    for (key, def) in defs {
        if side_names.contains(key.as_str()) || def.get("properties").is_none() {
            continue;
        }
        let def = def.as_object().ok_or_else(|| anyhow!("{key} isn't an object"))?;
        g.pending
            .push((struct_name(key), key.clone(), def.clone(), tagged.contains(key)));
    }
    while !g.pending.is_empty() {
        let (name, key, def, tagged) = g.pending.remove(0);
        g.write_struct(&name, &key, &def, tagged)?;
    }
    for (side, enum_name) in src.sides {
        g.write_side(side, enum_name)?;
    }
    g.out.push_str(
        "/// Whether a field holds its type's default, which an optional field leaves out.\n\
         #[allow(dead_code)]\nfn is_default<T: Default + PartialEq>(v: &T) -> bool {\n    *v == T::default()\n}\n",
    );
    rustfmt(&g.out)
}

struct Gen<'a> {
    defs: &'a Map<String, Value>,
    out: String,
    /// Each struct written, by name, with the definition it came from, to catch two with one name.
    structs: BTreeMap<String, String>,
    /// Structs still to write: name, where they came from, schema, and whether a side's enum tags it.
    pending: Vec<(String, String, Map<String, Value>, bool)>,
}

/// A field's Rust type and how it's written.
struct FieldType {
    rust: String,
    /// Go always writes it, even when optional and empty: a struct or a fixed-length array.
    always: bool,
    /// It's an `Option`.
    option: bool,
}

impl Gen<'_> {
    /// The definitions a side's `oneOf` lists, in order.
    fn side(&self, side: &str) -> Result<Vec<String>> {
        let union = self
            .defs
            .get(side)
            .ok_or_else(|| anyhow!("no {side} definition"))?;
        let one_of = union
            .get("oneOf")
            .and_then(Value::as_array)
            .ok_or_else(|| anyhow!("{side} has no oneOf"))?;
        one_of
            .iter()
            .map(|r| ref_name(r).ok_or_else(|| anyhow!("{side} lists a non-$ref")))
            .collect()
    }

    fn write_struct(&mut self, name: &str, from: &str, def: &Map<String, Value>, tagged: bool) -> Result<()> {
        if let Some(other) = self.structs.insert(name.to_string(), from.to_string()) {
            bail!("{from} and {other} would both be the struct {name}");
        }
        let props = def
            .get("properties")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let required: BTreeSet<&str> = def
            .get("required")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let mut body = String::new();
        for (key, prop) in &props {
            if tagged && key == "type" {
                continue;
            }
            let prop = prop
                .as_object()
                .ok_or_else(|| anyhow!("{from}.{key} isn't an object"))?;
            let ft = self
                .field_type(prop, &format!("{name}{}", pascal(key)))
                .with_context(|| format!("{from}.{key}"))?;
            if let Some(desc) = prop.get("description").and_then(Value::as_str) {
                for line in wrap(desc, "    /// ") {
                    body.push_str(&line);
                }
            }
            let mut attrs = vec!["default".to_string()];
            let field = field_name(key);
            if field.trim_start_matches("r#") != key {
                attrs.push(format!("rename = \"{key}\""));
            }
            if !required.contains(key.as_str()) && !ft.always {
                attrs.push(if ft.option {
                    "skip_serializing_if = \"Option::is_none\"".to_string()
                } else {
                    "skip_serializing_if = \"is_default\"".to_string()
                });
            }
            let _ = writeln!(
                body,
                "    #[serde({})]\n    pub {field}: {},",
                attrs.join(", "),
                ft.rust
            );
        }
        let desc = def.get("description").and_then(Value::as_str).unwrap_or("");
        let desc = if desc.is_empty() {
            format!("`{from}`.")
        } else {
            format!("`{from}`: {desc}")
        };
        for line in wrap(&desc, "/// ") {
            self.out.push_str(&line);
        }
        let _ = write!(
            self.out,
            "#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]\npub struct {name} {{\n{body}}}\n\n"
        );
        Ok(())
    }

    /// A property's Rust type. `inline` names a struct for an object written out in place.
    fn field_type(&mut self, s: &Map<String, Value>, inline: &str) -> Result<FieldType> {
        let go = s.get("x-go-type").and_then(Value::as_str).unwrap_or("");
        let mut ft = self.plain_type(s, inline)?;
        if go.starts_with('*') && !ft.option {
            ft = FieldType {
                rust: format!("Option<{}>", ft.rust),
                always: false,
                option: true,
            };
        }
        Ok(ft)
    }

    fn plain_type(&mut self, s: &Map<String, Value>, inline: &str) -> Result<FieldType> {
        let plain = |rust: &str| FieldType {
            rust: rust.to_string(),
            always: false,
            option: false,
        };
        if let Some(r) = s.get("$ref") {
            let name = ref_name(&Value::Object(Map::from_iter([("$ref".to_string(), r.clone())])))
                .ok_or_else(|| anyhow!("bad $ref"))?;
            if name == "point" {
                return Ok(FieldType {
                    rust: "[f64; 3]".into(),
                    always: true,
                    option: false,
                });
            }
            let def = self
                .defs
                .get(&name)
                .ok_or_else(|| anyhow!("no definition {name}"))?;
            if def.get("properties").is_none() {
                bail!("{name} isn't an object with properties");
            }
            return Ok(FieldType {
                rust: struct_name(&name),
                always: true,
                option: false,
            });
        }
        if let Some(one_of) = s.get("oneOf").and_then(Value::as_array) {
            let (nulls, others): (Vec<&Value>, Vec<&Value>) = one_of
                .iter()
                .partition(|v| v.get("type").and_then(Value::as_str) == Some("null"));
            if nulls.len() == 1 && others.len() == 1 {
                let inner =
                    self.plain_type(others[0].as_object().ok_or_else(|| anyhow!("bad oneOf"))?, inline)?;
                return Ok(FieldType {
                    rust: format!("Option<{}>", inner.rust),
                    always: false,
                    option: true,
                });
            }
            return Ok(plain("serde_json::Value"));
        }
        let (ty, nullable) = match s.get("type") {
            Some(Value::String(t)) => (t.as_str(), false),
            Some(Value::Array(ts)) => {
                let named: Vec<&str> = ts
                    .iter()
                    .filter_map(Value::as_str)
                    .filter(|t| *t != "null")
                    .collect();
                if named.len() != 1 {
                    return Ok(plain("serde_json::Value"));
                }
                (named[0], ts.len() > named.len())
            }
            _ => return Ok(plain("serde_json::Value")),
        };
        let mut ft = match ty {
            "integer" => plain("i64"),
            "number" => plain("f64"),
            "string" => plain("String"),
            "boolean" => plain("bool"),
            "null" => plain("serde_json::Value"),
            "array" => {
                let items = s.get("items").and_then(Value::as_object);
                let item = match items {
                    Some(items) => self.field_type(items, inline)?.rust,
                    None => "serde_json::Value".to_string(),
                };
                let min = s.get("minItems").and_then(Value::as_u64);
                let max = s.get("maxItems").and_then(Value::as_u64);
                match (min, max) {
                    (Some(a), Some(b)) if a == b => FieldType {
                        rust: format!("[{item}; {a}]"),
                        always: true,
                        option: false,
                    },
                    _ => plain(&format!("Vec<{item}>")),
                }
            }
            "object" => {
                if s.get("properties").is_some() {
                    self.pending
                        .push((inline.to_string(), inline.to_string(), s.clone(), false));
                    FieldType {
                        rust: inline.to_string(),
                        always: true,
                        option: false,
                    }
                } else {
                    match s.get("additionalProperties") {
                        Some(Value::Object(v)) => {
                            let value = self.field_type(v, &format!("{inline}Value"))?.rust;
                            plain(&format!("BTreeMap<String, {value}>"))
                        }
                        _ => plain("serde_json::Value"),
                    }
                }
            }
            other => bail!("no Rust type for type {other}"),
        };
        if nullable && !ft.option {
            ft = FieldType {
                rust: format!("Option<{}>", ft.rust),
                always: false,
                option: true,
            };
        }
        Ok(ft)
    }

    fn write_side(&mut self, side: &str, enum_name: &str) -> Result<()> {
        let union = &self.defs[side];
        let desc = union.get("description").and_then(Value::as_str).unwrap_or("");
        for line in wrap(&format!("`{side}`: {desc}"), "/// ") {
            self.out.push_str(&line);
        }
        let _ = writeln!(
            self.out,
            "#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]\n#[serde(tag = \"type\")]\npub enum {enum_name} {{"
        );
        for name in self.side(side)? {
            let def = &self.defs[&name];
            let tag = def
                .pointer("/properties/type/const")
                .and_then(Value::as_str)
                .ok_or_else(|| anyhow!("{name} has no type const"))?;
            let _ = writeln!(
                self.out,
                "    #[serde(rename = \"{tag}\")]\n    {}({}),",
                pascal(tag),
                struct_name(&name)
            );
        }
        self.out.push_str("}\n\n");
        Ok(())
    }
}

fn ref_name(v: &Value) -> Option<String> {
    let r = v.get("$ref")?.as_str()?;
    r.strip_prefix("#/$defs/").map(str::to_string)
}

/// A definition's struct name: `shownItem` as `ShownItem`, and `client.findPath` as `FindPathFromClient`.
pub fn struct_name(key: &str) -> String {
    match key.split_once('.') {
        Some((side, rest)) => format!("{}From{}", pascal(rest), pascal(side)),
        None => pascal(key),
    }
}

/// `find_path` or `findPath` as `FindPath`.
pub fn pascal(key: &str) -> String {
    key.split(['.', '_', '-', ' '])
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut c = p.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        })
        .collect()
}

/// `costPerTick` as `cost_per_tick`, made safe from Rust's keywords.
pub fn field_name(key: &str) -> String {
    let mut out = String::new();
    let mut prev_lower = false;
    for ch in key.chars() {
        if ch.is_uppercase() {
            if prev_lower {
                out.push('_');
            }
            out.extend(ch.to_lowercase());
            prev_lower = false;
        } else if ch == '-' || ch == '.' {
            out.push('_');
            prev_lower = false;
        } else {
            out.push(ch);
            prev_lower = ch.is_lowercase() || ch.is_ascii_digit();
        }
    }
    match out.as_str() {
        "self" | "super" | "crate" | "Self" => format!("{out}_"),
        k if KEYWORDS.contains(&k) => format!("r#{out}"),
        _ if out.starts_with(|c: char| c.is_ascii_digit()) => format!("_{out}"),
        _ => out,
    }
}

const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "dyn", "else", "enum", "extern", "false", "fn",
    "for", "gen", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return",
    "static", "struct", "trait", "true", "try", "type", "unsafe", "use", "where", "while", "abstract",
    "become", "box", "do", "final", "macro", "override", "priv", "typeof", "unsized", "virtual", "yield",
];

/// Text as comment lines starting with `lead`, wrapped to 110 columns.
fn wrap(text: &str, lead: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = lead.to_string();
    for word in text.split_whitespace() {
        if line.len() + 1 + word.len() > 110 && line.len() > lead.len() {
            lines.push(format!("{}\n", line.trim_end()));
            line = lead.to_string();
        }
        if line.len() > lead.len() {
            line.push(' ');
        }
        line.push_str(word);
    }
    lines.push(format!("{}\n", line.trim_end()));
    lines
}

/// Formats source as `cargo fmt` would, with the workspace's rustfmt.toml.
fn rustfmt(src: &str) -> Result<String> {
    let config = concat!(env!("CARGO_MANIFEST_DIR"), "/../../rustfmt.toml");
    let mut child = Command::new("rustfmt")
        .args(["--edition", "2024", "--emit", "stdout", "--config-path", config])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("running rustfmt")?;
    child
        .stdin
        .take()
        .context("rustfmt's stdin")?
        .write_all(src.as_bytes())?;
    let out = child.wait_with_output()?;
    if !out.status.success() {
        bail!("rustfmt failed on the generated source");
    }
    Ok(String::from_utf8(out.stdout)?)
}

/// A module written from a schema.
pub struct Target {
    pub schema: &'static str,
    /// Its path from the repo root.
    pub output: &'static str,
    pub sides: &'static [(&'static str, &'static str)],
}

/// Every module wanderdelve-codegen writes.
pub const TARGETS: &[Target] = &[
    Target {
        schema: "messages.schema.json",
        output: "crates/wanderdelve-protocol/src/messages.rs",
        sides: &[("fromServer", "ServerMessage"), ("fromClient", "ClientMessage")],
    },
    Target {
        schema: "internal-api.schema.json",
        output: "crates/wanderdelve-protocol/src/rails.rs",
        sides: &[],
    },
];

impl Target {
    /// The module as it should be now.
    pub fn generate(&self) -> Result<String> {
        let path = format!("{}/../../schema/{}", env!("CARGO_MANIFEST_DIR"), self.schema);
        let json = std::fs::read_to_string(&path).with_context(|| format!("reading {path}"))?;
        generate(&Source {
            name: self.schema,
            json: &json,
            sides: self.sides,
        })
    }

    pub fn output_path(&self) -> String {
        format!("{}/../../{}", env!("CARGO_MANIFEST_DIR"), self.output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(struct_name("client.findPath"), "FindPathFromClient");
        assert_eq!(struct_name("clientMove"), "ClientMove");
        assert_eq!(pascal("shownItem"), "ShownItem");
        assert_eq!(field_name("costPerTick"), "cost_per_tick");
        assert_eq!(field_name("type"), "r#type");
        assert_eq!(field_name("move"), "r#move");
        assert_eq!(field_name("self"), "self_");
        assert_eq!(field_name("x2y"), "x2y");
        assert_eq!(field_name("hp"), "hp");
    }

    #[test]
    fn wraps_comments() {
        let long = "word ".repeat(40);
        let lines = wrap(&long, "/// ");
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|l| l.len() <= 111));
    }

    fn generated(schema: &str) -> String {
        generate(&Source {
            name: "test.schema.json",
            json: schema,
            sides: &[("fromServer", "ServerMessage")],
        })
        .unwrap()
    }

    #[test]
    fn writes_messages_and_their_side() {
        let out = generated(
            r##"{"$defs": {
            "fromServer": {"description": "What it sends.", "oneOf": [{"$ref": "#/$defs/hit"}]},
            "hit": {"type": "object", "description": "A hit.", "required": ["type", "at"], "properties": {
                "type": {"const": "hit"},
                "at": {"$ref": "#/$defs/point"},
                "amount": {"type": "integer", "description": "how much"},
                "crit": {"type": "boolean"},
                "spot": {"$ref": "#/$defs/spot"},
                "aim": {"type": "array", "items": {"type": "number"}, "x-go-type": "*[3]float64"},
                "tags": {"type": "object", "additionalProperties": {"type": "string"}},
                "pair": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2},
                "look": {},
                "maybe": {"type": ["string", "null"]},
                "inner": {"type": "object", "properties": {"x": {"type": "number"}}}
            }},
            "spot": {"type": "object", "properties": {"name": {"type": "string"}}},
            "point": {"type": "array", "items": {"type": "number"}}
        }}"##,
        );
        assert!(out.contains("pub enum ServerMessage"), "{out}");
        assert!(out.contains("#[serde(rename = \"hit\")]\n    Hit(Hit)"), "{out}");
        assert!(!out.contains("pub r#type"), "the enum carries type: {out}");
        assert!(out.contains("pub at: [f64; 3],"), "{out}");
        assert!(
            out.contains("skip_serializing_if = \"is_default\")]\n    pub amount: i64"),
            "{out}"
        );
        assert!(out.contains("#[serde(default)]\n    pub spot: Spot,"), "{out}");
        assert!(
            out.contains("skip_serializing_if = \"Option::is_none\")]\n    pub aim: Option<Vec<f64>>"),
            "{out}"
        );
        assert!(out.contains("pub tags: BTreeMap<String, String>"), "{out}");
        assert!(
            out.contains("#[serde(default)]\n    pub pair: [f64; 2],"),
            "{out}"
        );
        assert!(out.contains("pub look: serde_json::Value"), "{out}");
        assert!(out.contains("pub maybe: Option<String>"), "{out}");
        assert!(out.contains("pub inner: HitInner"), "{out}");
        assert!(out.contains("pub struct HitInner"), "{out}");
        assert!(out.contains("/// how much"), "{out}");
    }

    #[test]
    fn refuses_two_structs_with_one_name() {
        let err = generate(&Source {
            name: "t",
            json: r#"{"$defs": {"a_b": {"type": "object", "properties": {}}, "aB": {"type": "object", "properties": {}}}}"#,
            sides: &[],
        })
        .unwrap_err();
        assert!(err.to_string().contains("would both be the struct AB"), "{err}");
    }
}

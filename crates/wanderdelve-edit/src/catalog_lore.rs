//! Lore lives in Markdown assets. Only the YAML header holds fields.
//! Search and version stamps follow v2/loreIndex.js and v2/loreRefs.js.
use crate::catalog::Catalog;
use crate::ready::Found;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use wanderdelve_source::files::Folder;

type Record = Map<String, Value>;
pub const TYPES: [&str; 10] = [
    "people", "faction", "figure", "place", "event", "creature", "item", "belief", "language", "topic",
];
pub const STATUSES: [&str; 3] = ["canon", "draft", "dropped"];
/// The headings a new entry's text starts with, by its type: one for each question worth answering
/// about that kind of thing.
const HEADINGS: [(&str, &[&str]); 9] = [
    (
        "people",
        &["Speech", "Customs", "Homeland", "Neighbours", "History"],
    ),
    (
        "faction",
        &["Purpose", "Members and leaders", "Rivals and allies", "History"],
    ),
    (
        "figure",
        &["Who they were", "What they did", "How they're remembered"],
    ),
    ("place", &["What it was", "What happened here", "What's left"]),
    ("event", &["What happened", "Who was in it", "What came of it"]),
    (
        "creature",
        &[
            "Where they come from",
            "How they live",
            "What people believe about them",
        ],
    ),
    ("item", &["What it is", "Where it's been", "What it does"]),
    (
        "belief",
        &["Who holds it", "What they believe", "What they do about it"],
    ),
    ("language", &["Who speaks it", "How it sounds", "Words and names"]),
];

/// The text a new entry of type `kind` starts with, or "" for none.
pub fn starting_text(kind: &str) -> String {
    let headings = HEADINGS.iter().find(|(k, _)| *k == kind).map_or(&[][..], |h| h.1);
    let headings: Vec<String> = headings.iter().map(|h| format!("## {h}")).collect();
    headings.join("\n\n")
}

fn slug(s: &str) -> bool {
    s.split('-')
        .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
}
fn string<'a>(r: &'a Record, k: &str) -> &'a str {
    r.get(k).and_then(Value::as_str).unwrap_or("")
}

pub fn readable_problems(r: &Record) -> Vec<String> {
    let mut out = Vec::new();
    for k in ["text", "label", "set"] {
        if !r.contains_key(k) {
            continue;
        }
        let s = string(r, k);
        if s.trim().is_empty()
            || (k == "label" && (s.contains('\n') || s.encode_utf16().count() > 80))
            || (k == "set" && s.encode_utf16().count() > 60)
        {
            out.push(format!("invalid readable {k}"));
        }
        if k != "set"
            && s.as_bytes()
                .windows(2)
                .any(|w| w[0] == b'<' && (w[1].is_ascii_alphabetic() || b"!/?".contains(&w[1])))
        {
            out.push(format!("{k} contains an HTML tag"));
        }
    }
    for k in ["look", "inLibrary", "set", "lore"] {
        if r.contains_key(k) && !r.contains_key("text") {
            out.push(format!("{k} needs text"));
        }
    }
    if r.contains_key("look") && !["parchment", "page", "stone", "wood"].contains(&string(r, "look")) {
        out.push("look must be parchment, page, stone or wood".into());
    }
    if r.get("inLibrary").is_some_and(|v| !v.is_boolean()) {
        out.push("inLibrary needs a boolean".into());
    }
    if let Some(refs) = r.get("lore") {
        let mut seen = BTreeSet::new();
        if !refs.as_array().is_some_and(|a| {
            a.iter().all(|v| {
                let Some(m) = v.as_object() else { return false };
                let id = string(m, "entry");
                let checked = string(m, "checked");
                m.len() == 2
                    && slug(id)
                    && seen.insert(id.to_owned())
                    && checked.len() == 8
                    && checked
                        .bytes()
                        .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            })
        }) {
            out.push("lore needs distinct entries with an eight-digit lowercase hex checked version".into());
        }
    }
    out
}

pub fn lore_version(r: &Record) -> String {
    let fields = ["name", "summary", "when", "text"].map(|k| string(r, k));
    let hash = json!(fields)
        .to_string()
        .encode_utf16()
        .fold(2166136261u32, |h, c| (h ^ u32::from(c)).wrapping_mul(16777619));
    format!("{hash:08x}")
}

fn validate(r: &Record) -> Result<(), String> {
    if string(r, "name").trim().is_empty() {
        return Err("lore needs a name".into());
    }
    if !TYPES.contains(&string(r, "type")) || !STATUSES.contains(&string(r, "status")) {
        return Err("unknown lore type or status".into());
    }
    for (k, v) in r {
        let valid = match k.as_str() {
            "id" | "name" | "type" | "status" | "text" | "when" => v.is_string(),
            "summary" => v.as_str().is_some_and(|s| !s.contains('\n')),
            "tags" | "about" => v
                .as_array()
                .is_some_and(|a| a.iter().all(|x| x.as_str().is_some_and(|s| !s.trim().is_empty()))),
            _ => false,
        };
        if !valid {
            return Err(format!("invalid lore field {k}"));
        }
    }
    Ok(())
}

fn read_entry(id: &str, bytes: &[u8]) -> Result<Record, String> {
    let source = std::str::from_utf8(bytes)
        .map_err(|e| e.to_string())?
        .replace("\r\n", "\n");
    let mut lines = source.lines();
    if lines.next() != Some("---") {
        return Err("missing YAML header".into());
    }
    let mut header = String::new();
    loop {
        let line = lines.next().ok_or("unfinished YAML header")?;
        if line.trim_end() == "---" {
            break;
        }
        header.push_str(line);
        header.push('\n');
    }
    let mut r: Record = serde_yaml_ng::from_str(&header).map_err(|e| e.to_string())?;
    for key in ["tags", "about"] {
        if let Some(v) = r.get_mut(key)
            && !v.is_array()
        {
            *v = json!([v]);
        }
    }
    for k in ["name", "type", "status", "summary", "when"] {
        if let Some(v) = r.get_mut(k)
            && (v.is_number() || v.is_boolean())
        {
            *v = json!(v.to_string());
        }
    }
    r.insert("id".into(), json!(id));
    let body = lines.collect::<Vec<_>>().join("\n");
    if !body.trim().is_empty() {
        r.insert("text".into(), json!(body.trim()));
    }
    Ok(r)
}

pub(crate) fn write_entry(f: &Folder, id: &str, r: Option<&Record>) -> Result<(), String> {
    let meta = format!("assets/lore/{id}.json");
    let path = format!("assets/lore/{id}.md");
    let err = |e: wanderdelve_source::Error| e.to_string();
    let metadata = f.read(&meta).map_err(err)?;
    if let Some(bytes) = &metadata {
        let v: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if v["file"] != format!("{id}.md") {
            return Err(format!("{meta} points to a different file"));
        }
    }
    if let Some(r) = r {
        let mut head = r.clone();
        head.remove("id");
        head.remove("text");
        let yaml = serde_yaml_ng::to_string(&head).map_err(|e| e.to_string())?;
        let mut md = format!("---\n{yaml}---\n");
        let body = string(r, "text").trim();
        if !body.is_empty() {
            md.push_str(&format!("\n{body}\n"));
        }
        f.write(&path, md.as_bytes()).map_err(err)?;
        if metadata.is_none() {
            f.write(&meta, format!("{{\n  \"file\": \"{id}.md\"\n}}\n").as_bytes())
                .map_err(err)?;
        }
    } else {
        f.remove(&meta).map_err(err)?;
        f.remove(&path).map_err(err)?;
    }
    Ok(())
}

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// The slugs `s` links to as [[slug]].
pub fn links(s: &str) -> BTreeSet<&str> {
    s.split("[[")
        .skip(1)
        .filter_map(|part| part.split_once("]]").map(|(id, _)| id))
        .filter(|s| slug(s))
        .collect()
}

/// The entries of `entries` that fit, best first, as `{id, name, type, status, summary, score}`.
/// Every word of `query` must match. An exact match counts twice as much as a prefix.
pub fn search_entries(
    entries: &BTreeMap<String, Record>,
    query: &str,
    kind: Option<&str>,
    tag: Option<&str>,
    status: Option<&str>,
) -> Vec<Value> {
    let query = words(query);
    let mut hits = Vec::new();
    for (id, r) in entries {
        if kind.is_some_and(|k| string(r, "type") != k)
            || tag.is_some_and(|t| {
                !r.get("tags").and_then(Value::as_array).is_some_and(|a| {
                    a.iter()
                        .any(|s| s.as_str().is_some_and(|s| s.to_lowercase() == t.to_lowercase()))
                })
            })
            || match status {
                Some("any") => false,
                Some(s) => s != string(r, "status"),
                None => string(r, "status") == "dropped",
            }
        {
            continue;
        }
        let mut scores = vec![0; query.len()];
        for (key, weight) in [
            ("name", 8),
            ("tags", 5),
            ("about", 3),
            ("summary", 3),
            ("text", 1),
        ] {
            let Some(v) = r.get(key) else { continue };
            for s in v
                .as_array()
                .map_or(std::slice::from_ref(v), Vec::as_slice)
                .iter()
                .filter_map(Value::as_str)
            {
                for word in words(s) {
                    for (q, score) in query.iter().zip(&mut scores) {
                        if word.starts_with(q) {
                            *score = (*score).max(if q == &word { weight * 2 } else { weight });
                        }
                    }
                }
            }
        }
        if !scores.contains(&0) {
            let score = scores.iter().sum::<usize>();
            let name = string(r, "name");
            hits.push((std::cmp::Reverse(score),name.to_lowercase(),json!({"id":id,"name":name,"type":string(r,"type"),"status":string(r,"status"),"summary":string(r,"summary"),"score":score})));
        }
    }
    hits.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    hits.into_iter().map(|(_, _, v)| v).collect()
}

impl Catalog {
    /// Entry `id` as it is now, without reading the others.
    fn lore_entry(&self, id: &str) -> Result<Option<Record>, String> {
        if let Some(changed) = self.lore_changes().get(id) {
            return Ok(changed.clone());
        }
        let f = Folder::open(self.folder()).map_err(|e| e.to_string())?;
        let bytes = f
            .read(&format!("assets/lore/{id}.md"))
            .map_err(|e| e.to_string())?;
        bytes.map(|b| read_entry(id, &b)).transpose()
    }

    pub fn lore_entries(&self) -> Result<BTreeMap<String, Record>, String> {
        let f = Folder::open(self.folder()).map_err(|e| e.to_string())?;
        let mut entries = BTreeMap::new();
        for file in f.files("assets/lore").map_err(|e| e.to_string())? {
            let Some(id) = file.strip_suffix(".md").filter(|id| slug(id)) else {
                continue;
            };
            if self.lore_changes().contains_key(id) {
                continue;
            }
            let bytes = f
                .read(&format!("assets/lore/{file}"))
                .map_err(|e| e.to_string())?
                .ok_or("missing lore file")?;
            entries.insert(
                id.to_owned(),
                read_entry(id, &bytes).map_err(|e| format!("{file}: {e}"))?,
            );
        }
        for (id, r) in self.lore_changes() {
            if let Some(r) = r {
                entries.insert(id.clone(), r.clone());
            }
        }
        Ok(entries)
    }

    /// The entries that fit, as `search_entries` finds them.
    pub fn search_lore(
        &self,
        query: &str,
        kind: Option<&str>,
        tag: Option<&str>,
        status: Option<&str>,
    ) -> Result<Vec<Value>, String> {
        Ok(search_entries(&self.lore_entries()?, query, kind, tag, status))
    }

    /// A slug for a new entry called `name`.
    pub fn new_lore_slug(&self, name: &str) -> Result<String, String> {
        let entries = self.lore_entries()?;
        let taken = entries.keys().map(String::as_str).collect();
        Ok(crate::ids::from_name(name, "entry", &taken))
    }

    pub fn show_lore(&mut self, id: &str) -> Result<Value, String> {
        let entries = self.lore_entries()?;
        let r = entries.get(id).ok_or_else(|| format!("no lore entry {id}"))?;
        let version = lore_version(r);
        let missing: Vec<_> = links(string(r, "text"))
            .into_iter()
            .filter(|s| !entries.contains_key(*s))
            .collect();
        let mut backlinks = Vec::new();
        for (other, entry) in &entries {
            if other != id && links(string(entry, "text")).contains(id) {
                backlinks.push(json!({"lore":other,"name":string(entry,"name")}));
            }
        }
        let mut shown = Vec::new();
        for source in self.lore_sources()? {
            let Source {
                land,
                kind,
                key,
                record,
                ..
            } = source;
            if kind == "notes" && mentions(&json!(record), id) {
                backlinks.push(json!({"land":land,"note":key,"name":string(&record,"name")}));
            }
            if let Some(refs) = record.get("lore").and_then(Value::as_array) {
                for item in refs.iter().filter(|v| v["entry"] == id) {
                    shown.push(json!({"land":land,"kind":kind,"id":key,"checked":item["checked"],"recheck":item["checked"]!=version}));
                }
            }
        }
        Ok(json!({"entry":r,"version":version,"missing":missing,"backlinks":backlinks,"shown":shown}))
    }

    pub fn put_lore(&mut self, id: &str, fields: &Record, add: bool) -> Result<Record, String> {
        if !slug(id) {
            return Err("lore slugs use lowercase letters and digits separated by dashes".into());
        }
        let before = self.lore_entry(id)?;
        if add == before.is_some() {
            return Err(if add {
                format!("{id} already exists")
            } else {
                format!("no lore entry {id}")
            });
        }
        let mut r = before.clone().unwrap_or_else(|| {
            Record::from_iter([("type".into(), json!("topic")), ("status".into(), json!("draft"))])
        });
        r.extend(fields.clone());
        r.retain(|_, v| !v.is_null());
        r.insert("id".into(), json!(id));
        validate(&r)?;
        if let Some(text) = r.get_mut("text") {
            *text = json!(text.as_str().unwrap_or_default().trim());
        }
        self.edit_lore(id, before, Some(r.clone()));
        Ok(r)
    }

    pub fn remove_lore(&mut self, id: &str, anyway: bool) -> Result<(), String> {
        let shown = self.show_lore(id)?;
        if !anyway
            && ["backlinks", "shown"]
                .iter()
                .any(|k| shown[k].as_array().is_some_and(|v| !v.is_empty()))
        {
            return Err(format!("other records mention {id}"));
        }
        self.edit_lore(id, shown["entry"].as_object().cloned(), None);
        Ok(())
    }
}

/// An object with text placed on a Land.
struct PlacedReadable {
    land: String,
    /// The file it's in.
    path: String,
    key: String,
    settings: Record,
}

/// The objects with text placed on a package's Lands, as they're saved. Reading them goes over
/// everything placed, so a window reads them on another thread and gives them to its catalog.
pub struct Readables(Vec<PlacedReadable>);

impl Readables {
    /// Reads those of the package in `folder`.
    pub fn read(folder: &std::path::Path) -> Result<Readables, String> {
        Readables::of(&mut Catalog::open(folder)?)
    }

    fn of(catalog: &mut Catalog) -> Result<Readables, String> {
        let mut out = Vec::new();
        for (land, path, placed) in catalog.placement_files()? {
            for p in placed {
                if let (Some(key), Some(settings)) = (p.id, p.settings)
                    && settings.contains_key("text")
                {
                    out.push(PlacedReadable {
                        land: land.clone(),
                        path: path.clone(),
                        key,
                        settings,
                    });
                }
            }
        }
        Ok(Readables(out))
    }

    /// Takes the settings just saved, by file and object.
    pub(crate) fn written(&mut self, changes: &BTreeMap<String, BTreeMap<String, Record>>) {
        for p in &mut self.0 {
            if let Some(now) = changes.get(&p.path).and_then(|m| m.get(&p.key)) {
                p.settings.clone_from(now);
            }
        }
    }
}

/// Something that can show players lore.
#[derive(Clone, Debug, PartialEq)]
pub struct Shower {
    /// The Land it's on, or "" for one of the package's own.
    pub land: String,
    /// items, quests, locations, spawns or objects.
    pub kind: &'static str,
    pub id: String,
    pub name: String,
    /// The entries it shows.
    pub lore: Vec<String>,
}

struct Source {
    land: String,
    kind: &'static str,
    key: String,
    path: Option<String>,
    record: Record,
}

impl Source {
    /// Its name, or its label, or else its id.
    fn name(&self) -> &str {
        ["name", "label"]
            .map(|k| string(&self.record, k))
            .into_iter()
            .find(|n| !n.is_empty())
            .unwrap_or(&self.key)
    }
}

fn mentions(v: &Value, id: &str) -> bool {
    match v {
        Value::String(s) => links(s).contains(id),
        Value::Array(a) => a.iter().any(|v| mentions(v, id)),
        Value::Object(m) => string(m, "people") == id || m.values().any(|v| mentions(v, id)),
        _ => false,
    }
}

/// The entries a note links to: those in [[ ]] anywhere in it, and its `people`.
fn note_links(v: &Value) -> BTreeSet<String> {
    match v {
        Value::String(s) => links(s).into_iter().map(String::from).collect(),
        Value::Array(a) => a.iter().flat_map(note_links).collect(),
        Value::Object(m) => {
            let people = Some(string(m, "people")).filter(|p| slug(p)).map(String::from);
            people
                .into_iter()
                .chain(m.values().flat_map(note_links))
                .collect()
        }
        _ => BTreeSet::new(),
    }
}

fn rename_links(v: &mut Value, from: &str, to: &str) {
    match v {
        Value::String(s) => *s = s.replace(&format!("[[{from}]]"), &format!("[[{to}]]")),
        Value::Array(a) => a.iter_mut().for_each(|v| rename_links(v, from, to)),
        Value::Object(m) => {
            if string(m, "people") == from {
                m.insert("people".into(), json!(to));
            }
            m.values_mut().for_each(|v| rename_links(v, from, to));
        }
        _ => {}
    }
}

pub(crate) fn write_settings(
    f: &Folder,
    path: &str,
    changes: &BTreeMap<String, Record>,
) -> Result<(), String> {
    use wanderdelve_source::placements::{read_lines, write_lines};
    let bytes = f
        .read(path)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("missing {path}"))?;
    let mut list = read_lines(&bytes, path).map_err(|e| e.to_string())?;
    let mut left = changes.clone();
    for p in &mut list {
        if let Some(id) = &p.id
            && let Some(r) = left.remove(id)
        {
            p.settings = Some(r);
        }
    }
    if !left.is_empty() {
        return Err(format!("missing objects in {path}"));
    }
    f.write(path, &write_lines(&list)).map_err(|e| e.to_string())
}

impl Catalog {
    fn lore_sources(&mut self) -> Result<Vec<Source>, String> {
        let mut sources = Vec::new();
        for kind in ["notes", "items", "quests", "locations", "spawns"] {
            let mut records = self.land_records(kind)?;
            records.extend(
                self.of(kind)
                    .map(|(key, r)| (String::new(), key.into(), r.clone())),
            );
            for (land, key, record) in records {
                if (kind == "spawns" && !record.contains_key("npc"))
                    || (kind == "items" && !record.contains_key("text"))
                {
                    continue;
                }
                sources.push(Source {
                    land,
                    kind,
                    key,
                    record,
                    path: None,
                });
            }
        }
        let readables = match self.readables.take() {
            Some(kept) => kept,
            None => Readables::of(self)?,
        };
        for p in &readables.0 {
            let changed = self.object_changes.get(&p.path).and_then(|m| m.get(&p.key));
            sources.push(Source {
                land: p.land.clone(),
                kind: "objects",
                record: changed.unwrap_or(&p.settings).clone(),
                key: p.key.clone(),
                path: Some(p.path.clone()),
            });
        }
        self.readables = Some(readables);
        Ok(sources)
    }

    /// Keeps `readables`, read on another thread, in place of reading them.
    pub fn use_readables(&mut self, readables: Readables) {
        self.readables = Some(readables);
    }

    /// Everything that can show players lore: readable items and objects, quests, locations and
    /// placed NPCs.
    pub fn lore_showers(&mut self) -> Result<Vec<Shower>, String> {
        let sources = self.lore_sources()?;
        Ok(sources
            .into_iter()
            .filter(|s| s.kind != "notes")
            .map(|s| Shower {
                name: s.name().to_string(),
                lore: s
                    .record
                    .get("lore")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v["entry"].as_str().map(String::from))
                    .collect(),
                land: s.land,
                kind: s.kind,
                id: s.key,
            })
            .collect())
    }

    /// Where lore's named that isn't there, but for what dropped entries name, and what shows players
    /// an entry changed since it was checked against it.
    pub(crate) fn lore_not_ready(&mut self) -> Result<Vec<Found>, String> {
        let entries = self.lore_entries()?;
        let mut out = Vec::new();
        let mut missing = |kind: &str, slug: &str, name: &str, verb: &str| {
            out.push(Found {
                kind: "lore",
                id: slug.into(),
                name: name.into(),
                why: "missing".into(),
                say: format!("{kind} {verb} [[{slug}]], a lore entry there isn't"),
                fixes: vec!["write the entry, or change what names it".into()],
                ..Found::default()
            });
        };
        for (id, entry) in entries.iter().filter(|(_, e)| string(e, "status") != "dropped") {
            for slug in links(string(entry, "text")) {
                if slug != id && !entries.contains_key(slug) {
                    missing("the entry", slug, string(entry, "name"), "links to");
                }
            }
        }
        let mut changed = Vec::new();
        for source in self.lore_sources()? {
            let name = source.name().to_string();
            let Source { kind, record, .. } = source;
            let what = match kind {
                "notes" => "the note",
                "items" => "the item",
                "quests" => "the quest",
                "locations" => "the location",
                "spawns" => "the NPC",
                _ => "the object",
            };
            if kind == "notes" {
                for slug in note_links(&json!(record)) {
                    if !entries.contains_key(&slug) {
                        missing(what, &slug, &name, "links to");
                    }
                }
                continue;
            }
            let at = record
                .get("at")
                .and_then(Value::as_array)
                .and_then(|a| Some([a.first()?.as_f64()?, a.last()?.as_f64()?]));
            for shown in record.get("lore").and_then(Value::as_array).into_iter().flatten() {
                let slug = shown["entry"].as_str().unwrap_or("");
                match entries.get(slug) {
                    None => missing(what, slug, &name, "shows"),
                    Some(e) if shown["checked"] != lore_version(e) => changed.push(Found {
                        kind: "lore",
                        id: slug.into(),
                        name: name.clone(),
                        why: "recheck".into(),
                        say: format!(
                            "{what} shows [[{slug}]], which has changed since it was checked against it"
                        ),
                        fixes: vec!["read it against the entry, then mark it checked".into()],
                        at,
                        ..Found::default()
                    }),
                    Some(_) => {}
                }
            }
        }
        out.extend(changed);
        Ok(out)
    }

    fn update_source(&mut self, source: Source, r: Record) -> Result<(), String> {
        if let Some(path) = source.path {
            self.edit_settings(&path, &source.key, source.record, r);
            Ok(())
        } else if source.land.is_empty() {
            self.set_record(source.kind, &source.key, Some(r))
        } else {
            self.set_land_record(&source.land, source.kind, &source.key, Some(r))
        }
    }

    pub fn rename_lore(&mut self, from: &str, to: &str) -> Result<(), String> {
        let entries = self.lore_entries()?;
        if !entries.contains_key(from) {
            return Err(format!("no lore entry {from}"));
        }
        if from == to {
            return Ok(());
        }
        if !slug(to) || entries.contains_key(to) {
            return Err(format!("invalid or taken lore slug {to}"));
        }
        let sources = self.lore_sources()?;
        for (id, r) in entries {
            let mut changed = r.clone();
            if let Some(body) = changed.get_mut("text") {
                rename_links(body, from, to);
            }
            if id == from {
                changed.insert("id".into(), json!(to));
                self.edit_lore(to, None, Some(changed));
                self.edit_lore(from, Some(r), None);
            } else if r != changed {
                self.edit_lore(&id, Some(r), Some(changed));
            }
        }
        for source in sources {
            let mut r = source.record.clone();
            if source.kind == "notes" {
                for (k, v) in &mut r {
                    if k == "people" && v == from {
                        *v = json!(to);
                    } else {
                        rename_links(v, from, to);
                    }
                }
            }
            if let Some(a) = r.get_mut("lore").and_then(Value::as_array_mut) {
                for link in a {
                    if link["entry"] == from {
                        link["entry"] = json!(to);
                    }
                }
            }
            if r != source.record {
                self.update_source(source, r)?;
            }
        }
        Ok(())
    }

    /// Replace the shown entries, preserving earlier stamps, or recheck a single existing one.
    pub fn set_shown_lore(
        &mut self,
        land: &str,
        kind: &str,
        key: &str,
        ids: &[String],
        check: bool,
    ) -> Result<(), String> {
        if kind == "notes" {
            return Err("notes use [[links]]".into());
        }
        let entries = self.lore_entries()?;
        let source = self
            .lore_sources()?
            .into_iter()
            .find(|s| s.kind == kind && s.land == land && s.key == key)
            .ok_or_else(|| format!("no {kind} {key} that can show lore"))?;
        let mut r = source.record.clone();
        let mut refs = r
            .remove("lore")
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let mut showing = Vec::new();
        for id in ids {
            let entry = entries.get(id).ok_or_else(|| format!("no lore entry {id}"))?;
            let new = json!({"entry":id,"checked":lore_version(entry)});
            let old = refs.iter_mut().find(|v| v["entry"] == *id);
            if check {
                *old.ok_or_else(|| format!("{key} does not show {id}"))? = new;
            } else if !showing.iter().any(|v: &Value| v["entry"] == *id) {
                showing.push(old.map(|v| v.clone()).unwrap_or(new));
            }
        }
        if !check {
            refs = showing;
        }
        if !refs.is_empty() {
            r.insert("lore".into(), json!(refs));
        }
        self.update_source(source, r)
    }
}

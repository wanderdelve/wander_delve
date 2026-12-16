//! Package definitions. Units and plans are records. An object, image or template keeps its
//! library fields in metadata alongside the file that play reads.
use crate::catalog::Catalog;
use crate::images::{DECAL_PX, Pixels};
use crate::naming::Named;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use wanderdelve_source::{assets, files::Folder, pretty, records::is_id, written};

pub type Fields = Map<String, Value>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Definition {
    Creature,
    Npc,
    Object,
    Image,
    Structure,
    Template,
    StructureCollection,
}

impl Definition {
    pub fn kind(self) -> &'static str {
        match self {
            Self::Creature => "creatures",
            Self::Npc => "npcs",
            Self::Object => "objects",
            Self::Image => "images",
            Self::Structure => "structures",
            Self::Template => "templates",
            Self::StructureCollection => "structure-collections",
        }
    }
    fn asset(self) -> bool {
        matches!(self, Self::Object | Self::Image | Self::Template)
    }
}

fn folder(c: &Catalog) -> Result<Folder, String> {
    Folder::open(c.folder()).map_err(|e| e.to_string())
}
pub(crate) fn text<'a>(r: &'a Fields, key: &str) -> &'a str {
    r.get(key).and_then(Value::as_str).unwrap_or("")
}
const META: [&str; 6] = ["name", "tags", "collection", "set", "source", "notes"];

/// Write only the named pair. A mixed package can have unrelated assets of any size.
pub(crate) fn write_asset(f: &Folder, kind: &str, id: &str, record: Option<&Fields>) -> Result<(), String> {
    let err = |e: wanderdelve_source::Error| e.to_string();
    let old = assets::meta(f, kind, id).map_err(err)?;
    let suffix = match kind {
        "objects" => "object",
        "images" => "image",
        _ => "structure",
    };
    // A template's file keeps its library fields too.
    let apart = kind != "templates";
    let (dir, base) = id
        .rsplit_once('/')
        .map_or((String::new(), id), |(dir, base)| (format!("{dir}/"), base));
    let name = old
        .as_ref()
        .and_then(|m| m.get("file"))
        .and_then(Value::as_str)
        .map_or_else(|| format!("{base}.{suffix}.json"), str::to_owned);
    if !wanderdelve_source::files::is_name(&name) || name.strip_suffix(".json").is_none_or(is_id) {
        return Err(format!("invalid asset filename {name}"));
    }
    let path = format!("assets/{kind}/{dir}{name}");
    let meta_path = format!("assets/{kind}/{id}.json");
    let Some(r) = record else {
        if old.is_some() {
            f.remove(&path).map_err(err)?;
            f.remove(&meta_path).map_err(err)?;
        }
        return Ok(());
    };
    let mut meta = old.unwrap_or_default();
    let mut body = r.clone();
    for key in META {
        if let Some(value) = r.get(key) {
            meta.insert(key.into(), value.clone());
        } else {
            meta.remove(key);
        }
        if apart {
            body.remove(key);
        }
    }
    if apart {
        body.remove("id");
    }
    if kind == "images" {
        meta.insert("kind".into(), json!(text(r, "kind")));
    }
    meta.insert("file".into(), json!(name));
    let disk = f.read(&meta_path).map_err(err)?;
    let stamped = written::to_write(&meta, disk.as_deref(), None);
    let body = Value::Object(body);
    let previous = f.read(&path).map_err(err)?;
    if previous.is_some() && disk.is_none() {
        return Err(format!("{path} already exists"));
    }
    let previous_body = previous
        .as_deref()
        .and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok());
    if previous_body.as_ref() != Some(&body) {
        f.write(&path, &pretty(&body)).map_err(err)?;
    }
    let bytes = pretty(&stamped);
    if disk.as_deref() != Some(&bytes) {
        f.write(&meta_path, &bytes).map_err(err)?;
    }
    Ok(())
}

/// Where a piece names a palette colour: its own, the one laid over it, and the one it shades into.
const PALETTE_AT: [&str; 3] = ["/color", "/over/color", "/ramp"];

/// The inks that name a palette's colours, in its order, as what's written on a piece is in.
pub(crate) const PALETTE_INKS: &str = "abcdefghijklmnopqrstuvwxyz";

/// The inks of what's written on an object's pieces that name a palette colour.
fn written_inks(object: &mut Value) -> impl Iterator<Item = (&mut Value, usize)> {
    let pieces = object["pieces"].as_array_mut().into_iter().flatten();
    let texts = pieces
        .filter_map(|p| p.get_mut("texts")?.as_array_mut())
        .flatten();
    texts.filter_map(|t| {
        let ink = t.get_mut("ink")?;
        let n = PALETTE_INKS.find(ink.as_str().filter(|s| s.len() == 1)?)?;
        Some((ink, n))
    })
}

/// The names of what's written on an object's pieces.
pub(crate) fn text_names(object: &Value) -> BTreeSet<String> {
    let pieces = object["pieces"].as_array().into_iter().flatten();
    let texts = pieces.filter_map(|p| p["texts"].as_array()).flatten();
    texts
        .filter_map(|t| t["name"].as_str().map(str::to_owned))
        .collect()
}

/// The numbers of the palette colours an object's pieces use, and what's written on them. A piece
/// that doesn't say uses the first.
pub fn palette_used(object: &Value) -> BTreeSet<usize> {
    let mut used = BTreeSet::new();
    for p in object["pieces"].as_array().into_iter().flatten() {
        used.insert(p["color"].as_u64().unwrap_or_default() as usize);
        for at in &PALETTE_AT[1..] {
            used.extend(p.pointer(at).and_then(Value::as_u64).map(|n| n as usize));
        }
    }
    used.extend(written_inks(&mut object.clone()).map(|(_, n)| n));
    used
}

/// Has an object's pieces and what's written on them keep their colours as its palette's entries
/// move, each from its number to `to` of it.
pub fn renumber_palette(object: &mut Value, to: impl Fn(usize) -> usize) {
    for p in object["pieces"].as_array_mut().into_iter().flatten() {
        for at in PALETTE_AT {
            if let Some(v) = p.pointer_mut(at)
                && let Some(n) = v.as_u64()
            {
                *v = json!(to(n as usize));
            }
        }
    }
    for (ink, n) in written_inks(object) {
        if let Some(c) = PALETTE_INKS.chars().nth(to(n)) {
            *ink = json!(c.to_string());
        }
    }
}

impl Catalog {
    /// Lists just this package's definitions, including unsaved additions and edits.
    pub fn definitions(&self, what: Definition) -> Result<Vec<Named>, String> {
        let kind = what.kind();
        let mut names = BTreeMap::new();
        if what.asset() {
            for a in assets::list(&folder(self)?, kind).map_err(|e| e.to_string())? {
                names.insert(a.id, text(&a.meta, "name").to_string());
            }
            for ((k, id), v) in &self.asset_changes {
                if k == kind {
                    if let Some(r) = v {
                        names.insert(id.clone(), text(r, "name").into());
                    } else {
                        names.remove(id);
                    }
                }
            }
        } else {
            for (id, r) in self.of(kind) {
                names.insert(
                    id.into(),
                    r.get("name")
                        .or_else(|| r.get("$overrides"))
                        .and_then(Value::as_str)
                        .unwrap_or(id)
                        .into(),
                );
            }
        }
        let mut rows: Vec<_> = names.into_iter().map(|(id, name)| Named { id, name }).collect();
        rows.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
        Ok(rows)
    }

    /// This package's images changed since it was opened, saved or not, as they are now by id, with
    /// None for one removed.
    pub fn changed_images(&self) -> BTreeMap<&str, Option<&Fields>> {
        let saved = self.saved_images.iter().map(|(id, r)| (id.as_str(), r.as_ref()));
        let unsaved = self
            .asset_changes
            .iter()
            .filter(|((kind, _), _)| kind == "images");
        let unsaved = unsaved.map(|((_, id), r)| (id.as_str(), r.as_ref()));
        saved.chain(unsaved).collect()
    }

    pub fn definition(&self, what: Definition, id: &str) -> Result<Fields, String> {
        let kind = what.kind();
        let missing = || format!("no {kind} entry {id} in {}", self.slug());
        if !what.asset() {
            return self.get(kind, id).cloned().ok_or_else(missing);
        }
        if let Some(v) = self.asset_changes.get(&(kind.into(), id.into())) {
            return v.clone().ok_or_else(missing);
        }
        let a = assets::read_one(&folder(self)?, kind, id)
            .map_err(|e| e.to_string())?
            .ok_or_else(missing)?;
        let mut r: Fields = serde_json::from_slice(&a.bytes).map_err(|e| format!("{kind}/{id}: {e}"))?;
        for k in META {
            if let Some(v) = a.meta.get(k) {
                r.insert(k.into(), v.clone());
            }
        }
        r.insert("id".into(), json!(id));
        Ok(r)
    }

    pub(crate) fn fresh_definition_id(&self, what: Definition, name: &str) -> Result<String, String> {
        let mut taken = self
            .definitions(what)?
            .into_iter()
            .map(|r| r.id)
            .collect::<BTreeSet<_>>();
        Ok(crate::building::new_id(
            name,
            [taken.len() as f64, 0., 0.],
            &mut taken,
        ))
    }

    pub fn add_definition(
        &mut self,
        what: Definition,
        name: &str,
        fields: &Fields,
    ) -> Result<Fields, String> {
        let id = match fields.get("id") {
            Some(Value::String(id)) if is_id(id) => id.clone(),
            Some(_) => return Err("invalid definition id".into()),
            None => self.fresh_definition_id(what, name)?,
        };
        if self.definitions(what)?.iter().any(|n| n.id == id) {
            return Err(format!("{id} already exists"));
        }
        let defaults = match what {
            Definition::Creature | Definition::Npc if fields.contains_key("$overrides") => json!({}),
            Definition::Creature => {
                json!({"creatureType":"beast","look":{"body":"wolf"},"reaction":"hostile"})
            }
            Definition::Npc => {
                json!({"creatureType":"humanoid","look":{"body":"humanoid"},"reaction":"friendly"})
            }
            Definition::Object => {
                json!({"palette":[{"color":"#987654"}],"pieces":[{"type":"box","size":[1,1,1],"at":[0,0.5,0],"turn":[0,0,0],"color":0}]})
            }
            Definition::Image => {
                json!({"kind": "decal", "rows": Pixels::clear(DECAL_PX).rows()})
            }
            Definition::Structure => crate::catalog_structures::starter_plan(),
            Definition::Template => json!({"objects":[],"slabs":[]}),
            Definition::StructureCollection => json!({}),
        };
        let mut r = defaults.as_object().unwrap().clone();
        if !fields.contains_key("$overrides") || !name.is_empty() {
            r.insert("name".into(), json!(name.trim()));
        }
        r.extend(fields.clone());
        r.insert("id".into(), json!(id));
        self.store_definition(what, &id, None, r)
    }

    /// Null clears a field. Nested arrays are replaced as a whole or edited with edit_part.
    pub fn change_definition(
        &mut self,
        what: Definition,
        id: &str,
        fields: &Fields,
    ) -> Result<Fields, String> {
        let before = self.definition(what, id)?;
        let mut r = before.clone();
        for (k, v) in fields {
            if k == "id" {
                return Err("a definition's id stays the same".into());
            }
            if v.is_null() && !before.contains_key("$overrides") {
                r.remove(k);
            } else {
                r.insert(k.clone(), v.clone());
            }
        }
        self.store_definition(what, id, Some(before), r)
    }

    /// Edit a list by JSON pointer, such as /pieces or /floors/0/walls/2/openings.
    /// No index appends. No value removes the indexed entry.
    pub fn edit_part(
        &mut self,
        what: Definition,
        id: &str,
        path: &str,
        index: Option<usize>,
        value: Option<Value>,
    ) -> Result<Fields, String> {
        let before = self.definition(what, id)?;
        let mut v = json!(before);
        // A palette index names the same swatch after a preceding swatch is taken away.
        if what == Definition::Object
            && path == "/palette"
            && value.is_none()
            && let Some(i) = index
        {
            if palette_used(&v).contains(&i) {
                return Err(format!("a piece uses colour {i}"));
            }
            for id in crate::images::worn(&v) {
                let image = json!(self.image(&id));
                let rows = image["rows"].as_array().into_iter().flatten();
                if i < crate::images::palette_held(rows.filter_map(Value::as_str)) {
                    return Err(format!(
                        "image {id}, which it wears, is painted in colour {i} or one after it"
                    ));
                }
            }
            renumber_palette(&mut v, |colour| if colour > i { colour - 1 } else { colour });
        }
        let (parent, key) = path.rsplit_once('/').ok_or("give a list path starting with /")?;
        let m = v
            .pointer_mut(parent)
            .and_then(Value::as_object_mut)
            .ok_or_else(|| format!("no object at {parent}"))?;
        let list = m
            .entry(key)
            .or_insert(json!([]))
            .as_array_mut()
            .ok_or("expected a list")?;
        match (index, value) {
            (None, Some(item)) => list.push(item),
            (Some(i), Some(item)) if i < list.len() => list[i] = item,
            (Some(i), None) if i < list.len() => {
                list.remove(i);
            }
            _ => return Err(format!("no such entry in {path}")),
        }
        let Value::Object(r) = v else { unreachable!() };
        self.store_definition(what, id, Some(before), r)
    }

    fn store_definition(
        &mut self,
        what: Definition,
        id: &str,
        before: Option<Fields>,
        mut r: Fields,
    ) -> Result<Fields, String> {
        if text(&r, "name").trim().is_empty()
            && !(matches!(what, Definition::Creature | Definition::Npc) && r.contains_key("$overrides"))
        {
            return Err("give a name".into());
        }
        if r.get("tags").is_some_and(|v| {
            !v.as_array().is_some_and(|tags| {
                tags.iter()
                    .all(|t| t.as_str().is_some_and(|s| !s.trim().is_empty()))
            })
        }) {
            return Err("tags must be a list of names".into());
        }
        if r.contains_key("file") || r.contains_key("$written") {
            return Err("the package manages file and stamp fields".into());
        }
        match what {
            Definition::Creature | Definition::Npc => self.prepare_unit(what, &mut r, before.as_ref())?,
            Definition::Structure => self.prepare_plan(id, &mut r, before.as_ref())?,
            Definition::Object => crate::catalog_objects::prepare_object(&mut r, before.as_ref())?,
            Definition::Image => crate::images::check(&r)?,
            Definition::Template => self.check_template(&r)?,
            Definition::StructureCollection => {}
        }
        if what.asset() {
            self.edit_asset(what.kind(), id, before, Some(r.clone()));
        } else {
            self.set_record(what.kind(), id, Some(r.clone()))?;
        }
        Ok(r)
    }

    pub fn remove_definition(&mut self, what: Definition, id: &str, anyway: bool) -> Result<(), String> {
        let before = self.definition(what, id)?;
        if !anyway {
            let uses = self.definition_uses(what, id)?;
            if !uses.is_empty() {
                return Err(format!("{id} is used by {}", uses.join(", ")));
            }
        }
        if what.asset() {
            self.edit_asset(what.kind(), id, Some(before), None);
            Ok(())
        } else {
            self.set_record(what.kind(), id, None)
        }
    }
}

/// Find references by their field name, including references nested in a spawn
/// area, quest objective, template or floor.
fn mentions(v: &Value, keys: &[&str], names: &BTreeSet<String>) -> bool {
    match v {
        Value::Array(a) => a.iter().any(|v| mentions(v, keys, names)),
        Value::Object(m) => m.iter().any(|(k, v)| {
            let named = v.as_str().is_some_and(|v| names.contains(v));
            keys.contains(&k.as_str()) && named || mentions(v, keys, names)
        }),
        _ => false,
    }
}

impl Catalog {
    pub fn definition_uses(&mut self, what: Definition, id: &str) -> Result<Vec<String>, String> {
        self.uses_of_any(what, &[id.to_owned()])
    }

    /// Where any of `ids` are used, each place once.
    pub(crate) fn uses_of_any(&mut self, what: Definition, ids: &[String]) -> Result<Vec<String>, String> {
        let keys: &[&str] = match what {
            Definition::Creature => &["creature", "kill", "mob"],
            Definition::Npc => &["npc"],
            Definition::Object => &["type", "object", "objectKind", "near"],
            Definition::Image => &["image"],
            Definition::Template => &["template"],
            Definition::Structure => &["structure", "revisionOf"],
            Definition::StructureCollection => &["collection"],
        };
        let qualified = ids.iter().map(|id| format!("{}:{id}", self.slug()));
        let names: BTreeSet<String> = ids.iter().cloned().chain(qualified).collect();
        let used = |r: &Fields| mentions(&json!(r), keys, &names);
        let mut uses = Vec::new();
        for kind in [
            "placed-structures",
            "spawns",
            "spawn-areas",
            "quests",
            "hubs",
            "camps",
            "zones",
            "slabs",
        ] {
            for (land, key, r) in self.land_records(kind)? {
                if used(&r) {
                    uses.push(format!("{land}/{kind}/{key}"));
                }
            }
        }
        for kind in ["structures", "items", "professions", "classes", "origins"] {
            for (key, r) in self.of(kind) {
                if used(r) {
                    uses.push(format!("{kind}/{key}"));
                }
            }
        }
        let worn_by: &[Definition] = match what {
            Definition::Object | Definition::Structure => &[Definition::Template],
            Definition::Image => &[Definition::Object, Definition::Template],
            _ => &[],
        };
        for by in worn_by {
            for row in self.definitions(*by)? {
                if used(&self.definition(*by, &row.id)?) {
                    uses.push(format!("{}/{}", by.kind(), row.id));
                }
            }
        }
        if matches!(what, Definition::Object | Definition::Template) {
            let f = folder(self)?;
            for land in self.lands()? {
                for (dir, suffix) in [("placements", ".jsonl"), ("caves", ".objects.jsonl")] {
                    let root = format!("lands/{land}/{dir}");
                    for file in f.files(&root).map_err(|e| e.to_string())? {
                        if !file.ends_with(suffix) {
                            continue;
                        }
                        let path = format!("{root}/{file}");
                        let bytes = f
                            .read(&path)
                            .map_err(|e| e.to_string())?
                            .ok_or("missing placement file")?;
                        if wanderdelve_source::placements::read_lines(&bytes, &path)
                            .map_err(|e| e.to_string())?
                            .iter()
                            .any(|p| match what {
                                Definition::Object => names.contains(&p.kind),
                                _ => p.settings.as_ref().is_some_and(used),
                            })
                        {
                            uses.push(path);
                        }
                    }
                }
            }
        }
        Ok(uses)
    }
}

impl Catalog {
    pub fn check_definition(&mut self, what: Definition, id: &str) -> Result<(), String> {
        let mut r = self.definition(what, id)?;
        if text(&r, "name").trim().is_empty()
            && !(matches!(what, Definition::Creature | Definition::Npc) && r.contains_key("$overrides"))
        {
            return Err("give a name".into());
        }
        match what {
            Definition::Creature | Definition::Npc => self.prepare_unit(what, &mut r, None),
            Definition::Structure => {
                let details = self.plan_details(&r, [0., 0.])?;
                if let Some(p) = details["problems"][0].as_str() {
                    return Err(p.into());
                }
                Ok(())
            }
            Definition::Object => crate::catalog_objects::prepare_object(&mut r, None),
            Definition::Image => crate::images::check(&r),
            Definition::Template => self.check_template(&r),
            Definition::StructureCollection => Ok(()),
        }
    }
}

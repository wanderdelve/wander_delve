//! Geometry forms follow the package schemas. Retain fields the author hasn't touched,
//! including baked data and settings on individual pieces.
use super::{
    Catalog, Kind, Named, Value,
    drawing::{Lists, Picture},
    json, word,
};
use crate::form::{self, Opts};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use wanderdelve_edit::{
    catalog_definitions::{palette_used, renumber_palette},
    images::palette_held,
};
use wanderdelve_ground::StructureLooks;
use wanderdelve_render::objects::primitives::TYPES;

/// The images in the packages it's among, and its own as they are now.
fn images(c: &Catalog) -> Result<Vec<Named>, String> {
    let mut out = c.definitions(Kind::Image)?;
    for m in c.set().into_iter().flat_map(|set| set.members()) {
        if m.slug() == c.slug() {
            continue;
        }
        for a in wanderdelve_source::assets::list(&m.folder, "images").unwrap_or_default() {
            let name = a.meta.get("name").and_then(Value::as_str).unwrap_or(&a.id);
            out.push(Named {
                name: name.to_owned(),
                id: a.id,
            });
        }
    }
    out.sort_by_key(|i| i.name.to_lowercase());
    Ok(out)
}

/// The images an object can wear, as they look now.
fn pictures(c: &Catalog) -> Result<Vec<Picture>, String> {
    let own = c.definitions(Kind::Image)?;
    let kept = c.set().map(crate::packages::catalogue);
    let changed = c.changed_images();
    let drawn = |id: &str| match changed.get(id) {
        Some(r) => wanderdelve_edit::images::drawn(&json!(r)).map(std::sync::Arc::new),
        None => kept.as_ref()?.images.get(id).cloned(),
    };
    let pictured = images(c)?.into_iter().filter_map(|i| {
        Some(Picture {
            image: drawn(&i.id)?,
            own: own.iter().any(|o| o.id == i.id),
            id: i.id,
            name: i.name,
        })
    });
    Ok(pictured.collect())
}

/// The objects in the other packages it's among.
fn others_objects(c: &Catalog) -> Vec<Named> {
    let mut out = vec![];
    for m in c.set().into_iter().flat_map(|set| set.members()) {
        if m.slug() == c.slug() {
            continue;
        }
        for a in wanderdelve_source::assets::list(&m.folder, "objects").unwrap_or_default() {
            let name = a.meta.get("name").and_then(Value::as_str).unwrap_or(&a.id);
            out.push(Named {
                id: format!("{}:{}", m.slug(), a.id),
                name: name.to_owned(),
            });
        }
    }
    out
}

/// The themes and opening styles a structure can name, its own package's by bare id.
fn looks(c: &Catalog) -> Lists {
    let mut lists = Lists::default();
    let Some(set) = c.set() else { return lists };
    let looks = StructureLooks::of(set, c.slug());
    lists.looks = Some(looks);
    let own = format!("{}:", c.slug());
    let named = |(id, v): (&String, &Value)| Named {
        id: id.clone(),
        name: v["name"].as_str().unwrap_or(id).to_owned(),
    };
    let listed = |id: &str| !id.starts_with(&own);
    lists.themes = looks
        .themes
        .iter()
        .filter(|(id, _)| listed(id))
        .map(named)
        .collect();
    for (id, style) in looks.openings.iter().filter(|(id, _)| listed(id)) {
        // A style with a window's parts is no door's, and one that hangs a door no window's.
        let has = |keys: &[&str]| {
            let set = |k: &&str| !form::is_blank(&style[*k]) && style[*k] != false;
            keys.iter().any(set)
        };
        if !has(&["mullions", "lattice", "shutters", "glass"]) {
            lists.doors.push(named((id, style)));
        }
        if !has(&["door", "portcullis"]) {
            lists.windows.push(named((id, style)));
        }
    }
    lists.hulls = looks
        .hull_shapes()
        .filter(|(id, _)| listed(id))
        .map(|(id, name)| Named {
            id: id.to_owned(),
            name: name.to_owned(),
        })
        .collect();
    for list in [
        &mut lists.themes,
        &mut lists.doors,
        &mut lists.windows,
        &mut lists.hulls,
    ] {
        list.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    }
    lists
}

pub(super) struct Choices {
    /// What a structure's floors can wear.
    pub lists: Lists,
    pub units: Value,
    /// Each body's colorations by name, for a unit's look to pick from.
    pub colorations: Colorations,
    pub bases: Vec<Named>,
    pub objects: Vec<Named>,
    structures: Vec<Named>,
    collections: Vec<Named>,
    /// The collections objects and images are in, by name.
    pub shelves: BTreeSet<String>,
}
impl Choices {
    pub fn read(c: &mut Catalog, k: Kind) -> Result<Self, String> {
        let unit = matches!(k, Kind::Creature | Kind::Npc);
        let mut objects = vec![];
        if matches!(k, Kind::Structure | Kind::Template) {
            objects = c.definitions(Kind::Object)?;
            objects.extend(others_objects(c));
        }
        if k == Kind::Image {
            objects = c.definitions(Kind::Object)?;
        }
        let mut lists = Lists::default();
        if matches!(k, Kind::Structure | Kind::Template) {
            lists = looks(c);
            lists.images = images(c)?;
            lists.objects = objects.clone();
            lists.objects.sort_by_key(|o| o.name.to_lowercase());
        }
        if k == Kind::Object {
            lists.pictures = pictures(c)?;
        }
        if k == Kind::Template {
            // A structure's older versions are kept for where they're placed, not to place again.
            lists.structures = c.nameable("structures");
            lists.structures.retain(|s| {
                let plan = c.named("structures", &s.id);
                plan.is_some_and(|p| !p.contains_key("revisionOf"))
            });
        }
        Ok(Self {
            lists,
            units: if unit { c.unit_choices() } else { Value::Null },
            colorations: if unit {
                colorations(c)
            } else {
                Colorations::default()
            },
            bases: if unit {
                c.nameable(k.kind())
                    .into_iter()
                    .filter(|n| n.id.contains(':'))
                    .collect()
            } else {
                vec![]
            },
            objects,
            structures: if k == Kind::Template {
                c.nameable("structures")
            } else {
                vec![]
            },
            collections: c.definitions(Kind::StructureCollection)?,
            shelves: if matches!(k, Kind::Object | Kind::Image) {
                c.collections()?
            } else {
                BTreeSet::new()
            },
        })
    }
}
/// Each body's colorations, by its name.
pub(super) type Colorations = std::rc::Rc<std::collections::BTreeMap<String, Vec<String>>>;

/// The colorations of the bodies in the packages read, as the preview draws them.
fn colorations(c: &Catalog) -> Colorations {
    let Some(set) = c.set() else {
        return Colorations::default();
    };
    let names = |body: &wanderdelve_render::characters::bodies::BodyDef| {
        let named = body.colorations.iter().filter_map(|c| c["name"].as_str());
        named.map(str::to_string).collect()
    };
    let kit = crate::packages::kit(set);
    Colorations::new(
        kit.bodies
            .iter()
            .map(|(id, b)| (id.to_string(), names(b)))
            .collect(),
    )
}

pub(super) fn options(v: &Value) -> Opts {
    form::owned(
        v.as_array()
            .into_iter()
            .flatten()
            .map(|n| {
                let id = n.as_str().unwrap_or_else(|| word(n, "id"));
                let name = n["name"].as_str().unwrap_or(id);
                (id.into(), name.into())
            })
            .collect(),
    )
}
macro_rules! schema {
    ($name:ident,$file:literal) => {
        static $name: LazyLock<Value> = LazyLock::new(|| {
            serde_json::from_str(include_str!(concat!(
                "../../../../../schema/",
                $file,
                ".schema.json"
            )))
            .unwrap()
        });
    };
}
schema!(OBJECT, "object");
schema!(STRUCTURE, "structure");
schema!(TEMPLATE, "template");
schema!(SLAB, "slab");

fn resolve<'a>(s: &'a Value, held: &Value) -> &'a Value {
    if let Some(path) = s["$ref"].as_str() {
        let (file, pointer) = path.split_once('#').unwrap_or((path, ""));
        let src = if file == "slab.schema.json" || pointer == "/properties/surface" {
            &*SLAB
        } else {
            &*STRUCTURE
        };
        if let Some(schema) = src.pointer(pointer) {
            return resolve(schema, held);
        }
    }
    if s["properties"].is_null()
        && let Some(ways) = s["oneOf"].as_array()
    {
        for way in ways {
            if way["properties"]["kind"]["const"] == held["kind"] && !held["kind"].is_null() {
                return way;
            }
            if way["properties"]["kind"]["enum"]
                .as_array()
                .is_some_and(|a| a.contains(&held["kind"]))
            {
                return way;
            }
            if held.is_object() && held["kind"].is_null() && way["type"] == "object" {
                return way;
            }
            if held.is_string() && way["enum"].is_array() {
                return way;
            }
        }
        if let Some(first) = ways.first() {
            return first;
        }
    }
    s
}
pub(super) fn starter_slab() -> Value {
    json!({"at":[0,1,0],"turn":[0,0,0],"outline":[[-4,-4],[4,-4],[4,4],[-4,4]],"thickness":1,"surface":"stone"})
}

/// The schema of a list of numbers, such as a corner, if `s` is one.
fn points(s: &Value) -> Option<&Value> {
    let s = resolve(s, &Value::Null);
    let numbers = s["items"]["type"] == "number" || s["prefixItems"][0]["type"] == "number";
    (s["type"] == "array" && numbers).then_some(s)
}

/// A square outline of corners as `corner` says they are: on the ground in feet, shares of a box
/// from its middle, or standing up where they have three numbers.
fn outline(corner: &Value) -> Value {
    if corner["minItems"] == 3 {
        return json!([[-1, 0, 0], [1, 0, 0], [1, 2, 0], [-1, 2, 0]]);
    }
    let half = if corner["items"]["maximum"] == 0.5 {
        json!(0.5)
    } else {
        json!(4)
    };
    let less = number_less(&half);
    json!([[less, less], [half, less], [half, half], [less, half]])
}

fn number_less(n: &Value) -> Value {
    form::number_value(-n.as_f64().unwrap_or_default())
}

/// Lists packed as text by what makes them, which no one can type.
const PACKED: [&str; 2] = ["tubes", "cards"];
/// What a structure's plan has written out for it, from what its author draws.
const WRITTEN: [&str; 3] = ["passage", "shared", "doors"];

/// Whether the form can fill in what field `key`, `s`, holds. Some the schema leaves unsaid.
fn can_fill(key: &str, s: &Value) -> bool {
    if PACKED.contains(&key) || WRITTEN.contains(&key) {
        return false;
    }
    let s = resolve(s, &Value::Null);
    match s["type"].as_str() {
        Some("array") => s["items"].is_object() || s["prefixItems"].is_array(),
        Some("object") => s["properties"].is_object() || s["additionalProperties"].is_object(),
        _ => true,
    }
}

fn blank(key: &str, s: &Value, n: usize) -> Value {
    let s = resolve(s, &Value::Null);
    if let Some(v) = s["enum"].as_array().and_then(|a| a.first()) {
        return v.clone();
    }
    if !s["const"].is_null() {
        return s["const"].clone();
    }
    match (key, s["type"].as_str().unwrap_or_default()) {
        ("palette", "object") => json!({"color":"#987654"}),
        ("pieces", "object") if s["properties"]["size"].is_object() => {
            json!({"type":"box","size":[1,1,1],"turn":[0,0,0],"at":[0,0.5,0],"color":0})
        }
        ("pieces", "object") => json!({"op":"add","rect":[-10,-10,10,10]}),
        ("light", "object") => {
            json!({"color":"#ffcf99","motion":"steady","radius":12,"strength":1,"at":[0,1,0]})
        }
        ("floors", "object") => {
            json!({"id":format!("floor{}",n+1),"y":n*12,"height":12,"areas":[[[-10,-20],[10,-20],[10,0],[-10,0]]]})
        }
        ("walls" | "lines", "object") => json!({"from":[-10,0],"to":[10,0]}),
        ("openings", "object") => json!({"kind":"doorway","along":2,"width":5,"height":9}),
        ("connections", "object") => {
            json!({"kind":"stairs","lower":"ground","upper":"floor2","foot":[0,0],"head":[0,-16],"width":5,"steps":16})
        }
        ("roofs", "object") => {
            json!({"outline":[[-10,-20],[10,-20],[10,0],[-10,0]],"y":12,"style":"gable","pitch":35})
        }
        ("slabs", "object") => starter_slab(),
        ("objects", "object") => json!({"type":"","at":[0,0],"scale":1}),
        ("structures", "object") => json!({"structure":"","at":[0,0,0],"turn":0}),
        ("outline" | "areas" | "holes", "array") if points(&s["items"]).is_some() => {
            outline(points(&s["items"]).expect("checked"))
        }
        ("areas" | "holes", "array") => json!([blank(key, &s["items"], 0)]),
        ("size", "array") => json!([1, 1]),
        ("step", "array") => json!([0, 4, 0]),
        ("color", "string") => json!("#ffffff"),
        (_, "object") => {
            let mut obj = json!({});
            for k in s["required"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                obj[k] = blank(k, &s["properties"][k], 0);
            }
            obj
        }
        (_, "array") => {
            let count = s["minItems"].as_u64().unwrap_or(0).min(16);
            let item = resolve(&s["items"], &Value::Null);
            let one = || match item["type"].as_str() {
                Some("array" | "object") => blank(key, item, 0),
                _ => json!(0),
            };
            Value::Array((0..count).map(|_| one()).collect())
        }
        (_, "boolean") => json!(true),
        (_, "integer" | "number") => match (s.get("minimum"), s["maximum"].as_f64()) {
            (Some(least), _) => least.clone(),
            (None, Some(most)) if most < 1. => json!(most),
            _ => json!(1),
        },
        _ => json!(""),
    }
}

/// The fields every definition has: its name, tags and notes.
pub(super) fn identity(ui: &mut egui::Ui, v: &mut Value) {
    let fields = [form::text("name"), form::words("tags"), form::area("notes")];
    if let Some(v) = v.as_object_mut() {
        form::draw(ui, ui.scope_id().with("identity"), &fields, v);
    }
}

pub(super) fn draw(ui: &mut egui::Ui, v: &mut Value, k: Kind, c: &Choices) {
    identity(ui, v);
    if k == Kind::StructureCollection {
        return;
    }
    let schema = match k {
        Kind::Object => &*OBJECT,
        Kind::Template => &*TEMPLATE,
        _ => &*STRUCTURE,
    };
    if matches!(k, Kind::Template | Kind::Object) {
        if k == Kind::Object {
            super::gallery::pick_collection(ui, v, &c.shelves);
        }
        let fields = [form::text("set").label("Variant set")];
        form::draw(
            ui,
            ui.scope_id().with("metadata"),
            &fields,
            v.as_object_mut().unwrap(),
        );
    }
    ui.horizontal_wrapped(|ui| match k {
        Kind::Object => {
            ui.menu_button("New primitive", |ui| {
                for ty in TYPES {
                    if ui.button(ty).clicked() {
                        let mut piece = blank("pieces", &schema["properties"]["pieces"]["items"], 0);
                        piece["type"] = json!(ty);
                        if let Some(pieces) = v["pieces"].as_array_mut()
                            && pieces.len() < 32
                        {
                            pieces.push(piece);
                        }
                        ui.close();
                    }
                }
            });
            if v.get("light").is_none() && ui.button("Add light").clicked() {
                v["light"] = blank("light", &schema["properties"]["light"], 0);
            }
        }
        Kind::Structure => {
            for (key, title) in [
                ("floors", "New story"),
                ("connections", "New stairs"),
                ("roofs", "New roof"),
            ] {
                // Stairs go between two stories.
                let ready = key != "connections" || v["floors"].as_array().is_some_and(|f| f.len() > 1);
                if ui.add_enabled(ready, egui::Button::new(title)).clicked() {
                    let part = new_part(v, key);
                    if v.get(key).is_none() {
                        v[key] = json!([]);
                    }
                    if let Some(parts) = v[key].as_array_mut() {
                        parts.push(part);
                    }
                }
            }
        }
        Kind::Template => {
            for (key, title, list) in [
                ("objects", "Furnish", &c.objects),
                ("structures", "Place plan", &c.lists.structures),
            ] {
                ui.menu_button(title, |ui| {
                    if list.is_empty() {
                        ui.label("No definitions available.");
                    }
                    egui::ScrollArea::vertical().max_height(260.).show(ui, |ui| {
                        for n in list {
                            if ui.button(&n.name).on_hover_text(&n.id).clicked() {
                                let mut part = blank(key, &schema["properties"][key]["items"], 0);
                                part[if key == "objects" { "type" } else { "structure" }] = json!(n.id);
                                if v.get(key).is_none() {
                                    v[key] = json!([]);
                                }
                                if let Some(a) = v[key].as_array_mut() {
                                    a.push(part);
                                }
                                ui.close();
                            }
                        }
                    });
                });
            }
        }
        _ => {}
    });
    let floors = v["floors"].as_array().map_or(0, Vec::len);
    let tree = Tree {
        choices: c,
        kind: k,
        used: if k == Kind::Object {
            palette_used(v)
        } else {
            BTreeSet::new()
        },
        held: if k == Kind::Object {
            let wears = wanderdelve_edit::images::worn(v);
            let worn = c.lists.pictures.iter().filter(|p| wears.contains(&p.id));
            palette_held(worn.flat_map(|p| p.image.rows.iter().map(String::as_str)))
        } else {
            0
        },
        moved: Cell::new(None),
        parts: if k == Kind::Structure {
            PARTS
                .into_iter()
                .filter(|key| *key != "connections" || floors > 1)
                .map(|key| (key, new_part(v, key)))
                .collect()
        } else {
            BTreeMap::new()
        },
    };
    tree.properties(ui, v, schema, true);
    if let Some(moved) = tree.moved.get() {
        renumber_palette(v, |n| moved.to(n));
    }
}

/// The parts of a plan that start from the floors it has.
const PARTS: [&str; 3] = ["floors", "connections", "roofs"];

/// What happened to an entry of a list.
#[derive(Clone, Copy)]
enum Moved {
    Up(usize),
    Down(usize),
    Copied(usize),
    Removed(usize),
}

impl Moved {
    /// Where the entry at `n` is now.
    fn to(self, n: usize) -> usize {
        match self {
            Moved::Up(i) if n == i => n - 1,
            Moved::Up(i) if n + 1 == i => n + 1,
            Moved::Down(i) if n == i => n + 1,
            Moved::Down(i) if n == i + 1 => n - 1,
            Moved::Copied(i) if n > i => n + 1,
            Moved::Removed(i) if n > i => n - 1,
            _ => n,
        }
    }

    fn make(self, a: &mut Vec<Value>) {
        match self {
            Moved::Up(n) => a.swap(n, n - 1),
            Moved::Down(n) => a.swap(n, n + 1),
            Moved::Copied(n) => a.insert(n + 1, a[n].clone()),
            Moved::Removed(n) => {
                a.remove(n);
            }
        }
    }
}

fn new_part(plan: &Value, key: &str) -> Value {
    let floors = plan["floors"].as_array().map_or(&[][..], Vec::as_slice);
    let mut part = blank(key, &STRUCTURE["properties"][key]["items"], floors.len());
    let y = |f: &Value| f["y"].as_f64().unwrap_or(0.);
    let mut sorted: Vec<_> = floors.iter().collect();
    sorted.sort_by(|a, b| y(a).total_cmp(&y(b)));
    if let Some(last) = sorted.pop() {
        let top = y(last) + last["height"].as_f64().unwrap_or(12.);
        match key {
            "connections" => {
                if let Some(lower) = sorted.pop() {
                    part["lower"] = lower["id"].clone();
                    part["upper"] = last["id"].clone();
                }
            }
            "floors" | "roofs" => {
                part["y"] = form::number_value(top);
                if key == "floors" {
                    let unique = (floors.len() + 1..)
                        .map(|n| format!("floor{n}"))
                        .find(|id| !floors.iter().any(|f| word(f, "id") == id))
                        .unwrap();
                    part["id"] = json!(unique);
                    if let Some(areas) = last.get("areas") {
                        part["areas"] = areas.clone();
                    }
                } else if last["areas"][0].is_array() {
                    part["outline"] = last["areas"][0].clone();
                }
            }
            _ => {}
        }
    }
    part
}

/// Fields the builder works out, never set by an author.
const MADE: [&str; 2] = ["shared", "doors"];

/// A field's key as words: walkThrough is "Walk through".
fn spaced(key: &str) -> String {
    let mut out = String::new();
    for c in key.chars() {
        if c.is_uppercase() {
            out.push(' ');
        }
        out.extend(c.to_lowercase());
    }
    form::capital(&out)
}

/// A check for a field that's `only` one thing or left out. One that's only false is checked till
/// it's set, as what it says holds unless told otherwise.
fn fixed(ui: &mut egui::Ui, v: &mut Value, key: &str, only: &Value, hint: &str) {
    let (label, set_when) = match only {
        Value::Bool(b) => (spaced(key), *b),
        only => (form::capital(only.as_str().unwrap_or(key)), true),
    };
    let mut on = v.get(key).is_some_and(|x| x == only) == set_when;
    let r = ui.checkbox(&mut on, label);
    let r = if hint.is_empty() { r } else { r.on_hover_text(hint) };
    if r.changed()
        && let Some(o) = v.as_object_mut()
    {
        if on == set_when {
            o.insert(key.into(), only.clone());
        } else {
            o.remove(key);
        }
    }
}

struct Tree<'a> {
    choices: &'a Choices,
    kind: Kind,
    /// The palette colours an object's pieces use, which can't be taken away.
    used: BTreeSet<usize>,
    /// How many places at the palette's start have to keep their colours, for the images worn.
    held: usize,
    /// What the palette's list did this frame, for the pieces to follow.
    moved: Cell<Option<Moved>>,
    /// The plan's parts as a new one starts, by list. One that can't be added yet isn't here.
    parts: BTreeMap<&'static str, Value>,
}
impl Tree<'_> {
    fn properties(&self, ui: &mut egui::Ui, v: &mut Value, s: &Value, root: bool) {
        let Some(fields) = s["properties"].as_object() else {
            return;
        };
        let mut available = vec![];
        for (key, field) in fields {
            let k = key.as_str();
            if root
                && matches!(
                    k,
                    "id" | "name" | "tags" | "notes" | "version" | "revision" | "revisionOf"
                )
            {
                continue;
            }
            if root
                && matches!(self.kind, Kind::Object | Kind::Template)
                && (k == "variantSet" || k == "collection" && self.kind == Kind::Object)
            {
                continue;
            }
            if MADE.contains(&k) {
                continue;
            }
            if let Some(only) = field.get("const") {
                let needed = s["required"].as_array().is_some_and(|a| a.iter().any(|x| x == k));
                if !needed {
                    fixed(ui, v, k, only, word(field, "description"));
                }
                continue;
            }
            if v.get(k).is_none() {
                if can_fill(k, field) && !(root && k == "connections" && !self.parts.contains_key(k)) {
                    available.push(k);
                }
                continue;
            }
            let required = s["required"].as_array().is_some_and(|a| a.iter().any(|x| x == k));
            ui.push_id(k, |ui| {
                let mut remove = false;
                ui.horizontal_wrapped(|ui| {
                    let label = ui.strong(form::capital(k));
                    if let Some(h) = field["description"].as_str() {
                        label.on_hover_text(h);
                    }
                    if !required && ui.small_button(format!("Clear {}", form::capital(k))).clicked() {
                        remove = true;
                    }
                });
                if remove {
                    v.as_object_mut().unwrap().remove(k);
                } else if k == "turn" && is_slab(fields) {
                    slab_turn(ui, &mut v[k]);
                } else {
                    self.value(ui, k, &mut v[k], field);
                }
            });
        }
        if !available.is_empty() {
            ui.menu_button("Add field", |ui| {
                egui::ScrollArea::vertical().max_height(320.).show(ui, |ui| {
                    for k in available {
                        if ui
                            .button(form::capital(k))
                            .on_hover_text(word(&fields[k], "description"))
                            .clicked()
                        {
                            v[k] = blank(k, &fields[k], 0);
                            ui.close();
                        }
                    }
                });
            });
        }
    }

    fn value(&self, ui: &mut egui::Ui, key: &str, v: &mut Value, raw: &Value) {
        let s = resolve(raw, v);
        let label = form::capital(key);
        if let Some(a) = v.as_array_mut() {
            let min = s["minItems"].as_u64().unwrap_or(0) as usize;
            let max = s["maxItems"].as_u64().map_or(usize::MAX, |n| n as usize);
            let tuple =
                (min == max && max <= 5 || s["prefixItems"].is_array()) && a.iter().all(Value::is_number);
            if tuple {
                ui.horizontal_wrapped(|ui| {
                    for (i, x) in a.iter_mut().enumerate() {
                        let axis = match (key, i, max) {
                            ("turn", 0, _) => "Yaw",
                            ("turn", 1, _) => "Pitch",
                            ("turn", 2, _) => "Roll",
                            ("size", 0, 2) => "Min",
                            ("size", 1, 2) => "Max",
                            (_, 0, _) => "X",
                            (_, 1, 2) => "Z",
                            (_, 1, _) if s["prefixItems"].is_array() => "Z",
                            (_, 1, _) => "Y",
                            (_, 2, _) if s["prefixItems"].is_array() => "Arc",
                            _ => "Z",
                        };
                        scalar(ui, axis, x, s["prefixItems"][i]["type"] == "integer");
                    }
                    if a.len() < max && ui.small_button("Add arc").clicked() {
                        a.push(json!(0));
                    }
                    if a.len() > min && ui.small_button("Straight").clicked() {
                        a.pop();
                    }
                });
                return;
            }
            let len = a.len();
            let mut action = None;
            egui::CollapsingHeader::new(format!("{label} ({len})"))
                .id_salt("entries")
                .default_open(len < 4)
                .show(ui, |ui| {
                    for (n, item) in a.iter_mut().enumerate() {
                        ui.push_id(n, |ui| {
                            let title = ["name", "type", "kind", "id", "structure"]
                                .into_iter()
                                .map(|k| word(item, k))
                                .find(|s| !s.is_empty())
                                .unwrap_or(key);
                            let header = format!("{}  {}", n + 1, title);
                            // What's at each of these places has to stay there.
                            let held = if key == "palette" { self.held } else { 0 };
                            let small = |words: &'static str, stays: bool| {
                                let why = "an image it wears is painted in this colour or one after it";
                                move |ui: &mut egui::Ui| {
                                    ui.add_enabled(!stays, egui::Button::new(words).small())
                                        .on_disabled_hover_text(why)
                                        .clicked()
                                }
                            };
                            egui::CollapsingHeader::new(header)
                                .id_salt("entry")
                                .default_open(len == 1)
                                .show(ui, |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        if n > 0 && small("Up", n <= held)(ui) {
                                            action = Some(Moved::Up(n));
                                        }
                                        if n + 1 < len && small("Down", n < held)(ui) {
                                            action = Some(Moved::Down(n));
                                        }
                                        if len < max && small("Copy", n + 1 < held)(ui) {
                                            action = Some(Moved::Copied(n));
                                        }
                                        if len > min && n < held {
                                            small("Remove entry", true)(ui);
                                        } else if len > min {
                                            let used = key == "palette" && self.used.contains(&n);
                                            let gone = ui
                                                .add_enabled(!used, egui::Button::new("Remove entry").small())
                                                .on_disabled_hover_text("a piece uses this colour");
                                            if gone.clicked() {
                                                action = Some(Moved::Removed(n));
                                            }
                                        }
                                    });
                                    self.value(ui, key, item, &s["items"]);
                                });
                        });
                    }
                    let ready = key != "connections" || self.parts.contains_key(key);
                    if len < max && ready && ui.button(format!("Add {}", singular(key))).clicked() {
                        let mut x = match self.parts.get(key) {
                            Some(part) => part.clone(),
                            None => blank(key, &s["items"], len),
                        };
                        if key == "objects"
                            && let Some(first) = self.choices.objects.first()
                        {
                            x["type"] = json!(first.id);
                        }
                        if key == "structures"
                            && let Some(first) = self.choices.structures.first()
                        {
                            x["structure"] = json!(first.id);
                        }
                        a.push(x);
                    }
                });
            if let Some(moved) = action {
                moved.make(a);
                if key == "palette" {
                    self.moved.set(Some(moved));
                }
            }
        } else if v.is_object() {
            if s["properties"].is_object() {
                ui.indent("parts", |ui| self.properties(ui, v, s, false));
            } else {
                let keys: Vec<_> = v.as_object().unwrap().keys().cloned().collect();
                for k in keys {
                    ui.push_id(&k, |ui| {
                        self.value(ui, &k, &mut v[&k], &s["additionalProperties"])
                    });
                }
            }
        } else if let Value::Bool(b) = v {
            ui.checkbox(b, &label);
        } else if v.is_number() {
            scalar(ui, &label, v, s["type"] == "integer");
        } else if v.is_string() {
            let list = match key {
                "type" if self.kind != Kind::Object => &self.choices.objects[..],
                "structure" => &self.choices.structures,
                "collection" => &self.choices.collections,
                _ => &[],
            };
            let mut options: Vec<_> = s["enum"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            if key == "type"
                && self.kind == Kind::Object
                && s["description"].as_str().is_some_and(|d| d.contains("primitive"))
            {
                options = TYPES.to_vec();
            }
            if key == "kind" && matches!(v.as_str(), Some("stairs" | "ramp" | "drop" | "passage")) {
                options = vec!["stairs", "ramp", "drop", "passage"];
            }
            let mut text = v.as_str().unwrap().to_owned();
            if !list.is_empty() || !options.is_empty() {
                let selected = list
                    .iter()
                    .find(|n| n.id == text)
                    .map_or(text.as_str(), |n| &n.name);
                egui::ComboBox::from_label(&label)
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        for n in list {
                            ui.selectable_value(&mut text, n.id.clone(), format!("{} ({})", n.name, n.id));
                        }
                        for name in options {
                            ui.selectable_value(&mut text, name.into(), name);
                        }
                    });
            } else if key == "color" {
                let mut rgb = crate::look::color_of(&text);
                let l = ui.label("Swatch");
                if ui.color_edit_button_srgba(&mut rgb).labelled_by(l.id).changed() {
                    text = crate::look::hex_of(rgb);
                }
            }
            let l = ui.label(format!("{label} value"));
            ui.text_edit_singleline(&mut text).labelled_by(l.id);
            *v = json!(text);
        }
    }
}
fn singular(k: &str) -> &str {
    match k {
        "palette" => "swatch",
        "also" => "light point",
        "areas" | "holes" => "outline",
        "outline" => "corner",
        "stairs" => "flight",
        _ => k.strip_suffix('s').unwrap_or(k),
    }
}
/// Whether `fields` are a slab's.
fn is_slab(fields: &serde_json::Map<String, Value>) -> bool {
    ["outline", "thickness", "surface"]
        .iter()
        .all(|k| fields.contains_key(*k))
}

/// A slab's turn: its yaw shown clockwise from above, as delvedit and the editor count it, and kept
/// the other way round; its pitch and roll as they are.
fn slab_turn(ui: &mut egui::Ui, turn: &mut Value) {
    let Some(a) = turn.as_array_mut() else { return };
    ui.horizontal_wrapped(|ui| {
        for (i, x) in a.iter_mut().enumerate() {
            match i {
                0 => {
                    let turned = |n: f64| if n == 0. { 0. } else { -n };
                    let mut shown = turned(x.as_f64().unwrap_or_default());
                    let l = ui.label("Yaw");
                    let drag = egui::DragValue::new(&mut shown).speed(0.1);
                    if ui.add(drag).labelled_by(l.id).changed() {
                        *x = form::number_value(turned(shown));
                    }
                }
                1 => scalar(ui, "Pitch", x, false),
                _ => scalar(ui, "Roll", x, false),
            }
        }
    });
}

fn scalar(ui: &mut egui::Ui, label: &str, x: &mut Value, integer: bool) {
    let mut n = x.as_f64().unwrap_or_default();
    let l = ui.label(label);
    if ui
        .add(egui::DragValue::new(&mut n).speed(if integer { 1. } else { 0.1 }))
        .labelled_by(l.id)
        .changed()
    {
        *x = form::number_value(if integer { n.round() } else { n });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wanderdelve_edit::catalog_structures::{read_plan, starter_plan};
    #[test]
    fn build_a_story_stairs_and_a_roof_on_the_starter_plan() {
        let mut v = starter_plan();
        for key in ["floors", "connections", "roofs"] {
            let part = new_part(&v, key);
            v[key].as_array_mut().unwrap().push(part);
        }
        let plan = read_plan(v.as_object().unwrap()).unwrap();
        assert_eq!(plan.floors[1].y, 12.);
        assert_eq!(plan.connections[0].upper, plan.floors[1].id);
        assert_eq!(v["roofs"][0]["y"], 24);
    }

    fn starter(dir: &std::path::Path, k: Kind) -> (Catalog, String, Value) {
        use wanderdelve_source::{Manifest, Package};
        Package::new(Manifest::new("workshop", "Workshop"))
            .write(dir)
            .unwrap();
        let mut c = Catalog::open(dir).unwrap();
        let mut fields = form::Obj::new();
        if k == Kind::Template {
            fields.insert("slabs".into(), json!([starter_slab()]));
            fields.insert("structures".into(), json!([]));
        }
        let r = c.add_definition(k, "First", &fields).unwrap();
        let id = r["id"].as_str().unwrap().to_string();
        c.end_step();
        let v = Value::Object(c.definition(k, &id).unwrap());
        (c, id, v)
    }

    /// Every place in `v` the form offers a field or an entry, with `v` as it's after adding it.
    fn offers(v: &Value, s: &Value, at: &str, root: &Value, out: &mut Vec<(String, Value)>) {
        let s = resolve(s, v);
        if let Some(a) = v.as_array() {
            for (n, x) in a.iter().enumerate() {
                offers(x, &s["items"], &format!("{at}/{n}"), root, out);
            }
            let key = at.rsplit('/').next().unwrap();
            let most = s["maxItems"].as_u64().unwrap_or(u64::MAX) as usize;
            // Objects start as one the package has, and a plan's parts from its floors.
            if a.len() < most
                && !a.iter().all(Value::is_number)
                && !["objects", "tags"].contains(&key)
                && !PARTS.contains(&key)
            {
                let mut next = root.clone();
                let list = next.pointer_mut(at).unwrap().as_array_mut().unwrap();
                list.push(blank(key, &s["items"], list.len()));
                out.push((format!("{at}/+"), next));
            }
        }
        for (k, field) in s["properties"].as_object().into_iter().flatten() {
            if MADE.contains(&k.as_str()) || ["revision", "revisionOf"].contains(&k.as_str()) {
                continue;
            }
            let to = format!("{at}/{k}");
            if let Some(held) = v.get(k) {
                offers(held, field, &to, root, out);
            } else if field.get("const").is_none() && can_fill(k, field) && v.is_object() {
                let mut next = root.clone();
                next.pointer_mut(at).unwrap()[k] = blank(k, field, 0);
                out.push((to.clone(), next.clone()));
                // And an entry more in a list just added.
                let added = next.pointer(&to).unwrap().clone();
                if added.is_array() {
                    offers(&added, field, &to, &next, out);
                }
            }
        }
    }

    #[test]
    fn what_the_form_adds_applies_as_it_is() {
        for (k, schema) in [(Kind::Object, &*OBJECT), (Kind::Structure, &*STRUCTURE)] {
            let dir = tempfile::tempdir().unwrap();
            let (mut c, id, v) = starter(dir.path(), k);
            let mut out = vec![];
            offers(&v, schema, "", &v, &mut out);
            let mut wrong = vec![];
            for (at, next) in out {
                let before = v.as_object().unwrap();
                let changes: form::Obj = next
                    .as_object()
                    .unwrap()
                    .iter()
                    .filter(|(k, x)| before.get(*k) != Some(x))
                    .map(|(k, x)| (k.clone(), x.clone()))
                    .collect();
                match c.change_definition(k, &id, &changes) {
                    // A cut needs another piece to cut.
                    Err(_) if at == "/pieces/0/cut" => {}
                    Err(e) => wrong.push(format!("{at}: {e}")),
                    Ok(now) => {
                        c.end_step();
                        if now != *before {
                            c.undo();
                        }
                    }
                }
            }
            assert!(wrong.is_empty(), "{wrong:#?}");
        }
    }

    #[test]
    fn pieces_keep_their_colours_as_the_palette_moves() {
        let object = || {
            json!({"pieces": [{"color": 0}, {"color": 2, "ramp": 1, "over": {"color": 3}}],
                   "palette": ["a", "b", "c", "d", "e"]})
        };
        let colours = |v: &Value| {
            let p = &v["pieces"];
            [
                &p[0]["color"],
                &p[1]["color"],
                &p[1]["ramp"],
                &p[1]["over"]["color"],
            ]
            .map(|n| v["palette"][n.as_u64().unwrap() as usize].clone())
        };
        assert_eq!(palette_used(&object()), BTreeSet::from([0, 1, 2, 3]));
        for moved in [Moved::Up(2), Moved::Down(0), Moved::Copied(1), Moved::Removed(4)] {
            let mut v = object();
            moved.make(v["palette"].as_array_mut().unwrap());
            renumber_palette(&mut v, |n| moved.to(n));
            assert_eq!(colours(&v), colours(&object()));
        }
    }

    #[test]
    fn colours_a_worn_image_is_painted_in_keep_their_places() {
        use egui_kittest::{
            Harness,
            kittest::{NodeT, Queryable},
        };
        let dir = tempfile::tempdir().unwrap();
        let (mut c, _, mut v) = starter(dir.path(), Kind::Object);
        let image = json!({"id": "sign0001", "rows": vec!["b4".repeat(32); 32]});
        c.add_definition(Kind::Image, "Sign", image.as_object().unwrap())
            .unwrap();
        v["palette"] = json!([{"color": "#111111"}, {"color": "#222222"}, {"color": "#333333"}]);
        let mut buttons = |v: &Value| {
            let choices = Choices::read(&mut c, Kind::Object).unwrap();
            let mut h = Harness::builder()
                .with_size(egui::vec2(700., 4800.))
                .build_ui_state(
                    |ui, v: &mut Value| {
                        crate::theme::install(ui.ctx());
                        draw(ui, v, Kind::Object, &choices);
                    },
                    v.clone(),
                );
            for n in 1..=3 {
                h.get_by_label(&format!("{n}  palette")).click();
                h.run();
            }
            let on = |label| {
                let all = h.query_all_by_label(label);
                all.filter(|b| !b.accesskit_node().is_disabled()).count()
            };
            ["Up", "Down", "Remove entry"].map(on)
        };
        assert_eq!(
            buttons(&v),
            [2, 2, 3],
            "only what a piece uses stays, and the piece can go"
        );
        v["pieces"][0]["tile"] = json!({"image": "sign0001", "every": 1, "jitter": 0});
        assert_eq!(buttons(&v), [0, 0, 2], "only the last, or the piece");
    }

    #[test]
    fn settings_that_are_on_or_off_show_as_checks() {
        use egui_kittest::{Harness, kittest::Queryable};
        let dir = tempfile::tempdir().unwrap();
        let (mut c, _, v) = starter(dir.path(), Kind::Object);
        let choices = Choices::read(&mut c, Kind::Object).unwrap();
        let mut h = Harness::builder()
            .with_size(egui::vec2(700., 2400.))
            .build_ui_state(
                |ui, v: &mut Value| {
                    crate::theme::install(ui.ctx());
                    draw(ui, v, Kind::Object, &choices);
                },
                v,
            );
        for (label, key, set) in [
            ("Walk through", "walkThrough", true),
            ("Blocks sight", "blocksSight", false),
        ] {
            h.get_by_label(label).click();
            h.run();
            assert_eq!(h.state()[key], set, "{label}");
            h.get_by_label(label).click();
            h.run();
            assert!(h.state().get(key).is_none(), "{label}");
        }
    }

    #[test]
    fn a_slabs_yaw_shows_clockwise_and_keeps_the_other_way() {
        use egui_kittest::{
            Harness,
            kittest::{NodeT, Queryable},
        };
        let dir = tempfile::tempdir().unwrap();
        let (mut c, _, mut v) = starter(dir.path(), Kind::Template);
        v["slabs"] = json!([{"at": [0, 1, 0], "turn": [-30, 5, 0],
            "outline": [[-4, -4], [4, -4], [4, 4], [-4, 4]], "thickness": 1, "surface": "stone"}]);
        let choices = Choices::read(&mut c, Kind::Template).unwrap();
        let mut h = Harness::builder()
            .with_size(egui::vec2(700., 2400.))
            .build_ui_state(
                |ui, v: &mut Value| {
                    crate::theme::install(ui.ctx());
                    draw(ui, v, Kind::Template, &choices);
                },
                v,
            );
        h.run();
        let shown = |h: &Harness<Value>, label| h.get_by_label(label).accesskit_node().numeric_value();
        assert_eq!(shown(&h, "Yaw"), Some(30.0), "as slab near prints it");
        assert_eq!(shown(&h, "Pitch"), Some(5.0));
        let yaw = h.get_by_label("Yaw");
        yaw.focus();
        yaw.type_text("45");
        h.run();
        h.key_press(egui::Key::Enter);
        h.run();
        assert_eq!(h.state()["slabs"][0]["turn"], json!([-45, 5, 0]));
    }
}

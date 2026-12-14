//! Geometry forms follow the package schemas. Retain fields the author hasn't touched,
//! including baked data and settings on individual pieces.
use super::{Catalog, Kind, Named, Value, json, word};
use crate::form::{self, Opts};
use std::sync::LazyLock;
use wanderdelve_render::objects::primitives::TYPES;

pub(super) struct Choices {
    pub units: Value,
    pub bases: Vec<Named>,
    objects: Vec<Named>,
    structures: Vec<Named>,
    collections: Vec<Named>,
}
impl Choices {
    pub fn read(c: &mut Catalog, k: Kind) -> Result<Self, String> {
        let unit = matches!(k, Kind::Creature | Kind::Npc);
        let mut objects = vec![];
        if matches!(k, Kind::Structure | Kind::Template) {
            objects = c.definitions(Kind::Object)?;
            if let Some(set) = c.set() {
                for m in set.members() {
                    if m.slug() == c.slug() {
                        continue;
                    }
                    if let Ok(list) = wanderdelve_source::assets::list(&m.folder, "objects") {
                        for a in list {
                            objects.push(Named {
                                id: format!("{}:{}", m.slug(), a.id),
                                name: a
                                    .meta
                                    .get("name")
                                    .and_then(Value::as_str)
                                    .unwrap_or(&a.id)
                                    .to_owned(),
                            });
                        }
                    }
                }
            }
        }
        Ok(Self {
            units: if unit { c.unit_choices() } else { Value::Null },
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
        })
    }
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
    json!({"at":[0,0,0],"turn":[0,0,0],"outline":[[-4,-4],[4,-4],[4,4],[-4,4]],"thickness":1,"surface":"stone"})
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
            json!({"outline":[[-10,-20],[10,-20],[10,0],[-10,0]],"y":12,"style":"gable","pitch":0.5})
        }
        ("slabs", "object") => starter_slab(),
        ("objects", "object") => json!({"type":"","at":[0,0],"scale":1}),
        ("structures", "object") => json!({"structure":"","at":[0,0,0],"turn":0}),
        ("outline" | "areas" | "holes", "array")
            if s["items"]["type"] != "number" && (s["items"].is_object()) =>
        {
            json!([[-4, -4], [4, -4], [4, 4], [-4, 4]])
        }
        ("size", "array") => json!([1, 1]),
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
            Value::Array((0..count).map(|_| json!(0)).collect())
        }
        (_, "boolean") => json!(true),
        (_, "integer" | "number") => s.get("minimum").cloned().unwrap_or(json!(1)),
        _ => json!(""),
    }
}

pub(super) fn draw(ui: &mut egui::Ui, v: &mut Value, k: Kind, c: &Choices) {
    let fields = [form::text("name"), form::words("tags"), form::area("notes")];
    form::draw(
        ui,
        ui.scope_id().with("identity"),
        &fields,
        v.as_object_mut().unwrap(),
    );
    if k == Kind::StructureCollection {
        return;
    }
    let schema = match k {
        Kind::Object => &*OBJECT,
        Kind::Template => &*TEMPLATE,
        _ => &*STRUCTURE,
    };
    if matches!(k, Kind::Template | Kind::Object) {
        let mut fields = vec![form::text("set").label("Variant set")];
        if k == Kind::Object {
            fields.push(form::text("collection"));
        }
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
                if ui.button(title).clicked() {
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
                ("structures", "Place plan", &c.structures),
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
    let tree = Tree { choices: c, kind: k };
    tree.properties(ui, v, schema, true);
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

struct Tree<'a> {
    choices: &'a Choices,
    kind: Kind,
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
            if field.get("const").is_some() {
                continue;
            }
            if v.get(k).is_none() {
                available.push(k);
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
                            egui::CollapsingHeader::new(header)
                                .id_salt("entry")
                                .default_open(len == 1)
                                .show(ui, |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        if n > 0 && ui.small_button("Up").clicked() {
                                            action = Some((n, "up"));
                                        }
                                        if n + 1 < len && ui.small_button("Down").clicked() {
                                            action = Some((n, "down"));
                                        }
                                        if len < max && ui.small_button("Copy").clicked() {
                                            action = Some((n, "copy"));
                                        }
                                        if len > min && ui.small_button("Remove entry").clicked() {
                                            action = Some((n, "remove"));
                                        }
                                    });
                                    self.value(ui, key, item, &s["items"]);
                                });
                        });
                    }
                    if len < max && ui.button(format!("Add {}", singular(key))).clicked() {
                        let mut x = blank(key, &s["items"], len);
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
            if let Some((n, act)) = action {
                match act {
                    "up" => a.swap(n, n - 1),
                    "down" => a.swap(n, n + 1),
                    "copy" => a.insert(n + 1, a[n].clone()),
                    _ => {
                        a.remove(n);
                    }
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
                    text = format!("#{:02x}{:02x}{:02x}", rgb.r(), rgb.g(), rgb.b());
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
}

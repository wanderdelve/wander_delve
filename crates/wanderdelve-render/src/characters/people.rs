//! People as model source files, in the creatures' format (see `source`), as modular pieces:
//!
//! - A body for each body type, `bodies/<body>.glb`: broad, even and curved. Its parts are the
//!   regions of the body in plain clothes (body, chest, hands, legs, feet), each region's corners
//!   skinned to the one skeleton every body and piece shares. Hair, beards, ears, noses and the
//!   rest are options, each a part of its own, so any mix of them goes on together.
//! - A piece for each armor slot and type on each body, `pieces/<body>/<slot>-<type>.glb`, worn in
//!   place of the regions its `.json` says it `replaces`, taking away the parts it `covers`. It's
//!   fine as it stands; tattered and savage are options, `style=tattered` and `style=savage`.
//! - Every file has the body's sliders as shape keys, `height` among them, so a piece follows the
//!   body it's worn on. A body's `.json` holds the origins as presets: each slider's range for the
//!   origin, and the options its people have.
//! - Clips ride in the bodies only. They're the stock person clips, retargeted.

use std::path::Path;

use anyhow::Context;
use serde_json::{Map, Value, json};

use super::bodies::Bodies;
use super::clips::Baked;
use super::export::{Choice, armor_choices, choices, export_person};
use super::gltf::{Model, Part};
use super::look::{self, Look};
use super::paint::Painter;
use super::source::{Coloration, LICENSE, METERS, gltf};

/// The body types, by the names the files have and the names looks have for them.
pub const BODY_TYPES: [(&str, &str); 3] = [("broad", "male"), ("even", "andro"), ("curved", "female")];

/// The colors a piece of each type is shown in by itself: its main color, then its trim's.
const PIECE_COLORS: [(&str, [&str; 2]); 4] = [
    ("cloth", ["#5a6a7a", "#c0a870"]),
    ("leather", ["#6b4a2e", "#3f2b1a"]),
    ("chain", ["#8a8e94", "#4a3a2a"]),
    ("plate", ["#c0c6cc", "#2a3a5a"]),
];

/// A file's `.glb` and the `.json` beside it, by the path they go at without the extension.
pub struct Written {
    pub path: String,
    pub glb: Vec<u8>,
    pub meta: Value,
}

/// An origin: its id, its name, and the look its people are built in, as its record has it.
pub struct Origin {
    pub id: String,
    pub name: String,
    pub look: Value,
}

/// The origins in records `records`, each an origin's record.
pub fn origins_of(records: &[Value]) -> Vec<Origin> {
    records
        .iter()
        .filter_map(|r| {
            Some(Origin {
                id: r["id"].as_str()?.to_string(),
                name: r["name"].as_str().unwrap_or("").to_string(),
                look: r.get("look").cloned().unwrap_or(json!({})),
            })
        })
        .collect()
}

/// An origin's look for a body's `.json`: its height in meters, the rest as it is.
fn preset(o: &Origin) -> Value {
    let mut look = o.look.clone();
    if let Some(h) = look.get_mut("height") {
        let meters = |v: &Value| v.as_f64().map(|f| f * f64::from(METERS));
        let inmeters = match &*h {
            Value::Array(range) => json!(range.iter().map(meters).collect::<Vec<_>>()),
            one => json!(meters(one)),
        };
        *h = inmeters;
    }
    json!({"name": o.name, "look": look})
}

/// The one plain coloration of raw look `raw`.
fn plain(raw: Value, bodies: &Bodies) -> Vec<Coloration> {
    vec![Coloration {
        name: "plain".into(),
        record: json!({"name": "plain"}),
        painter: Painter::for_look(&Look::from_value(&raw), bodies),
    }]
}

/// The `.json` beside a person's file: what it is, the licence and credits, and what our models
/// need besides.
fn meta(name: &str, file: &str, model: &Model, what: Value) -> Value {
    let e = &model.extras;
    let joints: Map<String, Value> = e["joints"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, list)| {
            let list: Vec<[f64; 3]> = serde_json::from_value(list.clone()).unwrap_or_default();
            let list: Vec<[f64; 3]> = list.iter().map(|m| m.map(|v| v * f64::from(METERS))).collect();
            (k.clone(), json!(list))
        })
        .collect();
    let mut credits = vec![json!({"what": "shape and paint", "by": "WanderDelve's character builder"})];
    if !model.clips.is_empty() {
        credits.push(
            json!({"what": "clips", "by": "Universal Animation Library by Quaternius (CC0), retargeted"}),
        );
    }
    let mut out = json!({
        "name": name,
        "family": "person",
        "file": file,
        "license": LICENSE,
        "credits": credits,
        "height": e["height"].as_f64().map(|h| h * f64::from(METERS)),
        "colorations": ["plain"],
        "game": {
            "sliders": e["sliders"],
            "paints": e["paints"],
            "wears": e["wears"],
            "options": e["options"],
            "joints": joints,
            "clips": e["clips"],
        },
    });
    if let (Some(o), Some(w)) = (out.as_object_mut(), what.as_object()) {
        o.extend(w.clone());
    }
    out
}

/// A person model's body: its parts and options but its armor's, and its clips.
fn body_of(model: &Model) -> Model {
    let armor = |name: &str| name.starts_with("armor:");
    let mut body = model.clone();
    body.parts.retain(|p| !armor(&p.name));
    if let Some(options) = body.extras["options"].as_array_mut() {
        options.retain(|o| !armor(o["key"].as_str().unwrap_or("")));
    }
    body.extras.as_object_mut().map(|o| o.remove("person"));
    body
}

/// A person model's piece for `slot` of type `kind`: the parts its styles put on, the fine one
/// shown as `<slot>-<kind>`, the others options of `style`; no clips. Gives back too the regions
/// it replaces and the parts it covers.
fn piece_of(model: &Model, slot: &str, kind: &str) -> Option<(Model, Value, Value)> {
    let key = format!("armor:{slot}");
    let options = model.extras["options"].as_array()?;
    let of = |value: &str| {
        options
            .iter()
            .find(|o| o["key"] == key.as_str() && o["value"] == value)
    };
    let fine = of(kind)?;
    let name = format!("{slot}-{kind}");
    let part_of = |o: &Value| -> Option<Part> {
        let wanted = o["parts"].as_array()?.first()?.as_str()?;
        model.parts.iter().find(|p| p.name == wanted).cloned()
    };
    let mut parts = Vec::new();
    let mut shown = part_of(fine)?;
    shown.name = name.clone();
    shown.shown = true;
    shown.extras = Value::Null;
    parts.push(shown);
    let mut styles = Vec::new();
    for style in ["tattered", "savage"] {
        let Some(mut part) = of(&format!("{kind}-{style}")).and_then(part_of) else {
            continue;
        };
        part.name = format!("{name}|style={style}");
        part.extras = json!({"option": "style", "value": style});
        styles.push(json!({"key": "style", "value": style, "parts": [part.name], "hides": [name]}));
        parts.push(part);
    }
    let mut piece = model.clone();
    piece.parts = parts;
    piece.clips = Vec::new();
    if let Some(o) = piece.extras.as_object_mut() {
        o.remove("person");
        o.insert("options".into(), json!(styles));
        o.insert("clips".into(), json!({}));
    }
    Some((
        piece,
        fine["hides"].clone(),
        fine.get("covers").cloned().unwrap_or(json!([])),
    ))
}

/// Every person's files: each body type's body, and its pieces, with the stock person clips
/// `baked` holds and `origins` as the bodies' presets.
pub fn people(bodies: &Bodies, baked: Option<&Baked>, origins: &[Origin]) -> Vec<Written> {
    let mut all: Vec<Choice> = choices();
    all.extend(armor_choices(&["tattered", "savage"]));
    people_with(bodies, baked, origins, &all)
}

/// Every person's files as `people` writes them, with only options `all`: pieces only for the
/// armor among them.
pub fn people_with(
    bodies: &Bodies,
    baked: Option<&Baked>,
    origins: &[Origin],
    all: &[Choice],
) -> Vec<Written> {
    let presets: Map<String, Value> = origins.iter().map(|o| (o.id.clone(), preset(o))).collect();
    let mut out = Vec::new();
    for (name, body_type) in BODY_TYPES {
        let model = export_person(body_type, all, baked);
        let raw = json!({"body": "humanoid", "bodyType": body_type, "hair": "bald"});
        let body = body_of(&model);
        let file = format!("{name}.glb");
        out.push(Written {
            path: format!("bodies/{name}"),
            glb: gltf(&body, name, &plain(raw.clone(), bodies)),
            meta: meta(name, &file, &body, json!({"kind": "body", "origins": presets})),
        });
        for slot in look::ARMOR_SLOTS {
            for (kind, colors) in PIECE_COLORS {
                let Some((piece, replaces, covers)) = piece_of(&model, slot, kind) else {
                    continue;
                };
                let mut worn = raw.clone();
                worn["armor"] = json!({slot: {"type": kind, "colors": colors}});
                let piece_name = format!("{slot}-{kind}");
                let what = json!({
                    "kind": "piece",
                    "body": name,
                    "slot": slot,
                    "type": kind,
                    "styles": ["fine", "tattered", "savage"],
                    "replaces": replaces,
                    "covers": covers,
                });
                out.push(Written {
                    path: format!("pieces/{name}/{piece_name}"),
                    glb: gltf(&piece, &piece_name, &plain(worn, bodies)),
                    meta: meta(&piece_name, &format!("{piece_name}.glb"), &piece, what),
                });
            }
        }
    }
    out
}

/// Writes every person's files into folder `out`, under `people/`, with `people/manifest.json`
/// listing them, giving back how many there are.
pub fn write(
    bodies: &Bodies,
    baked: Option<&Baked>,
    origins: &[Origin],
    out: &Path,
) -> anyhow::Result<usize> {
    let root = out.join("people");
    let mut listed = Vec::new();
    for w in people(bodies, baked, origins) {
        let at = root.join(&w.path);
        std::fs::create_dir_all(at.parent().expect("a folder"))?;
        let glb = at.with_extension("glb");
        std::fs::write(&glb, &w.glb).with_context(|| format!("writing {}", glb.display()))?;
        std::fs::write(
            at.with_extension("json"),
            serde_json::to_string_pretty(&w.meta)? + "\n",
        )?;
        let mut entry = json!({
            "name": w.meta["name"],
            "kind": w.meta["kind"],
            "model": format!("people/{}.glb", w.path),
            "meta": format!("people/{}.json", w.path),
        });
        for k in ["body", "slot", "type"] {
            if let Some(v) = w.meta.get(k) {
                entry[k] = v.clone();
            }
        }
        listed.push(entry);
    }
    let manifest = json!({"license": LICENSE, "units": "meters", "people": listed});
    std::fs::write(
        root.join("manifest.json"),
        serde_json::to_string_pretty(&manifest)? + "\n",
    )?;
    Ok(listed.len())
}

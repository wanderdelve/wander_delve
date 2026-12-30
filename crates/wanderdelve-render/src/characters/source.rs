//! Creatures as model source files: plain glTF 2.0 any tool reads, from which our package models
//! are made. Each body is a `.glb` and a `.json` beside it.
//!
//! - Units are meters, +y up, the body facing +z, as glTF has them. Each body is at its true
//!   size, as the game stands it before drawing small ones bigger.
//! - Bone `i` is node `i`, resting unturned at its place against its parent's, as in our own
//!   models; parts are meshes skinned to them. Their normals are the game's: smooth where faces
//!   meet gently, hard at sharper edges.
//! - A face's paint is its material: one for each area, and for each mark a body draws of its own
//!   over an area. A material's color is its area's at its brightest tone there, the tone in its
//!   extras; the corners' colors hold each face's tone below that, as linear grey. A face built in
//!   a color of its own has the white material `fixed`, its color in its corners.
//! - The marks the shader draws over a material's faces, such as spots, stripes or seams, are in
//!   its `WDELVE_skin_marks` extension: its color under them, and each mark's style, color, size
//!   in meters, two numbers by style and seed. Its own color has theirs mixed in by how much of
//!   it they cover on average, for viewers that don't draw them.
//! - Each coloration is a material variant (`KHR_materials_variants`), its record and its
//!   pattern's rules in the variant's extras. The first is the materials' own.
//! - Sliders are morph targets, `<slider>_lo` and `<slider>_hi`, named in each mesh's extras
//!   under `targetNames`, as tools read them; one moving few corners is sparse. Options are
//!   meshes named `part|key=value`, left out of the scene.
//! - Mail's corners carry how much its rings show, in `_MAIL`.
//! - A serpent's corners carry where they'd sit were it laid out straight along its spine, for its
//!   marks: across and along in `TEXCOORD_0`, up in `TEXCOORD_1`.
//! - Each body carries its own clips.
//! - The `.json` holds what glTF has no place for: the body's family, height, licence and credits,
//!   the clip it plays for each role, such as `idle`, `walk` or `attack`, its presets (the look its
//!   creatures are picked from, its colorations and patterns, each by the body it's for, heights
//!   in meters and body types by the person bodies' names), and what our models need besides, such as how sliders move its bones.

use std::collections::{BTreeMap, HashMap};

use serde_json::{Map, Value, json};

use super::assemble::marked;
use super::bodies::Bodies;
use super::clips::Baked;
use super::export::export;
use super::figures::smooth_normals;
use super::gltf::{Binary, Model, Part};
use super::look::Look;
use super::paint::{FramePainting, Painter, ShaderMark, style_name};

/// Feet in a meter's terms.
pub const METERS: f32 = 0.3048;

/// The licence every source file is under.
pub const LICENSE: &str = "CC0-1.0";

/// A body's source files: its `.glb` and the `.json` beside it.
pub struct Source {
    pub glb: Vec<u8>,
    pub meta: Value,
}

/// Body `body`'s preset, as a model carries it: the look its creatures are picked from, and its
/// colorations, patterns and groups, as its body file has them. None for a body there isn't.
pub fn preset(body: &str, bodies: &Bodies) -> Option<Value> {
    let b = bodies.get(body)?;
    let mut out = json!({
        "look": b.look,
        "colorations": b.colorations,
        "patterns": b.patterns,
    });
    if !b.groups.is_empty() {
        out["groups"] = json!(b.groups);
    }
    Some(out)
}

/// Presets `presets` as model source files have them: their looks' heights in meters, and their
/// body types by the person bodies' names (broad, even, curved).
pub fn presets_in_files(presets: &Value) -> Value {
    presets_turned(presets, f64::from(METERS), &|t| {
        super::people::BODY_TYPES
            .iter()
            .find(|(_, look)| *look == t)
            .map(|(file, _)| *file)
    })
}

/// Presets `presets` from model source files, as the game has them: heights in feet, and body
/// types by the looks' names.
pub fn presets_from_files(presets: &Value) -> Value {
    presets_turned(presets, 1.0 / f64::from(METERS), &|t| {
        super::people::BODY_TYPES
            .iter()
            .find(|(file, _)| *file == t)
            .map(|(_, look)| *look)
    })
}

/// Presets `presets` with their looks' heights times `by` and body types named by `named`.
fn presets_turned(presets: &Value, by: f64, named: &dyn Fn(&str) -> Option<&'static str>) -> Value {
    let mut out = presets.clone();
    for p in out.as_object_mut().into_iter().flat_map(|o| o.values_mut()) {
        let look = &mut p["look"];
        if let Some(h) = look.get_mut("height") {
            let sized = |v: &Value| v.as_f64().map(|f| ((f * by) * 1e6).round() / 1e6);
            *h = match &*h {
                Value::Array(range) => json!(range.iter().map(sized).collect::<Vec<_>>()),
                one => json!(sized(one)),
            };
        }
        if let Some(t) = look.get_mut("bodyType") {
            let name = |v: &Value| v.as_str().and_then(named).map_or_else(|| v.clone(), |n| json!(n));
            *t = match &*t {
                Value::Array(list) => json!(list.iter().map(name).collect::<Vec<_>>()),
                one => name(one),
            };
        }
    }
    out
}

/// A coloration's name, its record and the painter for it.
pub(super) struct Coloration {
    pub name: String,
    pub record: Value,
    pub painter: Painter,
}

/// The colorations of `body`, each with its painter, or one plain one where it has none.
fn colorations(body: &str, bodies: &Bodies, frame: Option<&FramePainting>) -> Vec<Coloration> {
    let painter = |raw: Value| {
        let look = Look::from_value(&raw);
        match frame {
            Some(f) => Painter::for_frame_painting(&look, bodies, f),
            None => Painter::for_look(&look, bodies),
        }
    };
    let Some(b) = bodies.get(body) else {
        return Vec::new();
    };
    let mut out: Vec<Coloration> = b
        .colorations
        .iter()
        .filter_map(|c| {
            let name = c["name"].as_str()?.to_string();
            let mut record = c.clone();
            if let Some(pattern) = c["pattern"].as_str().and_then(|p| b.patterns.get(p)) {
                record["rules"] = pattern.clone();
            }
            let painter = painter(json!({"body": body, "coloration": name}));
            Some(Coloration {
                name,
                record,
                painter,
            })
        })
        .collect();
    if out.is_empty() {
        out.push(Coloration {
            name: "plain".into(),
            record: json!({"name": "plain"}),
            painter: painter(json!({"body": body})),
        });
    }
    out
}

/// What a material stands for: a paint of the model's, its tone left out, and the wear on it.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    paint: String,
    wear: u16,
}

/// The paint a model's paint list holds at `i`, without its tone, as a key.
fn key_of(paints: &[Value], i: u16, wear: u16) -> Key {
    let mut p = paints.get(i as usize).cloned().unwrap_or(Value::Null);
    let fixed = p.get("rgb").is_some();
    if let Some(o) = p.as_object_mut() {
        o.remove("tone");
    }
    Key {
        paint: if fixed { "fixed".into() } else { p.to_string() },
        wear,
    }
}

/// A material: its name, its color and its extras.
fn material(name: &str, rgb: [f64; 3], extras: Value) -> Value {
    let linear = |v: f64| f64::from(linear(v as f32));
    json!({
        "name": name,
        "pbrMetallicRoughness": {
            "baseColorFactor": [linear(rgb[0]), linear(rgb[1]), linear(rgb[2]), 1.0],
            "metallicFactor": 0.0,
            "roughnessFactor": 0.85,
        },
        "extras": extras,
    })
}

/// An sRGB channel as linear light, as glTF has colors.
fn linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// The name of the glTF extension carrying the marks a material's faces wear.
pub const MARKS: &str = "WDELVE_skin_marks";

/// Material `m` wearing `marks` over its color, `scale` times the marks' own size in meters: its
/// color under them kept in the extension, its own color theirs mixed in by how much of it they
/// cover on average, for viewers that don't draw them.
fn with_marks(mut m: Value, marks: &[ShaderMark], scale: f64) -> Value {
    if marks.is_empty() {
        return m;
    }
    let lin = |c: [f64; 3]| c.map(|v| f64::from(linear(v as f32)));
    let factor = &m["pbrMetallicRoughness"]["baseColorFactor"];
    let base: Vec<f64> = (0..4).map(|k| factor[k].as_f64().unwrap_or(1.0)).collect();
    let mut mixed = [base[0], base[1], base[2]];
    let list: Vec<Value> = marks
        .iter()
        .map(|mark| {
            let color = lin(mark.color);
            let share = mark.average().clamp(0.0, 1.0);
            mixed = [0, 1, 2].map(|k| mixed[k] + (color[k] - mixed[k]) * share);
            json!({
                "style": style_name(mark.style),
                "color": color,
                "scale": mark.scale * scale,
                "a": mark.a,
                "b": mark.b,
                "seed": mark.seed,
            })
        })
        .collect();
    m["pbrMetallicRoughness"]["baseColorFactor"] = json!([mixed[0], mixed[1], mixed[2], base[3]]);
    m["extensions"] = json!({MARKS: {"base": [base[0], base[1], base[2]], "marks": list}});
    m
}

/// The materials of a model and, for each of its keys, which material each coloration shows.
struct Materials {
    list: Vec<Value>,
    by_key: BTreeMap<Key, Vec<usize>>,
    /// Each key's brightest tone, which its material shows.
    tops: BTreeMap<Key, f64>,
}

fn materials(model: &Model, paints: &[Value], wears: &[Value], colorations: &[Coloration]) -> Materials {
    // How big marks are drawn against the model: a frame's own size against the size it stands.
    let mark_scale = model.extras["scale"].as_f64().unwrap_or(1.0) * f64::from(METERS);
    let shaded = model.extras["shaderMarks"].as_bool().unwrap_or(false);
    let mut tops: BTreeMap<Key, f64> = BTreeMap::new();
    let mut first: BTreeMap<Key, Value> = BTreeMap::new();
    for part in &model.parts {
        for c in 0..part.paints.len() {
            let wear = part.wears.get(c).copied().unwrap_or(0);
            let key = key_of(paints, part.paints[c], wear);
            let paint = &paints[part.paints[c] as usize];
            let tone = paint["tone"].as_f64().unwrap_or(1.0);
            let top = tops.entry(key.clone()).or_insert(0.0);
            *top = top.max(tone);
            first.entry(key).or_insert_with(|| paint.clone());
        }
    }
    let mut list: Vec<Value> = Vec::new();
    let mut by_key = BTreeMap::new();
    for (key, paint) in &first {
        let top = tops[key];
        let area = paint["area"].as_str().unwrap_or("fixed");
        let mut extras = paint.clone();
        if let Some(o) = extras.as_object_mut() {
            o.remove("rgb");
            o.insert("tone".into(), json!(top));
            if key.wear > 0 {
                o.insert("wear".into(), wears[key.wear as usize - 1].clone());
            }
        }
        let mut chosen = Vec::new();
        for (v, c) in colorations.iter().enumerate() {
            let rgb = if key.paint == "fixed" {
                [1.0; 3]
            } else {
                // Where the coloration patches the plain area, the faces go plain.
                let plain = paint["plain"]
                    .as_str()
                    .filter(|p| c.painter.shader_marks_of(p).iter().any(|m| m.style >= 5));
                c.painter.base(plain.unwrap_or(area), top)
            };
            let name = match (key.paint == "fixed", v) {
                (true, _) => "fixed".to_string(),
                (false, 0) => area.to_string(),
                (false, _) => format!("{area} ({})", c.name),
            };
            let m = material(
                &name,
                rgb,
                if key.paint == "fixed" {
                    Value::Null
                } else {
                    extras.clone()
                },
            );
            // The marks the shader draws over it, where the model's are the shader's to draw.
            let m = match (key.paint == "fixed", shaded) {
                (false, true) => {
                    let (_, marks, _) = marked(&c.painter, area, top, paint, [0.0; 3]);
                    with_marks(m, &marks, mark_scale)
                }
                _ => m,
            };
            let same = |x: &Value| {
                x["pbrMetallicRoughness"] == m["pbrMetallicRoughness"]
                    && x["extras"] == m["extras"]
                    && x["extensions"] == m["extensions"]
            };
            let at = match list.iter().position(same) {
                Some(at) => at,
                None => {
                    list.push(m);
                    list.len() - 1
                }
            };
            chosen.push(at);
        }
        by_key.insert(key.clone(), chosen);
    }
    Materials { list, by_key, tops }
}

/// The JSON for a mesh of `part`: one primitive per material, each with its corners' normals,
/// tones, bones and moves, in meters.
fn mesh(bin: &mut Binary, model: &Model, part: &Part, paints: &[Value], mats: &Materials) -> Value {
    let corners = part.positions.len() / 3;
    let normals = smooth_normals(&part.positions);
    let moving: Vec<usize> = (0..part.targets.len())
        .filter(|&t| part.targets[t].iter().any(|v| v.abs() > 1e-6))
        .collect();
    // Faces by material, in order.
    let mut faces: BTreeMap<Key, Vec<usize>> = BTreeMap::new();
    for f in 0..corners / 3 {
        let c = f * 3;
        let wear = part.wears.get(c).copied().unwrap_or(0);
        faces
            .entry(key_of(paints, part.paints[c], wear))
            .or_default()
            .push(f);
    }
    let mut primitives = Vec::new();
    for (key, faces) in &faces {
        let every: Vec<usize> = faces.iter().flat_map(|f| [f * 3, f * 3 + 1, f * 3 + 2]).collect();
        // The faces share the corners they have alike in everything, moves and all.
        let (cs, indices) = shared(part, &normals, &every);
        let three = |v: &[f32], scale: f32| -> Vec<f32> {
            cs.iter()
                .flat_map(|&c| [0, 1, 2].map(|k| v[c * 3 + k] * scale))
                .collect()
        };
        let tones: Vec<f32> = cs
            .iter()
            .flat_map(|&c| {
                let paint = &paints[part.paints[c] as usize];
                if key.paint == "fixed" {
                    [0, 1, 2].map(|k| part.colors[c * 3 + k])
                } else if let Some(tint) = paint["tint"].as_array() {
                    [0, 1, 2].map(|k| linear(tint[k].as_f64().unwrap_or(1.0) as f32))
                } else {
                    let tone = paint["tone"].as_f64().unwrap_or(1.0) / mats.tops[key].max(1e-9);
                    [linear(tone as f32); 3]
                }
            })
            .collect();
        let normals: Vec<f32> = cs.iter().flat_map(|&c| normals[c]).collect();
        let (joints, weights) = skins(part, &cs);
        let mut attributes = json!({
            "POSITION": bin.floats(&three(&part.positions, METERS), 3, true),
            "NORMAL": bin.floats(&normals, 3, false),
            "COLOR_0": bin.floats(&tones, 3, false),
            "JOINTS_0": bin.joints(&joints),
            "WEIGHTS_0": bin.floats(&weights, 4, false),
        });
        // Where mail's rings show, by how much, for faces that have any.
        let mail: Vec<f32> = cs
            .iter()
            .map(|&c| part.mail.get(c).copied().unwrap_or(0.0))
            .collect();
        if mail.iter().any(|&m| m != 0.0) {
            attributes["_MAIL"] = json!(bin.floats(&mail, 1, false));
        }
        // Where it shines by itself, and its flames' flow, along and sway in meters.
        if !part.glows.is_empty() {
            let glows: Vec<f32> = cs.iter().map(|&c| part.glows[c]).collect();
            attributes["_GLOW"] = json!(bin.floats(&glows, 1, false));
        }
        if !part.flows.is_empty() {
            let flows: Vec<f32> = cs
                .iter()
                .flat_map(|&c| {
                    let f = &part.flows[c * 6..c * 6 + 6];
                    [f[0], f[1], f[2] * METERS, f[3], f[4] * METERS, f[5]]
                })
                .collect();
            let (flow, tip) = super::gltf::halves(&flows);
            attributes["_FLOW"] = json!(bin.floats(&flow, 3, false));
            attributes["_FLOW_TIP"] = json!(bin.floats(&tip, 3, false));
        }
        if !part.pattern_at.is_empty() {
            let laid = three(&part.pattern_at, METERS);
            let across_along: Vec<f32> = laid.chunks(3).flat_map(|p| [p[0], p[2]]).collect();
            let up: Vec<f32> = laid.chunks(3).flat_map(|p| [p[1], 0.0]).collect();
            attributes["TEXCOORD_0"] = json!(bin.floats(&across_along, 2, false));
            attributes["TEXCOORD_1"] = json!(bin.floats(&up, 2, false));
        }
        let targets: Vec<Value> = moving
            .iter()
            .map(|&t| json!({"POSITION": bin.sparse_floats(&three(&part.targets[t], METERS))}))
            .collect();
        let chosen = &mats.by_key[key];
        let mut by_material: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (v, &m) in chosen.iter().enumerate() {
            by_material.entry(m).or_default().push(v);
        }
        let mappings: Vec<Value> = by_material
            .iter()
            .map(|(m, vs)| json!({"material": m, "variants": vs}))
            .collect();
        for a in attributes.as_object().into_iter().flat_map(|a| a.values()) {
            bin.for_vertices(a);
        }
        for t in &targets {
            bin.for_vertices(&t["POSITION"]);
        }
        let mut primitive =
            json!({"attributes": attributes, "material": chosen[0], "indices": bin.indices(&indices)});
        if !targets.is_empty() {
            primitive["targets"] = json!(targets);
        }
        if !chosen.is_empty() {
            primitive["extensions"] = json!({"KHR_materials_variants": {"mappings": mappings}});
        }
        primitives.push(primitive);
    }
    let mut out = json!({"name": part.name, "primitives": primitives});
    if !moving.is_empty() {
        out["weights"] = json!(vec![0.0; moving.len()]);
        out["extras"] = json!({"targetNames": moving.iter().map(|&t| &model.targets[t]).collect::<Vec<_>>()});
    }
    if let Some(o) = part.extras.as_object() {
        for (k, v) in o {
            out["extras"][k] = v.clone();
        }
    }
    out
}

/// Of corners `every` of `part`, one of each that's alike in everything, moves and all, and which
/// of those each of `every` is.
fn shared(part: &Part, normals: &[[f32; 3]], every: &[usize]) -> (Vec<usize>, Vec<u32>) {
    let corners = part.positions.len() / 3;
    let floats: Vec<(&[f32], usize)> = [
        part.positions.as_slice(),
        &part.colors,
        &part.weights,
        &part.mail,
        &part.pattern_at,
        &part.glows,
        &part.flows,
    ]
    .into_iter()
    .chain(part.targets.iter().map(Vec::as_slice))
    .map(|v| (v, v.len().checked_div(corners).unwrap_or(0)))
    .collect();
    let shorts: Vec<(&[u16], usize)> = [part.joints.as_slice(), &part.paints, &part.wears]
        .into_iter()
        .map(|v| (v, v.len().checked_div(corners).unwrap_or(0)))
        .collect();
    let mut seen: HashMap<Vec<u32>, u32> = HashMap::new();
    let mut kept = Vec::new();
    let indices = every
        .iter()
        .map(|&c| {
            let mut key: Vec<u32> = normals[c].iter().map(|f| f.to_bits()).collect();
            for (v, n) in &floats {
                key.extend(v[c * n..c * n + n].iter().map(|f| f.to_bits()));
            }
            for (v, n) in &shorts {
                key.extend(v[c * n..c * n + n].iter().map(|&x| u32::from(x)));
            }
            *seen.entry(key).or_insert_with(|| {
                kept.push(c);
                (kept.len() - 1) as u32
            })
        })
        .collect();
    (kept, indices)
}

/// The bones and weights of corners `cs` of `part`, as glTF has them: a bone named twice at a
/// corner once, its weights added, and a bone with no weight given as the first.
fn skins(part: &Part, cs: &[usize]) -> (Vec<u16>, Vec<f32>) {
    let (mut joints, mut weights) = (Vec::with_capacity(cs.len() * 4), Vec::with_capacity(cs.len() * 4));
    for &c in cs {
        let mut j = [0u16; 4];
        let mut w = [0.0f32; 4];
        let mut n = 0;
        for k in 0..4 {
            let (bone, weight) = (part.joints[c * 4 + k], part.weights[c * 4 + k]);
            if weight <= 0.0 {
                continue;
            }
            match j[..n].iter().position(|&b| b == bone) {
                Some(at) => w[at] += weight,
                None => {
                    (j[n], w[n]) = (bone, weight);
                    n += 1;
                }
            }
        }
        let total: f32 = w.iter().sum::<f32>().max(1e-9);
        joints.extend(j);
        weights.extend(w.map(|v| v / total));
    }
    (joints, weights)
}

/// `doc` and `bin` as a `.glb` file's bytes.
fn glb(doc: &Value, mut bin: Vec<u8>) -> Vec<u8> {
    let mut text = serde_json::to_vec(doc).expect("JSON writes");
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let mut out = Vec::with_capacity(28 + text.len() + bin.len());
    out.extend(b"glTF");
    out.extend(2u32.to_le_bytes());
    out.extend(((12 + 8 + text.len() + 8 + bin.len()) as u32).to_le_bytes());
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(&text);
    out.extend((bin.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(&bin);
    out
}

/// `model` grown `k` times over: its bones, corners, moves, clips and sizes.
pub(super) fn grow(model: &mut Model, k: f64) {
    let kf = k as f32;
    for b in &mut model.bones {
        b.at = b.at.map(|v| v * k);
    }
    for p in &mut model.parts {
        for v in p
            .positions
            .iter_mut()
            .chain(&mut p.pattern_at)
            .chain(p.targets.iter_mut().flatten())
        {
            *v *= kf;
        }
        // A flame's along and sway grow with it.
        for f in p.flows.chunks_mut(6) {
            f[2] *= kf;
            f[4] *= kf;
        }
    }
    for c in &mut model.clips {
        for at in c.translations.iter_mut().flatten() {
            *at = at.map(|v| v * kf);
        }
    }
    let e = &mut model.extras;
    for key in ["height", "scale"] {
        if let Some(v) = e[key].as_f64() {
            e[key] = json!(v * k);
        }
    }
    for list in e["scaleMoves"].as_array_mut().into_iter().flatten() {
        *list = json!(list.as_f64().unwrap_or(0.0) * k);
    }
    for moves in e["joints"]
        .as_object_mut()
        .into_iter()
        .flat_map(|o| o.values_mut())
    {
        for m in moves.as_array_mut().into_iter().flatten() {
            for v in m.as_array_mut().into_iter().flatten() {
                *v = json!(v.as_f64().unwrap_or(0.0) * k);
            }
        }
    }
}

/// How many times bigger body `body` stands in the game than `model` of it: its own size against
/// the size its frame is drawn at. Creatures smaller than a person are drawn bigger still in the
/// game, so they read from afar; that's left out.
pub(super) fn true_size(body: &str, bodies: &Bodies, model: &Model) -> f64 {
    let own = bodies.get(body).and_then(|b| b.scale).unwrap_or(1.0);
    match model.extras["scale"].as_f64().filter(|s| *s > 0.0) {
        Some(drawn) => own / drawn,
        None => 1.0,
    }
}

/// Body `body`'s source files, built as the game builds it, at its true size.
pub fn source(body: &str, bodies: &Bodies) -> Source {
    let mut model = export(body, bodies, &[], None);
    let k = true_size(body, bodies, &model);
    grow(&mut model, k);
    let extras = &model.extras;
    let frame: Option<FramePainting> = extras["painter"].as_object().map(|p| {
        (
            serde_json::from_value(p["groups"].clone()).unwrap_or_default(),
            p["unit"].as_f64().unwrap_or(1.0),
        )
    });
    let colorations = colorations(body, bodies, frame.as_ref());
    Source {
        glb: gltf(&model, body, &colorations),
        meta: meta(body, bodies, &model, &colorations),
    }
}

/// `model` as a `.glb` in meters, its scene named `scene`, with a material variant for each of
/// `colorations`.
pub(super) fn gltf(model: &Model, scene: &str, colorations: &[Coloration]) -> Vec<u8> {
    let extras = &model.extras;
    let paints: Vec<Value> = extras["paints"].as_array().cloned().unwrap_or_default();
    let wears: Vec<Value> = extras["wears"].as_array().cloned().unwrap_or_default();
    let mats = materials(model, &paints, &wears, colorations);
    let mut bin = Binary::default();
    let index: BTreeMap<&str, usize> = model
        .bones
        .iter()
        .enumerate()
        .map(|(i, b)| (b.name.as_str(), i))
        .collect();
    let parent = |i: usize| {
        model.bones[i]
            .parent
            .as_deref()
            .and_then(|p| index.get(p).copied())
    };
    let meters = |v: f64| v as f32 * METERS;
    let mut nodes: Vec<Value> = (0..model.bones.len())
        .map(|i| {
            let base = parent(i).map_or([0.0; 3], |p| model.bones[p].at);
            let at = [0, 1, 2].map(|k| meters(model.bones[i].at[k] - base[k]));
            json!({"name": model.bones[i].name, "translation": at})
        })
        .collect();
    for i in 0..model.bones.len() {
        if let Some(p) = parent(i) {
            let children = nodes[p]
                .as_object_mut()
                .expect("a node")
                .entry("children")
                .or_insert_with(|| json!([]));
            children.as_array_mut().expect("a list").push(json!(i));
        }
    }
    let unbind: Vec<f32> = model
        .bones
        .iter()
        .flat_map(|b| {
            let mut m = [0.0f32; 16];
            for i in 0..4 {
                m[i * 5] = 1.0;
            }
            for i in 0..3 {
                m[12 + i] = -meters(b.at[i]);
            }
            m
        })
        .collect();
    let unbind = bin.floats(&unbind, 16, false);
    let mut shown: Vec<usize> = (0..model.bones.len()).filter(|&i| parent(i).is_none()).collect();
    let mut meshes = Vec::new();
    for part in &model.parts {
        meshes.push(mesh(&mut bin, model, part, &paints, &mats));
        nodes.push(json!({"name": part.name, "mesh": meshes.len() - 1, "skin": 0}));
        if part.shown {
            shown.push(nodes.len() - 1);
        }
    }
    let mut animations = Vec::new();
    for clip in &model.clips {
        let input = bin.floats(&clip.times, 1, true);
        let (mut samplers, mut channels) = (Vec::new(), Vec::new());
        let mut channel = |output: usize, node: usize, path: &str| {
            samplers.push(json!({"input": input, "output": output, "interpolation": "LINEAR"}));
            channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": node, "path": path}}));
        };
        for bone in 0..model.bones.len() {
            if !clip.translations[bone].is_empty() {
                let at: Vec<f32> = clip.translations[bone]
                    .iter()
                    .flatten()
                    .map(|v| v * METERS)
                    .collect();
                channel(bin.floats(&at, 3, false), bone, "translation");
            }
            if !clip.rotations[bone].is_empty() {
                let turns: Vec<f32> = clip.rotations[bone].iter().flatten().copied().collect();
                channel(bin.floats(&turns, 4, false), bone, "rotation");
            }
            if !clip.scales[bone].is_empty() {
                let sizes: Vec<f32> = clip.scales[bone].iter().flatten().copied().collect();
                channel(bin.floats(&sizes, 3, false), bone, "scale");
            }
        }
        animations.push(json!({"name": clip.name, "samplers": samplers, "channels": channels}));
    }
    let variants: Vec<Value> = colorations
        .iter()
        .map(|c| json!({"name": c.name, "extras": c.record}))
        .collect();
    // Marks are drawn only by viewers that know them, the rest showing their colors mixed in.
    let mut used = vec!["KHR_materials_variants"];
    if mats.list.iter().any(|m| m["extensions"].get(MARKS).is_some()) {
        used.push(MARKS);
    }
    let mut doc = json!({
        "asset": {"version": "2.0", "generator": "wanderdelve", "copyright": format!("{LICENSE}: no rights reserved")},
        "extensionsUsed": used,
        "extensions": {"KHR_materials_variants": {"variants": variants}},
        "scene": 0,
        "scenes": [{"name": scene, "nodes": shown}],
        "nodes": nodes,
        "meshes": meshes,
        "materials": mats.list,
        "skins": [{"joints": (0..model.bones.len()).collect::<Vec<_>>(), "inverseBindMatrices": unbind}],
    });
    if !animations.is_empty() {
        doc["animations"] = json!(animations);
    }
    doc["buffers"] = json!([{"byteLength": bin.bytes.len()}]);
    doc["bufferViews"] = json!(bin.views);
    doc["accessors"] = json!(bin.accessors);
    glb(&doc, bin.bytes)
}

/// The `.json` beside a body's `.glb`.
fn meta(body: &str, bodies: &Bodies, model: &Model, colorations: &[Coloration]) -> Value {
    let e = &model.extras;
    let family = bodies.get(body).map_or("", |b| b.skeleton.as_str());
    let in_meters = |v: &Value| -> Value {
        let moves: Map<String, Value> = v
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, list)| {
                let list: Vec<[f64; 3]> = serde_json::from_value(list.clone()).unwrap_or_default();
                let list: Vec<[f64; 3]> = list.iter().map(|m| m.map(|v| v * f64::from(METERS))).collect();
                (k.clone(), json!(list))
            })
            .collect();
        Value::Object(moves)
    };
    json!({
        "name": body,
        "family": family,
        "file": format!("{body}.glb"),
        "license": LICENSE,
        "credits": [{"what": "shape, paint and clips", "by": "WanderDelve's creature builder"}],
        "height": e["height"].as_f64().map(|h| h * f64::from(METERS)),
        "colorations": colorations.iter().map(|c| c.name.clone()).collect::<Vec<_>>(),
        "roles": e["roles"],
        "presets": presets_in_files(&e["presets"]),
        "game": {
            "sliders": e["sliders"],
            "scale": e["scale"],
            "scaleMoves": e["scaleMoves"],
            "glow": e["glow"],
            "shaderMarks": e["shaderMarks"],
            "painter": e["painter"],
            "options": e["options"],
            "joints": in_meters(&e["joints"]),
            "clips": e["clips"],
        },
    })
}

/// Writes every creature's source files into folder `out`, and the manifest listing them, giving
/// back how many there are. People are left out: they aren't monsters. Creatures on a person's
/// skeleton carry the person clips `baked` holds.
pub fn write_all(bodies: &Bodies, baked: Option<&Baked>, out: &std::path::Path) -> anyhow::Result<usize> {
    let names: Vec<&str> = bodies.iter().map(|(n, _)| n).collect();
    write(bodies, baked, &names, out)
}

/// The source files of `body`, a creature on a person's skeleton: built as the game builds it, in
/// its first coloration, at its body's own size, with no sliders or options, carrying the person
/// clips `baked` holds. The game builds these itself rather than reading the model.
pub fn humanoid_source(body: &str, bodies: &Bodies, baked: Option<&Baked>) -> Source {
    // The same look every time: the body's ranges at their middles, its lists' first choices.
    let mut random = || 0.5;
    let look = super::recipe::resolve_recipe(&json!({"body": body}), bodies, &mut random);
    let look = super::toon::colored(&look, bodies);
    let mesh = super::toon::person_mesh(&look);
    let model = super::export::export_built(body, &look, mesh, baked);
    let mut colorations = colorations(body, bodies, None);
    colorations.truncate(1);
    Source {
        glb: gltf(&model, body, &colorations),
        meta: meta(body, bodies, &model, &colorations),
    }
}

/// Whether body `name` is a person's, not a monster's.
fn is_person(name: &str, body: &super::bodies::BodyDef) -> bool {
    body.skeleton == "humanoid" && (name == "humanoid" || name.starts_with("person"))
}

/// Writes the source files of creatures `names` into folder `out`, and the manifest listing them,
/// giving back how many there are. People are left out.
pub fn write(
    bodies: &Bodies,
    baked: Option<&Baked>,
    names: &[&str],
    out: &std::path::Path,
) -> anyhow::Result<usize> {
    use anyhow::Context;
    let mut listed = Vec::new();
    for &name in names {
        // People's bodies are the `people` folder's, not monsters.
        let Some(body) = bodies.get(name).filter(|b| !is_person(name, b)) else {
            continue;
        };
        let folder = out.join("models").join(&body.skeleton);
        std::fs::create_dir_all(&folder)?;
        let s = if body.skeleton == "humanoid" {
            humanoid_source(name, bodies, baked)
        } else {
            source(name, bodies)
        };
        let path = folder.join(format!("{name}.glb"));
        std::fs::write(&path, &s.glb).with_context(|| format!("writing {}", path.display()))?;
        std::fs::write(
            folder.join(format!("{name}.json")),
            serde_json::to_string_pretty(&s.meta)? + "\n",
        )?;
        listed.push(json!({
            "name": name,
            "family": body.skeleton,
            "model": format!("models/{}/{name}.glb", body.skeleton),
            "meta": format!("models/{}/{name}.json", body.skeleton),
            "colorations": s.meta["colorations"],
        }));
    }
    let manifest = json!({"license": LICENSE, "units": "meters", "models": listed});
    std::fs::write(
        out.join("manifest.json"),
        serde_json::to_string_pretty(&manifest)? + "\n",
    )?;
    Ok(listed.len())
}

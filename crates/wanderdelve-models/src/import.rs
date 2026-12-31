//! Package models made from model source files, as the model repos keep them: each body's `.glb`
//! and the `.json` beside it read into the model `gltf::write` writes into a package.
//!
//! - Meters become feet again, the body kept at its true size, and the morph targets go back to 16 bits as package models have
//!   them.
//! - A face's paint is its material's extras, its tone the material's times its corners' grey,
//!   and its color the one under its marks where its `WDELVE_skin_marks` extension has any. A
//!   face of the `fixed` material is painted its corners' own color.
//! - Only the materials' own coloration is read: the game paints each coloration from its body.
//! - A serpent's laid-out spine comes back from its two UV sets.
//! - The `.json`'s `game` holds the rest of the model's extras.

use std::collections::HashSet;
use std::path::Path;

use anyhow::{Context, anyhow};
use serde_json::{Map, Value, json};

use crate::files::METERS;
use crate::files::{BODY_SHAPES, BODY_TYPES, MARKS, SLIDERS};
use crate::gltf::{Model, Part, clips, extras_of, skeleton};

/// A meter in feet.
fn feet(v: f32) -> f32 {
    (f64::from(v) / f64::from(METERS)) as f32
}

/// An sRGB channel from linear light, as glTF has colors.
fn srgb(v: f32) -> f64 {
    let v = f64::from(v);
    if v <= 0.0031308 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// `v` to six places, so numbers read back through 32-bit floats come out as they went in.
fn even(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

/// A model's paints and wears as they're gathered, each by its place.
#[derive(Default)]
struct Lists {
    paints: Vec<Value>,
    wears: Vec<Value>,
}

impl Lists {
    fn paint(&mut self, p: Value) -> u16 {
        let at = self.paints.iter().position(|x| *x == p).unwrap_or_else(|| {
            self.paints.push(p);
            self.paints.len() - 1
        });
        at as u16
    }

    /// One more than wear `w`'s place, or 0 for none.
    fn wear(&mut self, w: Option<Value>) -> u16 {
        let Some(w) = w else { return 0 };
        let at = self.wears.iter().position(|x| *x == w).unwrap_or_else(|| {
            self.wears.push(w);
            self.wears.len() - 1
        });
        at as u16 + 1
    }
}

/// `part` with its corners from `start` on, `corners` of them, spread out as `indices` picks them,
/// so each face has its own three.
fn spread_from(part: &mut Part, start: usize, corners: usize, indices: &[usize]) {
    // A list `n` to a corner, spread where this primitive gave it its corners.
    fn spread<T: Copy>(v: &mut Vec<T>, n: usize, start: usize, corners: usize, indices: &[usize]) {
        if v.len() != (start + corners) * n {
            return;
        }
        let from = start * n;
        let picked: Vec<T> = indices
            .iter()
            .flat_map(|&c| v[from + c * n..from + c * n + n].to_vec())
            .collect();
        v.truncate(from);
        v.extend(picked);
    }
    spread(&mut part.positions, 3, start, corners, indices);
    spread(&mut part.colors, 3, start, corners, indices);
    spread(&mut part.paints, 1, start, corners, indices);
    spread(&mut part.wears, 1, start, corners, indices);
    spread(&mut part.joints, 4, start, corners, indices);
    spread(&mut part.weights, 4, start, corners, indices);
    spread(&mut part.mail, 1, start, corners, indices);
    spread(&mut part.glows, 1, start, corners, indices);
    spread(&mut part.flows, 6, start, corners, indices);
    spread(&mut part.pattern_at, 3, start, corners, indices);
    for t in &mut part.targets {
        spread(t, 3, start, corners, indices);
    }
}

/// Each material's color under its marks, by its place, from the `WDELVE_skin_marks` extension
/// of a `.glb`'s materials.
fn marked_bases(glb: &[u8]) -> anyhow::Result<std::collections::HashMap<usize, [f32; 3]>> {
    let length = glb
        .get(12..16)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
        .ok_or_else(|| anyhow!("it's too short for a glTF"))?;
    let text = glb
        .get(20..20 + length)
        .ok_or_else(|| anyhow!("its JSON is cut short"))?;
    let json: Value = serde_json::from_slice(text).context("reading its JSON")?;
    Ok(json["materials"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(i, m)| {
            let base = m["extensions"][MARKS]["base"].as_array()?;
            let c = |k: usize| base.get(k).and_then(Value::as_f64).unwrap_or(1.0) as f32;
            Some((i, [c(0), c(1), c(2)]))
        })
        .collect())
}

/// The package model a body's source `.glb` and the `.json` beside it make.
pub fn import(glb: &[u8], meta: &Value) -> anyhow::Result<Model> {
    let file = gltf::Gltf::from_slice(glb).context("reading the glTF")?;
    let blob = file
        .blob
        .as_deref()
        .ok_or_else(|| anyhow!("it has no binary chunk"))?;
    let data = |b: gltf::Buffer| (b.index() == 0).then_some(blob);
    let doc = &file.document;
    let marked_bases = marked_bases(glb)?;
    let (mut bones, place) = skeleton(doc)?;
    for b in &mut bones {
        b.at = b.at.map(|v| even(v / f64::from(METERS)));
    }
    let mut sampled = clips(doc, blob, &place, bones.len());
    for clip in &mut sampled {
        for t in &mut clip.translations {
            for at in t.iter_mut() {
                *at = at.map(feet);
            }
        }
    }
    // The sliders the model has, in the order a model's sliders go: a person's body shapes, then
    // their height last.
    let has = |s: &str| meta["game"]["sliders"].get(s).is_some();
    let targets: Vec<String> = SLIDERS
        .iter()
        .chain(&BODY_SHAPES)
        .chain(&["height"])
        .filter(|s| has(s))
        .flat_map(|s| [format!("{s}_lo"), format!("{s}_hi")])
        .collect();
    let shown: Vec<usize> = doc
        .default_scene()
        .into_iter()
        .flat_map(|s| {
            s.nodes()
                .filter_map(|n| n.mesh())
                .map(|m| m.index())
                .collect::<Vec<_>>()
        })
        .collect();
    let mut lists = Lists::default();
    let mut parts = Vec::new();
    for mesh in doc.meshes() {
        let mut extras = extras_of(mesh.extras())?;
        let own: Vec<String> = match extras.as_object_mut().and_then(|e| e.remove("targetNames")) {
            Some(names) => serde_json::from_value(names)?,
            None => Vec::new(),
        };
        if extras.as_object().is_some_and(Map::is_empty) {
            extras = Value::Null;
        }
        let mut part = Part {
            name: mesh.name().unwrap_or_default().to_string(),
            shown: shown.contains(&mesh.index()),
            extras,
            targets: vec![Vec::new(); targets.len()],
            ..Part::default()
        };
        let mut laid = false;
        for prim in mesh.primitives() {
            let r = prim.reader(data);
            let start = part.positions.len() / 3;
            let material = prim.material();
            let paint = extras_of(material.extras())?;
            // Its color under its marks, where it has any.
            let rgb = match material.index().and_then(|i| marked_bases.get(&i)) {
                Some(base) => [base[0], base[1], base[2], 1.0],
                None => material.pbr_metallic_roughness().base_color_factor(),
            };
            let positions: Vec<[f32; 3]> = r
                .read_positions()
                .ok_or_else(|| anyhow!("mesh {} has a primitive with no corners", mesh.index()))?
                .collect();
            let corners = positions.len();
            let greys: Vec<[f32; 3]> = r
                .read_colors(0)
                .map(|c| c.into_rgb_f32().collect())
                .unwrap_or_else(|| vec![[1.0; 3]; corners]);
            part.positions
                .extend(positions.iter().flatten().map(|&v| feet(v)));
            for grey in &greys {
                let (value, color) = paint_at(&paint, rgb, *grey);
                part.colors.extend(color);
                part.paints.push(lists.paint(value));
                part.wears.push(lists.wear(paint.get("wear").cloned()));
            }
            part.joints.extend(
                r.read_joints(0)
                    .map(|j| j.into_u16().flatten().collect::<Vec<_>>())
                    .unwrap_or_else(|| vec![0; corners * 4]),
            );
            part.weights.extend(
                r.read_weights(0)
                    .map(|w| w.into_f32().flatten().collect::<Vec<_>>())
                    .unwrap_or_else(|| [1.0, 0.0, 0.0, 0.0].repeat(corners)),
            );
            match prim.get(&gltf::Semantic::Extras("MAIL".into())) {
                Some(a) => part.mail.extend(
                    gltf::accessor::Iter::<f32>::new(a, data).ok_or_else(|| anyhow!("unreadable _MAIL"))?,
                ),
                None => part.mail.extend(vec![0.0; corners]),
            }
            let custom = |name: &str| -> anyhow::Result<Option<Vec<f32>>> {
                prim.get(&gltf::Semantic::Extras(name.into()))
                    .map(|a| match name {
                        "GLOW" => gltf::accessor::Iter::<f32>::new(a, data).map(|i| i.collect()),
                        _ => gltf::accessor::Iter::<[f32; 3]>::new(a, data).map(|i| i.flatten().collect()),
                    })
                    .map(|v| v.ok_or_else(|| anyhow!("unreadable _{name}")))
                    .transpose()
            };
            match custom("GLOW")? {
                Some(g) => part.glows.extend(g),
                None => part.glows.extend(vec![0.0; corners]),
            }
            match (custom("FLOW")?, custom("FLOW_TIP")?) {
                (Some(flow), Some(tip)) => part.flows.extend(
                    crate::gltf::joined(&flow, &tip)
                        .chunks(6)
                        .flat_map(|f| [f[0], f[1], feet(f[2]), f[3], feet(f[4]), f[5]]),
                ),
                _ => part.flows.extend(vec![0.0; corners * 6]),
            }
            if let (Some(a), Some(b)) = (r.read_tex_coords(0), r.read_tex_coords(1)) {
                laid = true;
                for (across_along, up) in a.into_f32().zip(b.into_f32()) {
                    part.pattern_at
                        .extend([across_along[0], up[0], across_along[1]].map(feet));
                }
            }
            let mut moved = vec![false; targets.len()];
            for (name, target) in own.iter().zip(prim.morph_targets()) {
                let t = targets
                    .iter()
                    .position(|n| n == name)
                    .ok_or_else(|| anyhow!("mesh {} has a target {name} no slider has", mesh.index()))?;
                let a = target
                    .positions()
                    .ok_or_else(|| anyhow!("a target with no moves"))?;
                let moves = gltf::accessor::Iter::<[f32; 3]>::new(a, data)
                    .ok_or_else(|| anyhow!("unreadable target"))?;
                part.targets[t].extend(moves.flatten().map(feet));
                moved[t] = true;
            }
            for (t, moved) in moved.iter().enumerate() {
                if !moved {
                    part.targets[t].extend(vec![0.0; corners * 3]);
                }
            }
            // Faces sharing corners each get their own three back.
            if let Some(indices) = r.read_indices() {
                let indices: Vec<usize> = indices.into_u32().map(|i| i as usize).collect();
                spread_from(&mut part, start, corners, &indices);
            }
        }
        if laid && part.pattern_at.len() != part.positions.len() {
            return Err(anyhow!("mesh {} lays out only some of its corners", mesh.index()));
        }
        // None glowing or flowing keeps none.
        if part.glows.iter().all(|&g| g == 0.0) {
            part.glows.clear();
        }
        if part.flows.chunks(6).all(|f| f[0] == 0.0) {
            part.flows.clear();
        }
        parts.push(part);
    }
    let game = &meta["game"];
    let joints: Map<String, Value> = game["joints"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, list)| {
            let list: Vec<[f64; 3]> = serde_json::from_value(list.clone()).unwrap_or_default();
            let list: Vec<[f64; 3]> = list
                .iter()
                .map(|m| m.map(|v| even(v / f64::from(METERS))))
                .collect();
            (k.clone(), json!(list))
        })
        .collect();
    Ok(Model {
        bones,
        targets,
        parts,
        clips: sampled,
        extras: json!({
            "body": meta["name"],
            "height": meta["height"].as_f64().map(|h| even(h / f64::from(METERS))),
            "sliders": game["sliders"],
            "scale": game["scale"],
            "scaleMoves": game["scaleMoves"],
            "glow": game["glow"],
            "shaderMarks": game["shaderMarks"],
            "painter": game["painter"],
            "paints": lists.paints,
            "wears": lists.wears,
            "options": crate::files::options_sized(&game["options"], |v| even(v / f64::from(METERS))),
            "joints": joints,
            "clips": game["clips"],
            "roles": meta["roles"],
            "presets": crate::files::presets_from_files(&meta["presets"]),
            "uneven": [],
        }),
    })
}

/// The paint a corner of grey `grey` has on a material with extras `paint` and color `rgb`, as
/// the model's extras hold it, and the corner's color.
fn paint_at(paint: &Value, rgb: [f32; 4], grey: [f32; 3]) -> (Value, [f32; 3]) {
    let Some(o) = paint.as_object() else {
        // A face built in a color of its own.
        let own = grey.map(|v| even(srgb(v)));
        return (json!({"rgb": own}), grey);
    };
    let mut out = o.clone();
    out.remove("wear");
    let base = [0, 1, 2].map(|k| srgb(rgb[k]));
    let shade = if o.contains_key("tint") {
        out.remove("tone");
        1.0
    } else {
        let top = o.get("tone").and_then(Value::as_f64).unwrap_or(1.0);
        let share = srgb(grey[0]);
        out.insert("tone".into(), json!(even(share * top)));
        share
    };
    let color = base.map(|v| linear((v * shade).min(1.0)));
    (Value::Object(out), color)
}

/// A channel of light as glTF has it, from sRGB.
fn linear(v: f64) -> f32 {
    let v = if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    };
    v as f32
}

/// Part `part` of a model whose paints and wears are `from`'s, with them listed in `into`'s.
fn moved_into(mut part: Part, from: &Model, into: &mut Model) -> Part {
    let mut find = |list: &str, entry: &Value| -> u16 {
        let mine = into.extras[list].as_array_mut().expect("a list");
        let at = mine.iter().position(|e| e == entry).unwrap_or_else(|| {
            mine.push(entry.clone());
            mine.len() - 1
        });
        at as u16
    };
    part.paints = part
        .paints
        .iter()
        .map(|&p| find("paints", &from.extras["paints"][p as usize]))
        .collect();
    part.wears = part
        .wears
        .iter()
        .map(|&w| match w {
            0 => 0,
            w => find("wears", &from.extras["wears"][w as usize - 1]) + 1,
        })
        .collect();
    part
}

/// Whether the body manifest entry `body` wears the piece entry `piece`: every piece, unless it
/// lists the pieces its people wear, each `<slot>-<type>`.
fn wears(body: &Value, piece: &Value) -> bool {
    let Some(listed) = body["pieces"].as_array() else {
        return true;
    };
    let name = format!(
        "{}-{}",
        piece["slot"].as_str().unwrap_or(""),
        piece["type"].as_str().unwrap_or("")
    );
    listed.iter().any(|p| p.as_str() == Some(name.as_str()))
}

/// Whether armor piece `piece` goes on body `body`: its skeleton is the body's, or the start of it,
/// where a people's body has bones besides, for tails or wings, after every person's.
fn fits(piece: &Model, body: &Model) -> bool {
    piece.bones.len() <= body.bones.len()
        && piece.bones.iter().zip(&body.bones).all(|(p, b)| p.name == b.name)
}

/// The package person model for each body in people source folder `from`, as `people` writes
/// it, by its id: `person-<body>`, or `person-<people>-<body>` for a body of another set than
/// `person` (offers::person_model), the body with each of its pieces as options of its slot, as
/// `armor:<slot>` `<type>` or `<type>-<style>`: those its entry's `pieces` list, where it has one. The model's `person` is the body type as looks
/// name it.
pub fn people(from: &Path) -> anyhow::Result<Vec<(String, Model)>> {
    let read = |path: &str| -> anyhow::Result<Vec<u8>> {
        let path = from.join(path);
        std::fs::read(&path).with_context(|| format!("reading {}", path.display()))
    };
    let json = |path: &str| -> anyhow::Result<Value> { Ok(serde_json::from_slice(&read(path)?)?) };
    let manifest = json("manifest.json")?;
    let listed: Vec<&Value> = manifest["people"].as_array().into_iter().flatten().collect();
    let mut out = Vec::new();
    for body in listed.iter().filter(|e| e["kind"] == "body") {
        let name = body["name"]
            .as_str()
            .ok_or_else(|| anyhow!("a body with no name"))?;
        let Some((_, look_name)) = BODY_TYPES.iter().find(|(n, _)| *n == name) else {
            return Err(anyhow!("{name} is no body type"));
        };
        let file = |e: &Value, k: &str| e[k].as_str().unwrap_or_default().to_string();
        let mut model = import(&read(&file(body, "model"))?, &json(&file(body, "meta"))?)
            .with_context(|| format!("body {name}"))?;
        model.extras["person"] = json!(look_name);
        let mut options: Vec<Value> = model.extras["options"].as_array().cloned().unwrap_or_default();
        for entry in listed
            .iter()
            .filter(|e| e["kind"] == "piece" && e["body"] == name && wears(body, e))
        {
            let meta = json(&file(entry, "meta"))?;
            let (Some(slot), Some(kind)) = (meta["slot"].as_str(), meta["type"].as_str()) else {
                return Err(anyhow!("a piece of {name} with no slot or type"));
            };
            let piece = import(&read(&file(entry, "model"))?, &meta)
                .with_context(|| format!("piece {slot}-{kind} of {name}"))?;
            if !fits(&piece, &model) {
                return Err(anyhow!("{slot}-{kind} isn't on {name}'s skeleton"));
            }
            let key = format!("armor:{slot}");
            let shown = format!("{slot}-{kind}");
            for part in &piece.parts {
                let value = match part.name.split_once("|style=") {
                    Some((_, style)) => format!("{kind}-{style}"),
                    None if part.name == shown => kind.to_string(),
                    None => continue,
                };
                let mut part = moved_into(part.clone(), &piece, &mut model);
                part.name = format!("{key}|{key}={value}");
                part.shown = false;
                part.extras = json!({"option": key, "value": value});
                options.push(json!({
                    "key": key,
                    "value": value,
                    "parts": [part.name],
                    "hides": meta["replaces"],
                    "covers": meta["covers"],
                }));
                model.parts.push(part);
            }
        }
        // What's worn together goes on after what it's made of, its pieces among them.
        let (together, alone): (Vec<Value>, Vec<Value>) = options
            .into_iter()
            .partition(|o| o["key"].as_str().is_some_and(|k| k.contains('+')));
        model.extras["options"] = json!(alone.into_iter().chain(together).collect::<Vec<_>>());
        let people = body["people"].as_str().unwrap_or("person");
        let id = super::offers::person_model(people, look_name)
            .ok_or_else(|| anyhow!("{name} is no body type"))?;
        out.push((id, model));
    }
    Ok(out)
}

/// The package weapon model for each weapon and style in people source folder `from`, by its id,
/// `<kind>-<style>`: the part the style shows, alone.
pub fn weapons(from: &Path) -> anyhow::Result<Vec<(String, Model)>> {
    let read = |path: &str| -> anyhow::Result<Vec<u8>> {
        let path = from.join(path);
        std::fs::read(&path).with_context(|| format!("reading {}", path.display()))
    };
    let manifest: Value = serde_json::from_slice(&read("manifest.json")?)?;
    let mut out = Vec::new();
    for entry in manifest["people"].as_array().into_iter().flatten() {
        if entry["kind"] != "weapon" {
            continue;
        }
        let meta: Value = serde_json::from_slice(&read(entry["meta"].as_str().unwrap_or_default())?)?;
        let kind = meta["type"]
            .as_str()
            .ok_or_else(|| anyhow!("a weapon with no type"))?;
        let model = import(&read(entry["model"].as_str().unwrap_or_default())?, &meta)
            .with_context(|| format!("weapon {kind}"))?;
        for part in &model.parts {
            let style = match part.name.split_once("|style=") {
                Some((_, style)) => style,
                None if part.name == kind => "fine",
                None => continue,
            };
            let mut one = model.clone();
            let mut part = part.clone();
            part.name = kind.to_string();
            part.shown = true;
            part.extras = Value::Null;
            one.parts = vec![part];
            one.extras = json!({
                "kind": kind,
                "style": style,
                "paints": model.extras["paints"],
                "wears": model.extras["wears"],
            });
            out.push((format!("{kind}-{style}"), one));
        }
    }
    Ok(out)
}

/// Writes package model `model`, of kind `kind` (`models` or `weapons`), into a package's
/// `assets` folder `out` as `<kind>/<id>.glb`, with the `.json` beside it naming it.
fn put(out: &Path, kind: &str, id: &str, model: &Model) -> anyhow::Result<std::path::PathBuf> {
    std::fs::create_dir_all(out.join(kind))?;
    let path = out.join(kind).join(format!("{id}.glb"));
    std::fs::write(&path, crate::gltf::write(model))
        .with_context(|| format!("writing {}", path.display()))?;
    let note = serde_json::to_string_pretty(&json!({"name": id, "file": format!("{id}.glb")}))?;
    std::fs::write(out.join(kind).join(format!("{id}.json")), note + "\n")?;
    Ok(path)
}

/// Makes a package model of each model source folder `from` holds, writing each into folder
/// `out`, a package's `assets` folder. Each body a creatures' `manifest.json` lists becomes
/// `models/<body>.glb`, but those on a person's skeleton, which the game builds itself. From people's, each body with its pieces becomes
/// `models/person-<body>.glb` and each weapon's style `weapons/<kind>-<style>.glb`. Each has a
/// `.json` beside it naming it. Gives back the model files written.
pub fn write_all(from: &Path, out: &Path) -> anyhow::Result<Vec<std::path::PathBuf>> {
    let path = from.join("manifest.json");
    let text = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
    let manifest: Value = serde_json::from_slice(&text)?;
    if manifest.get("people").is_none() {
        return write_models(from, out);
    }
    let mut written = Vec::new();
    for (id, model) in people(from)? {
        written.push(put(out, "models", &id, &model)?);
    }
    for (id, model) in weapons(from)? {
        written.push(put(out, "weapons", &id, &model)?);
    }
    Ok(written)
}

/// The bodies `write_all` makes from the `manifest.json` in `from`.
fn write_models(from: &Path, out: &Path) -> anyhow::Result<Vec<std::path::PathBuf>> {
    let read = |path: &Path| std::fs::read(path).with_context(|| format!("reading {}", path.display()));
    let manifest: Value = serde_json::from_slice(&read(&from.join("manifest.json"))?)?;
    let mut written = Vec::new();
    let mut seen = HashSet::new();
    for entry in manifest["models"].as_array().into_iter().flatten() {
        let (Some(name), Some(model), Some(meta)) = (
            entry["name"].as_str(),
            entry["model"].as_str(),
            entry["meta"].as_str(),
        ) else {
            continue;
        };
        if !seen.insert(name.to_string()) {
            return Err(anyhow!("the manifest lists {name} twice"));
        }
        // A creature on a person's skeleton the game builds itself, not from a model.
        if entry["family"] == "humanoid" {
            continue;
        }
        let meta: Value = serde_json::from_slice(&read(&from.join(meta))?)?;
        let made = import(&read(&from.join(model))?, &meta).with_context(|| format!("model {name}"))?;
        written.push(put(out, "models", name, &made)?);
    }
    Ok(written)
}

#[cfg(test)]
mod fits_tests {
    use super::super::body::Bone;
    use super::super::gltf::Model;
    use super::{fits, wears};
    use serde_json::json;

    #[test]
    fn a_body_listing_its_peoples_pieces_wears_only_those() {
        let plate = json!({"kind": "piece", "slot": "chest", "type": "plate"});
        let cloth = json!({"kind": "piece", "slot": "legs", "type": "cloth"});
        let everyone = json!({"kind": "body", "name": "broad"});
        let orc = json!({"kind": "body", "name": "broad", "people": "orc", "pieces": ["chest-plate"]});
        assert!(wears(&everyone, &plate) && wears(&everyone, &cloth));
        assert!(wears(&orc, &plate) && !wears(&orc, &cloth));
    }

    fn on(names: &[&str]) -> Model {
        Model {
            bones: names
                .iter()
                .map(|n| Bone {
                    name: (*n).to_string(),
                    parent: None,
                    at: Default::default(),
                })
                .collect(),
            ..Model::default()
        }
    }

    #[test]
    fn a_piece_goes_on_a_body_whose_skeleton_starts_with_its_own() {
        let piece = on(&["root", "spine", "head"]);
        assert!(fits(&piece, &on(&["root", "spine", "head"])));
        // A tail's bones come after every person's.
        assert!(fits(&piece, &on(&["root", "spine", "head", "tail_01"])));
        assert!(!fits(&piece, &on(&["root", "tail_01", "spine", "head"])));
        assert!(!fits(&piece, &on(&["root", "spine"])));
    }
}

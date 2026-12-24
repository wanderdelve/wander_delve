//! Package models made from model source files, as `source` writes them: each body's `.glb` and
//! the `.json` beside it read back into the model `gltf::write` writes into a package.
//!
//! - Meters become feet again, and the morph targets go back to 16 bits as package models have
//!   them.
//! - A face's paint is its material's extras, its tone the material's times its corners' grey. A
//!   face of the `fixed` material is painted its corners' own color.
//! - Only the materials' own coloration is read: the game paints each coloration from its body.
//! - A serpent's laid-out spine comes back from its two UV sets.
//! - The `.json`'s `game` holds the rest of the model's extras, its clips' speeds in meters a
//!   second.

use std::collections::HashSet;
use std::path::Path;

use anyhow::{Context, anyhow};
use serde_json::{Map, Value, json};

use super::export::SLIDERS;
use super::gltf::{Model, Part, clips, extras_of, skeleton};
use super::source::{METERS, per_second};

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

/// The package model a body's source `.glb` and the `.json` beside it make.
pub fn import(glb: &[u8], meta: &Value) -> anyhow::Result<Model> {
    let file = gltf::Gltf::from_slice(glb).context("reading the glTF")?;
    let blob = file
        .blob
        .as_deref()
        .ok_or_else(|| anyhow!("it has no binary chunk"))?;
    let data = |b: gltf::Buffer| (b.index() == 0).then_some(blob);
    let doc = &file.document;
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
    let targets: Vec<String> = SLIDERS
        .iter()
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
            let material = prim.material();
            let paint = extras_of(material.extras())?;
            let rgb = material.pbr_metallic_roughness().base_color_factor();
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
            part.mail.extend(vec![0.0; corners]);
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
        }
        if laid && part.pattern_at.len() != part.positions.len() {
            return Err(anyhow!("mesh {} lays out only some of its corners", mesh.index()));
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
            "options": game["options"],
            "joints": joints,
            "clips": per_second(&game["clips"], 1.0 / f64::from(METERS)),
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

/// Makes a package model of each body model source folder `from` lists in its manifest, writing
/// each into folder `out`, a package's `assets` folder, as `models/<body>.glb` and the `.json`
/// beside it naming it. Gives back the model files written.
pub fn write_all(from: &Path, out: &Path) -> anyhow::Result<Vec<std::path::PathBuf>> {
    let read = |path: &Path| std::fs::read(path).with_context(|| format!("reading {}", path.display()));
    let manifest: Value = serde_json::from_slice(&read(&from.join("manifest.json"))?)?;
    std::fs::create_dir_all(out.join("models"))?;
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
        let meta: Value = serde_json::from_slice(&read(&from.join(meta))?)?;
        let made = import(&read(&from.join(model))?, &meta).with_context(|| format!("model {name}"))?;
        let path = out.join("models").join(format!("{name}.glb"));
        std::fs::write(&path, super::gltf::write(&made))
            .with_context(|| format!("writing {}", path.display()))?;
        let note = serde_json::to_string_pretty(&json!({"name": name, "file": format!("{name}.glb")}))?;
        std::fs::write(out.join("models").join(format!("{name}.json")), note + "\n")?;
        written.push(path);
    }
    Ok(written)
}

//! Characters as glTF 2.0 binary files (`.glb`): a body's skeleton, its parts, each a mesh skinned
//! to the skeleton with a morph target for each end of each slider, and clips sampled from its
//! rig. Written by our own writer, read back by the `gltf` crate.
//!
//! - Bone `i` is node `i`, resting unturned at its place against its parent's.
//! - Each part is a mesh of its own, on a node of its own, skinned to the skeleton. Only the parts
//!   a plain look shows are in the scene, so a viewer shows one whole body.
//! - Each corner carries its paint (`_PAINT`, a place in the model's paint list), its wear
//!   (`_WEAR`, one more than a place in the model's wear list, 0 for none) and whether it's chain
//!   mail (`_MAIL`) besides its position, color, bones and weights; on a serpent, where it sits
//!   with the body laid out straight along its spine (`_PATTERN`), for its marks; where it shines
//!   by itself (`_GLOW`); and on a flowing surface such as a flame, its surface, how far round,
//!   how far along (`_FLOW`), and the share to its tip, its sway and its seed (`_FLOW_TIP`).
//! - A part's faces share the corners they have alike in everything, moves and all, picked by
//!   its indices; read back, each face has its own three again.
//! - Colors are linear, as glTF has them.
//! - Morph targets are 16-bit: normalized shorts, each target's own scale (its largest move) in its
//!   mesh's extras under `targetScales`, so a mesh's moves are the shorts times its scale. Viewers
//!   other than ours show them shrunk by that scale.

use std::collections::HashMap;

use anyhow::{Context, anyhow, bail};
use serde_json::{Map, Value, json};

use super::body::Bone;

/// A body as its file holds it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Model {
    pub bones: Vec<Bone>,
    /// The morph targets' names, the same for every part.
    pub targets: Vec<String>,
    pub parts: Vec<Part>,
    pub clips: Vec<Sampled>,
    /// What else the body's file says, such as its paint list.
    pub extras: Value,
}

/// One part of a body, or one way of it: its corners, three to a face.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Part {
    pub name: String,
    /// Whether a plain look shows it.
    pub shown: bool,
    /// What else the part's mesh says, such as when it's worn.
    pub extras: Value,
    pub positions: Vec<f32>,
    pub colors: Vec<f32>,
    pub joints: Vec<u16>,
    pub weights: Vec<f32>,
    pub paints: Vec<u16>,
    pub wears: Vec<u16>,
    pub mail: Vec<f32>,
    /// Where each corner's marks are drawn from, three numbers a corner, where that isn't where
    /// it rests; empty where it is.
    pub pattern_at: Vec<f32>,
    /// Whether each corner shines by itself, 1 or 0; empty where none does.
    pub glows: Vec<f32>,
    /// Each corner's flow, six numbers a corner as `BodyMesh::flows` has them; empty where none
    /// flows.
    pub flows: Vec<f32>,
    /// Each morph target's moves of its corners, in the order of the model's targets.
    pub targets: Vec<Vec<f32>>,
}

impl Part {
    /// The part with the corners its faces have alike in everything shared, and which of them
    /// make each face, three to a face.
    pub fn shared(&self) -> (Part, Vec<u32>) {
        let corners = self.positions.len() / 3;
        let per = |v: &[f32]| v.len().checked_div(corners).unwrap_or(0);
        let floats: Vec<(&[f32], usize)> = [
            self.positions.as_slice(),
            &self.colors,
            &self.weights,
            &self.mail,
            &self.pattern_at,
            &self.glows,
            &self.flows,
        ]
        .into_iter()
        .chain(self.targets.iter().map(Vec::as_slice))
        .map(|v| (v, per(v)))
        .collect();
        let shorts: Vec<(&[u16], usize)> = [self.joints.as_slice(), &self.paints, &self.wears]
            .into_iter()
            .map(|v| (v, v.len().checked_div(corners).unwrap_or(0)))
            .collect();
        let mut seen: HashMap<Vec<u32>, u32> = HashMap::new();
        let mut kept: Vec<usize> = Vec::new();
        let indices: Vec<u32> = (0..corners)
            .map(|c| {
                let mut key: Vec<u32> = Vec::new();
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
        let order: Vec<usize> = kept;
        (self.picked(&order), indices)
    }

    /// Each face with its own three corners again, from the corners `indices` picks.
    pub fn spread(&self, indices: &[u32]) -> Part {
        let order: Vec<usize> = indices.iter().map(|&i| i as usize).collect();
        self.picked(&order)
    }

    /// The part with the corners `order` names, in that order.
    fn picked(&self, order: &[usize]) -> Part {
        let corners = self.positions.len() / 3;
        fn pick<T: Copy>(v: &[T], corners: usize, order: &[usize]) -> Vec<T> {
            if v.is_empty() || corners == 0 {
                return Vec::new();
            }
            let n = v.len() / corners;
            order
                .iter()
                .flat_map(|&c| v[c * n..c * n + n].iter().copied())
                .collect()
        }
        Part {
            name: self.name.clone(),
            shown: self.shown,
            extras: self.extras.clone(),
            positions: pick(&self.positions, corners, order),
            colors: pick(&self.colors, corners, order),
            joints: pick(&self.joints, corners, order),
            weights: pick(&self.weights, corners, order),
            paints: pick(&self.paints, corners, order),
            wears: pick(&self.wears, corners, order),
            mail: pick(&self.mail, corners, order),
            pattern_at: pick(&self.pattern_at, corners, order),
            glows: pick(&self.glows, corners, order),
            flows: pick(&self.flows, corners, order),
            targets: self.targets.iter().map(|t| pick(t, corners, order)).collect(),
        }
    }
}

/// A clip, sampled: when each sample is, and each bone's place, turn and size against its parent's
/// at each.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sampled {
    pub name: String,
    pub times: Vec<f32>,
    /// By bone, in the skeleton's order.
    pub translations: Vec<Vec<[f32; 3]>>,
    pub rotations: Vec<Vec<[f32; 4]>>,
    pub scales: Vec<Vec<[f32; 3]>>,
}

pub(super) const FLOAT: u32 = 5126;
const UNSIGNED_SHORT: u32 = 5123;
const SHORT: u32 = 5122;
const UNSIGNED_BYTE: u32 = 5121;

/// What a file's binary chunk holds as it's written: its bytes, views and accessors.
#[derive(Default)]
pub(super) struct Binary {
    pub(super) bytes: Vec<u8>,
    pub(super) views: Vec<Value>,
    pub(super) accessors: Vec<Value>,
}

impl Binary {
    pub(super) fn view(&mut self, bytes: &[u8]) -> usize {
        while !self.bytes.len().is_multiple_of(4) {
            self.bytes.push(0);
        }
        self.views
            .push(json!({"buffer": 0, "byteOffset": self.bytes.len(), "byteLength": bytes.len()}));
        self.bytes.extend_from_slice(bytes);
        self.views.len() - 1
    }

    /// Marks the view under accessor `a` as holding vertex data.
    pub(super) fn for_vertices(&mut self, a: &Value) {
        let view = a
            .as_u64()
            .and_then(|a| self.accessors[a as usize]["bufferView"].as_u64());
        if let Some(v) = view {
            self.views[v as usize]["target"] = json!(34962);
        }
    }

    /// An accessor of floats, `width` to an element (1, 3, 4 or 16), with its bounds where glTF
    /// asks for them.
    pub(super) fn floats(&mut self, values: &[f32], width: usize, bounds: bool) -> usize {
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        let view = self.view(&bytes);
        let mut accessor = json!({
            "bufferView": view,
            "componentType": FLOAT,
            "count": values.len() / width,
            "type": kind_of(width),
        });
        if bounds {
            let (mut lo, mut hi) = (vec![f32::MAX; width], vec![f32::MIN; width]);
            for e in values.chunks(width) {
                for i in 0..width {
                    lo[i] = lo[i].min(e[i]);
                    hi[i] = hi[i].max(e[i]);
                }
            }
            if values.is_empty() {
                (lo, hi) = (vec![0.0; width], vec![0.0; width]);
            }
            accessor["min"] = json!(lo);
            accessor["max"] = json!(hi);
        }
        self.accessors.push(accessor);
        self.accessors.len() - 1
    }

    /// Three-number moves as floats, with their bounds. Only the corners that move are written,
    /// as a sparse accessor, where that's smaller, and none where none move.
    pub(super) fn sparse_floats(&mut self, values: &[f32]) -> usize {
        let corners = values.len() / 3;
        let moving: Vec<usize> = (0..corners)
            .filter(|&c| values[c * 3..c * 3 + 3].iter().any(|v| *v != 0.0))
            .collect();
        let wide = corners > usize::from(u16::MAX);
        if moving.len() * (if wide { 16 } else { 14 }) >= corners * 12 {
            return self.floats(values, 3, true);
        }
        // Where none move, one is written as moving nowhere: glTF wants a sparse accessor to
        // have one, and some readers want an accessor to have a buffer.
        let moving = if moving.is_empty() { vec![0] } else { moving };
        let (mut lo, mut hi) = ([0.0f32; 3], [0.0f32; 3]);
        for e in values.chunks(3) {
            for i in 0..3 {
                lo[i] = lo[i].min(e[i]);
                hi[i] = hi[i].max(e[i]);
            }
        }
        let indices: Vec<u8> = if wide {
            moving.iter().flat_map(|&c| (c as u32).to_le_bytes()).collect()
        } else {
            moving.iter().flat_map(|&c| (c as u16).to_le_bytes()).collect()
        };
        let indices = self.view(&indices);
        let bytes: Vec<u8> = moving
            .iter()
            .flat_map(|&c| &values[c * 3..c * 3 + 3])
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let at = self.view(&bytes);
        self.accessors.push(json!({
            "componentType": FLOAT,
            "count": corners,
            "type": "VEC3",
            "min": lo,
            "max": hi,
            "sparse": {
                "count": moving.len(),
                "indices": {"bufferView": indices, "componentType": if wide { 5125 } else { UNSIGNED_SHORT }},
                "values": {"bufferView": at},
            },
        }));
        self.accessors.len() - 1
    }

    /// Three-number moves as normalized shorts, giving the accessor and the scale to multiply
    /// them by. Only the corners that move are written, as a sparse accessor, where that's
    /// smaller; otherwise each is padded to eight bytes, as glTF wants vertex data.
    pub(super) fn moves(&mut self, values: &[f32]) -> (usize, f32) {
        let scale = values.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(1e-9);
        let q = |v: f32| ((v / scale) * 32767.0).round() as i16;
        let shorts: Vec<[i16; 3]> = values.chunks(3).map(|e| [q(e[0]), q(e[1]), q(e[2])]).collect();
        let (mut lo, mut hi) = ([0.0f32; 3], [0.0f32; 3]);
        for e in &shorts {
            for i in 0..3 {
                lo[i] = lo[i].min(f32::from(e[i]) / 32767.0);
                hi[i] = hi[i].max(f32::from(e[i]) / 32767.0);
            }
        }
        let moving: Vec<usize> = (0..shorts.len()).filter(|&c| shorts[c] != [0; 3]).collect();
        let wide = shorts.len() > usize::from(u16::MAX);
        let mut accessor = json!({
            "componentType": SHORT,
            "normalized": true,
            "count": shorts.len(),
            "type": "VEC3",
            "min": lo,
            "max": hi,
        });
        if moving.len() * (if wide { 10 } else { 8 }) < shorts.len() * 8 {
            let indices: Vec<u8> = if wide {
                moving.iter().flat_map(|&c| (c as u32).to_le_bytes()).collect()
            } else {
                moving.iter().flat_map(|&c| (c as u16).to_le_bytes()).collect()
            };
            let indices = self.view(&indices);
            let values: Vec<u8> = moving
                .iter()
                .flat_map(|&c| shorts[c])
                .flat_map(i16::to_le_bytes)
                .collect();
            let values = self.view(&values);
            accessor["sparse"] = json!({
                "count": moving.len(),
                "indices": {"bufferView": indices, "componentType": if wide { 5125 } else { UNSIGNED_SHORT }},
                "values": {"bufferView": values},
            });
        } else {
            let bytes: Vec<u8> = shorts
                .iter()
                .flat_map(|e| [e[0], e[1], e[2], 0])
                .flat_map(i16::to_le_bytes)
                .collect();
            let view = self.view(&bytes);
            self.views[view]["byteStride"] = json!(8);
            accessor["bufferView"] = json!(view);
        }
        self.accessors.push(accessor);
        (self.accessors.len() - 1, scale)
    }

    /// Colors, 0 to 1, as bytes with an opaque alpha.
    pub(super) fn colors(&mut self, values: &[f32]) -> usize {
        let bytes: Vec<u8> = values
            .chunks(3)
            .flat_map(|c| [c[0], c[1], c[2], 1.0].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8))
            .collect();
        let view = self.view(&bytes);
        self.accessors.push(json!({
            "bufferView": view,
            "componentType": UNSIGNED_BYTE,
            "normalized": true,
            "count": values.len() / 3,
            "type": "VEC4",
        }));
        self.accessors.len() - 1
    }

    /// Bones by place, four to a corner: bytes where every place fits in one.
    pub(super) fn joints(&mut self, values: &[u16]) -> usize {
        if values.iter().any(|&j| j > 255) {
            return self.shorts(values, 4);
        }
        let bytes: Vec<u8> = values.iter().map(|&j| j as u8).collect();
        let view = self.view(&bytes);
        self.accessors.push(json!({
            "bufferView": view,
            "componentType": UNSIGNED_BYTE,
            "count": values.len() / 4,
            "type": "VEC4",
        }));
        self.accessors.len() - 1
    }

    /// Weights, four to a corner, as normalized shorts each corner's adding up to one exactly.
    pub(super) fn weights(&mut self, values: &[f32]) -> usize {
        let shorts: Vec<u16> = values
            .chunks(4)
            .flat_map(|w| {
                let total: f32 = w.iter().sum::<f32>().max(1e-9);
                let mut q = [0, 1, 2, 3].map(|i| (w[i] / total * 65535.0).round() as i32);
                let heaviest = (0..4).max_by_key(|&i| q[i]).unwrap_or(0);
                q[heaviest] += 65535 - q.iter().sum::<i32>();
                q.map(|v| v as u16)
            })
            .collect();
        let accessor = self.shorts(&shorts, 4);
        self.accessors[accessor]["normalized"] = json!(true);
        accessor
    }

    /// Which corners make each face, three to a face.
    pub(super) fn indices(&mut self, values: &[u32]) -> usize {
        let wide = values.iter().any(|&v| v > u32::from(u16::MAX));
        let bytes: Vec<u8> = if wide {
            values.iter().flat_map(|v| v.to_le_bytes()).collect()
        } else {
            values.iter().flat_map(|&v| (v as u16).to_le_bytes()).collect()
        };
        let view = self.view(&bytes);
        self.views[view]["target"] = json!(34963);
        self.accessors.push(json!({
            "bufferView": view,
            "componentType": if wide { 5125 } else { UNSIGNED_SHORT },
            "count": values.len(),
            "type": "SCALAR",
        }));
        self.accessors.len() - 1
    }

    pub(super) fn shorts(&mut self, values: &[u16], width: usize) -> usize {
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        let view = self.view(&bytes);
        self.accessors.push(json!({
            "bufferView": view,
            "componentType": UNSIGNED_SHORT,
            "count": values.len() / width,
            "type": kind_of(width),
        }));
        self.accessors.len() - 1
    }
}

fn kind_of(width: usize) -> &'static str {
    match width {
        1 => "SCALAR",
        2 => "VEC2",
        3 => "VEC3",
        4 => "VEC4",
        _ => "MAT4",
    }
}

/// Model `m` as a `.glb` file's bytes.
pub fn write(m: &Model) -> Vec<u8> {
    let mut bin = Binary::default();
    let index: HashMap<&str, usize> = m
        .bones
        .iter()
        .enumerate()
        .map(|(i, b)| (b.name.as_str(), i))
        .collect();
    let parent = |b: &Bone| b.parent.as_deref().and_then(|p| index.get(p).copied());
    let mut nodes: Vec<Value> = m
        .bones
        .iter()
        .map(|b| {
            let base = parent(b).map_or([0.0; 3], |p| m.bones[p].at);
            json!({"name": b.name, "translation": ([0, 1, 2].map(|i| b.at[i] - base[i]))})
        })
        .collect();
    for (i, b) in m.bones.iter().enumerate() {
        if let Some(p) = parent(b) {
            let children = nodes[p]
                .as_object_mut()
                .expect("a node is an object")
                .entry("children")
                .or_insert_with(|| json!([]));
            children
                .as_array_mut()
                .expect("children are a list")
                .push(json!(i));
        }
    }
    let unbind: Vec<f32> = m
        .bones
        .iter()
        .flat_map(|b| {
            let mut mat = [0.0f32; 16];
            for i in 0..4 {
                mat[i * 5] = 1.0;
            }
            for i in 0..3 {
                mat[12 + i] = -(b.at[i] as f32);
            }
            mat
        })
        .collect();
    let unbind = bin.floats(&unbind, 16, false);
    let mut meshes = Vec::new();
    let mut scene: Vec<usize> = (0..m.bones.len())
        .filter(|&i| parent(&m.bones[i]).is_none())
        .collect();
    for whole in &m.parts {
        let (part, indices) = whole.shared();
        let part = &part;
        let mut attributes = json!({
            "POSITION": bin.floats(&part.positions, 3, true),
            "COLOR_0": bin.colors(&part.colors),
            "JOINTS_0": bin.joints(&part.joints),
            "WEIGHTS_0": bin.weights(&part.weights),
            "_PAINT": bin.shorts(&part.paints, 1),
        });
        if !part.wears.is_empty() {
            attributes["_WEAR"] = json!(bin.shorts(&part.wears, 1));
        }
        if !part.mail.is_empty() {
            attributes["_MAIL"] = json!(bin.floats(&part.mail, 1, false));
        }
        if !part.pattern_at.is_empty() {
            attributes["_PATTERN"] = json!(bin.floats(&part.pattern_at, 3, false));
        }
        if !part.glows.is_empty() {
            attributes["_GLOW"] = json!(bin.floats(&part.glows, 1, false));
        }
        if !part.flows.is_empty() {
            let (flow, tip) = halves(&part.flows);
            attributes["_FLOW"] = json!(bin.floats(&flow, 3, false));
            attributes["_FLOW_TIP"] = json!(bin.floats(&tip, 3, false));
        }
        // Only the targets that move the part, named in its extras.
        let moving: Vec<usize> = (0..part.targets.len())
            .filter(|&t| part.targets[t].iter().any(|v| v.abs() > 1e-6))
            .collect();
        let mut scales = Vec::new();
        let targets: Vec<Value> = moving
            .iter()
            .map(|&t| {
                let (accessor, scale) = bin.moves(&part.targets[t]);
                scales.push(scale);
                json!({"POSITION": accessor})
            })
            .collect();
        let mut mesh = json!({
            "name": part.name,
            "primitives": [{"attributes": attributes, "targets": targets, "indices": bin.indices(&indices)}],
            "extras": part.extras,
        });
        if !moving.is_empty() {
            mesh["weights"] = json!(vec![0.0; moving.len()]);
            mesh["extras"]["targetNames"] = json!(moving.iter().map(|&t| &m.targets[t]).collect::<Vec<_>>());
            mesh["extras"]["targetScales"] = json!(scales);
        }
        meshes.push(mesh);
        nodes.push(json!({"name": part.name, "mesh": meshes.len() - 1, "skin": 0}));
        if part.shown {
            scene.push(nodes.len() - 1);
        }
    }
    let mut animations = Vec::new();
    for clip in &m.clips {
        let input = bin.floats(&clip.times, 1, true);
        let (mut samplers, mut channels) = (Vec::new(), Vec::new());
        let mut channel = |output: usize, node: usize, path: &str| {
            samplers.push(json!({"input": input, "output": output, "interpolation": "LINEAR"}));
            channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": node, "path": path}}));
        };
        // A bone with no samples for a channel rests through the clip.
        for bone in 0..m.bones.len() {
            let flat = |v: &[[f32; 3]]| v.iter().flatten().copied().collect::<Vec<_>>();
            if !clip.translations[bone].is_empty() {
                channel(
                    bin.floats(&flat(&clip.translations[bone]), 3, false),
                    bone,
                    "translation",
                );
            }
            if !clip.rotations[bone].is_empty() {
                let turns: Vec<f32> = clip.rotations[bone].iter().flatten().copied().collect();
                channel(bin.floats(&turns, 4, false), bone, "rotation");
            }
            if !clip.scales[bone].is_empty() {
                channel(bin.floats(&flat(&clip.scales[bone]), 3, false), bone, "scale");
            }
        }
        animations.push(json!({"name": clip.name, "samplers": samplers, "channels": channels}));
    }
    let mut doc = json!({
        "asset": {"version": "2.0", "generator": "wanderdelve", "extras": {"targets": m.targets}},
        "scene": 0,
        "scenes": [{"nodes": scene}],
        "nodes": nodes,
        "meshes": meshes,
        "skins": [{"joints": (0..m.bones.len()).collect::<Vec<_>>(), "inverseBindMatrices": unbind}],
        "extras": m.extras,
    });
    if !animations.is_empty() {
        doc["animations"] = json!(animations);
    }
    doc["buffers"] = json!([{"byteLength": bin.bytes.len()}]);
    doc["bufferViews"] = json!(bin.views);
    doc["accessors"] = json!(bin.accessors);
    let mut text = serde_json::to_vec(&doc).expect("JSON writes");
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    while !bin.bytes.len().is_multiple_of(4) {
        bin.bytes.push(0);
    }
    let mut out = Vec::with_capacity(28 + text.len() + bin.bytes.len());
    out.extend(b"glTF");
    out.extend(2u32.to_le_bytes());
    out.extend(((12 + 8 + text.len() + 8 + bin.bytes.len()) as u32).to_le_bytes());
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(&text);
    out.extend((bin.bytes.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(&bin.bytes);
    out
}

pub(super) fn extras_of(raw: &gltf::json::Extras) -> anyhow::Result<Value> {
    Ok(match raw {
        Some(raw) => serde_json::from_str(raw.get())?,
        None => Value::Null,
    })
}

/// A file's skeleton: its skin's bones, each at its place in the body, and each bone's place in
/// the skeleton by its node.
pub(super) fn skeleton(doc: &gltf::Document) -> anyhow::Result<(Vec<Bone>, HashMap<usize, usize>)> {
    let skin = doc.skins().next().ok_or_else(|| anyhow!("it has no skin"))?;
    let joints: Vec<gltf::Node> = skin.joints().collect();
    let place: HashMap<usize, usize> = joints.iter().enumerate().map(|(i, n)| (n.index(), i)).collect();
    let mut parents = vec![None; joints.len()];
    for (i, n) in joints.iter().enumerate() {
        for c in n.children() {
            if let Some(&j) = place.get(&c.index()) {
                parents[j] = Some(i);
            }
        }
    }
    let mut bones: Vec<Bone> = Vec::with_capacity(joints.len());
    for (i, n) in joints.iter().enumerate() {
        let (t, _, _) = n.transform().decomposed();
        bones.push(Bone {
            name: n.name().unwrap_or_default().to_string(),
            parent: parents[i].map(|p| joints[p].name().unwrap_or_default().to_string()),
            at: t.map(f64::from),
        });
    }
    // Places against parents to places in the body, parents first however they're listed.
    let mut placed = vec![false; bones.len()];
    while placed.iter().any(|p| !p) {
        let before = placed.iter().filter(|p| **p).count();
        for i in 0..bones.len() {
            if placed[i] {
                continue;
            }
            match parents[i] {
                None => placed[i] = true,
                Some(p) if placed[p] => {
                    let base = bones[p].at;
                    bones[i].at = [0, 1, 2].map(|k| bones[i].at[k] + base[k]);
                    placed[i] = true;
                }
                Some(_) => {}
            }
        }
        if placed.iter().filter(|p| **p).count() == before {
            bail!("its skeleton loops");
        }
    }
    Ok((bones, place))
}

/// A file's clips, by bone of the skeleton `place` gives each node's place in, `n` bones long.
pub(super) fn clips(
    doc: &gltf::Document,
    blob: &[u8],
    place: &HashMap<usize, usize>,
    n: usize,
) -> Vec<Sampled> {
    let data = |b: gltf::Buffer| (b.index() == 0).then_some(blob);
    let mut clips = Vec::new();
    for anim in doc.animations() {
        let mut clip = Sampled {
            name: anim.name().unwrap_or_default().to_string(),
            translations: vec![Vec::new(); n],
            rotations: vec![Vec::new(); n],
            scales: vec![Vec::new(); n],
            ..Sampled::default()
        };
        for channel in anim.channels() {
            let Some(&bone) = place.get(&channel.target().node().index()) else {
                continue;
            };
            let reader = channel.reader(data);
            if clip.times.is_empty() {
                clip.times = reader.read_inputs().map(|i| i.collect()).unwrap_or_default();
            }
            use gltf::animation::util::ReadOutputs;
            match reader.read_outputs() {
                Some(ReadOutputs::Translations(t)) => clip.translations[bone] = t.collect(),
                Some(ReadOutputs::Rotations(r)) => clip.rotations[bone] = r.into_f32().collect(),
                Some(ReadOutputs::Scales(s)) => clip.scales[bone] = s.collect(),
                _ => {}
            }
        }
        clips.push(clip);
    }
    clips
}

/// The model a `.glb` file's bytes hold, as `write` writes them.
pub fn read(bytes: &[u8]) -> anyhow::Result<Model> {
    let file = gltf::Gltf::from_slice(bytes).context("reading the glTF")?;
    let blob = file
        .blob
        .as_deref()
        .ok_or_else(|| anyhow!("it has no binary chunk"))?;
    let data = |b: gltf::Buffer| (b.index() == 0).then_some(blob);
    let doc = &file.document;
    let (bones, place) = skeleton(doc)?;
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
    let targets: Vec<String> = match extras_of(&doc.as_json().asset.extras)?.get("targets") {
        Some(t) => serde_json::from_value(t.clone())?,
        None => Vec::new(),
    };
    let mut parts = Vec::new();
    for mesh in doc.meshes() {
        let mut extras = extras_of(mesh.extras())?;
        let own: Vec<String> = match extras.as_object_mut().and_then(|e| e.remove("targetNames")) {
            Some(names) => serde_json::from_value(names)?,
            None => Vec::new(),
        };
        let scales: Vec<f32> = match extras.as_object_mut().and_then(|e| e.remove("targetScales")) {
            Some(s) => serde_json::from_value(s)?,
            None => Vec::new(),
        };
        if extras.as_object().is_some_and(Map::is_empty) {
            extras = Value::Null;
        }
        let prim = mesh
            .primitives()
            .next()
            .ok_or_else(|| anyhow!("mesh {} is empty", mesh.index()))?;
        let reader = prim.reader(data);
        let custom = |name: &str| prim.get(&gltf::Semantic::Extras(name.into()));
        let shorts = |name: &str| -> anyhow::Result<Vec<u16>> {
            Ok(match custom(name) {
                Some(a) => gltf::accessor::Iter::<u16>::new(a, data)
                    .ok_or_else(|| anyhow!("unreadable _{name}"))?
                    .collect(),
                None => Vec::new(),
            })
        };
        let (paints, wears) = (shorts("PAINT")?, shorts("WEAR")?);
        let floats = |name: &str| -> anyhow::Result<Vec<f32>> {
            Ok(match custom(name) {
                Some(a) => gltf::accessor::Iter::<f32>::new(a, data)
                    .ok_or_else(|| anyhow!("unreadable _{name}"))?
                    .collect(),
                None => Vec::new(),
            })
        };
        let mail = floats("MAIL")?;
        let threes = |name: &str| -> anyhow::Result<Vec<f32>> {
            Ok(match custom(name) {
                Some(a) => gltf::accessor::Iter::<[f32; 3]>::new(a, data)
                    .ok_or_else(|| anyhow!("unreadable _{name}"))?
                    .flatten()
                    .collect(),
                None => Vec::new(),
            })
        };
        let pattern_at: Vec<f32> = match custom("PATTERN") {
            Some(a) => gltf::accessor::Iter::<[f32; 3]>::new(a, data)
                .ok_or_else(|| anyhow!("unreadable _PATTERN"))?
                .flatten()
                .collect(),
            None => Vec::new(),
        };
        let glows = floats("GLOW")?;
        let flows = joined(&threes("FLOW")?, &threes("FLOW_TIP")?);
        parts.push(Part {
            name: mesh.name().unwrap_or_default().to_string(),
            shown: shown.contains(&mesh.index()),
            extras,
            positions: reader.read_positions().into_iter().flatten().flatten().collect(),
            colors: reader
                .read_colors(0)
                .map(|c| c.into_rgb_f32().flatten().collect())
                .unwrap_or_default(),
            joints: reader
                .read_joints(0)
                .map(|j| j.into_u16().flatten().collect())
                .unwrap_or_default(),
            weights: reader
                .read_weights(0)
                .map(|w| w.into_f32().flatten().collect())
                .unwrap_or_default(),
            paints,
            wears,
            mail,
            pattern_at,
            glows,
            flows,
            targets: Vec::new(),
        });
        let part = parts.last_mut().expect("just pushed");
        let mut read: Vec<Vec<f32>> = Vec::new();
        for (target, scale) in prim.morph_targets().zip(&scales) {
            let a = target
                .positions()
                .ok_or_else(|| anyhow!("a target with no moves"))?;
            let moves =
                gltf::accessor::Iter::<[i16; 3]>::new(a, data).ok_or_else(|| anyhow!("unreadable target"))?;
            read.push(moves.flatten().map(|v| f32::from(v) / 32767.0 * scale).collect());
        }
        part.targets = vec![vec![0.0; part.positions.len()]; targets.len()];
        for (name, moves) in own.iter().zip(read) {
            let t = targets
                .iter()
                .position(|n| n == name)
                .ok_or_else(|| anyhow!("mesh {} has a target {name} the model doesn't", mesh.index()))?;
            part.targets[t] = moves;
        }
        if let Some(indices) = reader.read_indices() {
            let indices: Vec<u32> = indices.into_u32().collect();
            *part = part.spread(&indices);
        }
    }
    let clips = clips(doc, blob, &place, bones.len());
    Ok(Model {
        bones,
        targets,
        parts,
        clips,
        extras: extras_of(&doc.as_json().extras)?,
    })
}

/// Six numbers a corner split into its first three and its last three, as `_FLOW` and
/// `_FLOW_TIP` keep them.
pub(super) fn halves(flows: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let flow = flows.chunks(6).flat_map(|f| [f[0], f[1], f[2]]).collect();
    let tip = flows.chunks(6).flat_map(|f| [f[3], f[4], f[5]]).collect();
    (flow, tip)
}

/// `_FLOW` and `_FLOW_TIP` joined back into six numbers a corner; empty unless both are there.
pub(super) fn joined(flow: &[f32], tip: &[f32]) -> Vec<f32> {
    if flow.len() != tip.len() {
        return Vec::new();
    }
    flow.chunks(3)
        .zip(tip.chunks(3))
        .flat_map(|(a, b)| [a[0], a[1], a[2], b[0], b[1], b[2]])
        .collect()
}

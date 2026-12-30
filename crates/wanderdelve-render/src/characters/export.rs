//! A body written out as a glTF model: its plain look's parts, a morph target for each end of each
//! slider, and a variant of each part an option changes.
//!
//! - Everything is built steady: the same corners at every slider setting, wear and armor colors
//!   noted rather than put on.
//! - Each slider has two targets, `<slider>_lo` and `<slider>_hi`, its move from the middle to 0
//!   and to 1. Its joints' moves are in the model's extras, under `joints`, in the same order.
//! - Each option (`hair` `long`, `armor:chest` `plate`) is built on the plain look by itself. The
//!   parts it changes or adds are variants named `<part>|<key>=<value>`; the plain parts it
//!   changes or takes away are its `hides`. Options don't know about each other: a reader puts
//!   them on one after another, a later one winning.
//! - Options worn together that make what none makes alone, such as a habit cut over a robe, are
//!   an option of their own, their keys and values joined with `+`, after the options they're made
//!   of. It has only what they make together.
//! - An option that takes a limb away `cuts` its bone: a reader leaves out every face that bone or
//!   one below it moves most. A part a trapping puts on is `uncut`, and one built without the limb
//!   already lists it in its `without`. Options worn with one that `keeps` a part leave it whole
//!   where that one's limb is cut, as a robe's skirt still hangs where a leg's gone.
//! - A flesh's wear and whether it wears clothes go on as the file is read, so a flesh's variants
//!   are only the parts it reshapes. Its option has its `wear` and whether it's `bare`, its
//!   clothes the skin's colors.
//! - An option that carries a bone's corners in a hand, as a headless body carries its head,
//!   has a `carries` (`Carry`): a reader moves every corner that bone or one below it moves most
//!   into the hand, after putting the rest together.
//! - Clips are sampled from the plain look's rig 30 times a second. A bone a clip leaves where it
//!   rests has no channel for it; a bone only an option adds rests through every clip. Each
//!   clip's speed, and when it breathes, are in the model's extras under `clips`.
//! - The model's extras also hold its paints and wears, that the corners point into, and whether
//!   a creature on a frame names the clip it plays for each role (`roles`), and
//!   its paints' marks are the shader's to draw (`shaderMarks`): its paints' notes say which,
//!   besides the coloration's own.

use std::collections::{BTreeMap, HashMap};

use serde_json::{Map, Value, json};

use glam::{DMat4, DVec3};

use super::bodies::Bodies;
use super::body::{BodyMesh, Bone, body_mesh};
use super::clips::{Baked, Clip, Rig};
use super::frames;
use super::gltf::{Model, Part, Sampled};
use super::look::{self, Look};
use super::mesh::{Paint, Wear};
use super::rules::{HEIGHTS, slider};

/// The sliders, by their name in a look, each a morph target at either end.
pub const SLIDERS: [&str; 18] = [
    "build",
    "limbs",
    "shoulders",
    "waist",
    "hips",
    "jaw",
    "arms",
    "legs",
    "head",
    "faceLength",
    "chin",
    "eyeSize",
    "feet",
    "hornThickness",
    "snout",
    "brow",
    "bust",
    "rear",
];

/// What shapes a person's whole body, which a person's model has as sliders of the same name, so
/// what's worn isn't held again for each: the trappings `muscle` and `fat`, and being young.
pub const BODY_SHAPES: [&str; 3] = ["muscle", "fat", "young"];

/// An option: its key, its value, and what it sets in a look.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub key: String,
    pub value: String,
    pub patch: Value,
}

/// Every option a person's look has, each but its plain value.
pub fn choices() -> Vec<Choice> {
    let mut out = Vec::new();
    fn one(out: &mut Vec<Choice>, key: &str, values: &[&str], plain: &str) {
        for v in values.iter().filter(|v| **v != plain) {
            out.push(Choice {
                key: key.into(),
                value: (*v).into(),
                patch: json!({key: v}),
            });
        }
    }
    one(&mut out, "hair", &look::HAIR, "bald");
    one(&mut out, "beard", &look::BEARD, "none");
    one(&mut out, "expression", &look::EXPRESSIONS, "neutral");
    one(&mut out, "lips", &look::LIPS, "default");
    one(&mut out, "eyeStyle", &look::EYE_STYLES, "ring");
    // Both shape the mouth, so each pair is an option of its own, after either alone: a model
    // puts on its options in order, a later one winning.
    for e in look::EXPRESSIONS.iter().filter(|e| **e != "neutral") {
        for l in look::LIPS.iter().filter(|l| **l != "default") {
            out.push(Choice {
                key: "expression+lips".into(),
                value: format!("{e}+{l}"),
                patch: json!({"expression": e, "lips": l}),
            });
        }
    }
    one(&mut out, "ears", &look::EARS, "round");
    one(&mut out, "nose", &look::NOSE, "human");
    one(&mut out, "tusks", &look::TUSKS, "none");
    one(&mut out, "muzzle", &look::MUZZLE, "none");
    one(&mut out, "horns", &look::HORNS, "none");
    one(&mut out, "crest", &look::CREST, "none");
    one(&mut out, "tail", &look::TAIL, "none");
    one(&mut out, "wings", &look::WINGS, "none");
    one(&mut out, "flesh", &look::FLESH, "living");
    one(&mut out, "hands", &look::HANDS, "hands");
    one(&mut out, "lowerArms", &look::LOWER_ARMS, "none");
    one(&mut out, "lower", &look::LOWER, "legs");
    out.push(Choice {
        key: "headless".into(),
        value: "carried".into(),
        patch: json!({"headless": true}),
    });
    for (key, values) in [("face", &look::FACE[..]), ("jewelry", &look::JEWELRY[..])] {
        for v in values {
            out.push(Choice {
                key: key.into(),
                value: (*v).into(),
                patch: json!({key: [v]}),
            });
        }
    }
    out.extend(armor_choices(&["fine"]));
    out
}

/// Every armor piece in each of `styles`: its type for a fine one, else its type and style,
/// as `plate-tattered`.
pub fn armor_choices(styles: &[&str]) -> Vec<Choice> {
    let mut out = Vec::new();
    for slot in look::ARMOR_SLOTS {
        for kind in look::ARMOR_TYPES {
            for style in styles {
                let value = if *style == "fine" {
                    kind.to_string()
                } else {
                    format!("{kind}-{style}")
                };
                out.push(Choice {
                    key: format!("armor:{slot}"),
                    value,
                    patch: json!({"armor": {slot: {"type": kind, "style": style, "colors": ["#808080", "#404040"]}}}),
                });
            }
        }
    }
    out
}

/// A look's raw value with `patch`'s keys set over it.
fn patched(base: &Value, patch: &Value) -> Value {
    let mut out = base.clone();
    for (k, v) in patch.as_object().into_iter().flatten() {
        out[k] = v.clone();
    }
    out
}

/// The mesh of a raw look, built steady.
fn build(raw: &Value, bodies: &Bodies) -> BodyMesh {
    let mut look = Look::from_value(raw);
    look.steady = true;
    match frames::frame_of_look(&look, bodies) {
        Some(_) => frames::mesh(&look, bodies).expect("a frame builds"),
        None => body_mesh(&look, bodies),
    }
}

/// One part of a mesh, its corners gathered in order.
#[derive(Debug, Clone, PartialEq)]
struct Piece {
    positions: Vec<f32>,
    colors: Vec<f32>,
    joints: Vec<String>,
    weights: Vec<f32>,
    paints: Vec<(Paint, Value)>,
    wears: Vec<Option<Wear>>,
    mail: Vec<f32>,
    pattern_at: Vec<f32>,
    glows: Vec<f32>,
    flows: Vec<f32>,
}

fn pieces(m: &BodyMesh) -> BTreeMap<String, Piece> {
    let mut out: BTreeMap<String, Piece> = BTreeMap::new();
    for c in 0..m.parts.len() {
        let p = out
            .entry(m.part_names[m.parts[c] as usize].clone())
            .or_insert_with(|| Piece {
                positions: Vec::new(),
                colors: Vec::new(),
                joints: Vec::new(),
                weights: Vec::new(),
                paints: Vec::new(),
                wears: Vec::new(),
                mail: Vec::new(),
                pattern_at: Vec::new(),
                glows: Vec::new(),
                flows: Vec::new(),
            });
        p.positions.extend_from_slice(&m.positions[c * 3..c * 3 + 3]);
        p.colors.extend_from_slice(&m.colors[c * 3..c * 3 + 3]);
        for k in 0..4 {
            p.joints
                .push(m.bones[m.skin_index[c * 4 + k] as usize].name.clone());
        }
        p.weights.extend_from_slice(&m.skin_weight[c * 4..c * 4 + 4]);
        let paint = m.paints[c] as usize;
        let note = m.paint_notes.get(paint).cloned().unwrap_or(Value::Null);
        p.paints.push((m.paint_list[paint].clone(), note));
        if !m.pattern_at.is_empty() {
            p.pattern_at.extend_from_slice(&m.pattern_at[c * 3..c * 3 + 3]);
        }
        p.wears.push(match m.wears[c] {
            0 => None,
            w => Some(m.wear_list[w as usize - 1].clone()),
        });
        p.mail.push(m.mail[c]);
        if !m.glows.is_empty() {
            p.glows
                .push(f32::from(u8::from(m.glows.get(c).copied().unwrap_or(false))));
        }
        if !m.flows.is_empty() {
            p.flows.extend(m.flows.get(c).copied().unwrap_or([0.0; 6]));
        }
    }
    // A part with no glow or flow of its own keeps none.
    for p in out.values_mut() {
        if p.glows.iter().all(|&g| g == 0.0) {
            p.glows.clear();
        }
        if p.flows.chunks(6).all(|f| f[0] == 0.0) {
            p.flows.clear();
        }
    }
    out
}

/// The option of `halves` worn together, made of the options `single` has for them, unless one
/// isn't there or it's been tried.
fn combined(
    halves: &[(String, String)],
    single: &HashMap<(String, String), &Choice>,
    tried: &mut Vec<Vec<(String, String)>>,
) -> Option<Choice> {
    if tried.iter().any(|t| t == halves) {
        return None;
    }
    tried.push(halves.to_vec());
    let mut patch = json!({});
    for h in halves {
        merge(&mut patch, &single.get(h)?.patch);
    }
    let key: Vec<&str> = halves.iter().map(|h| h.0.as_str()).collect();
    let value: Vec<&str> = halves.iter().map(|h| h.1.as_str()).collect();
    Some(Choice {
        key: key.join("+"),
        value: value.join("+"),
        patch,
    })
}

/// `other`'s keys set over `patch`'s, lists joined and objects merged.
fn merge(patch: &mut Value, other: &Value) {
    for (k, v) in other.as_object().into_iter().flatten() {
        match (patch.get_mut(k), v) {
            (Some(Value::Array(a)), Value::Array(b)) => a.extend(b.iter().cloned()),
            (Some(Value::Object(a)), Value::Object(b)) => {
                a.extend(b.iter().map(|(k, v)| (k.clone(), v.clone())));
            }
            _ => {
                patch[k] = v.clone();
            }
        }
    }
}

/// `pieces` with the faces the bones `cut_for` gives each take away cut from them, those left with
/// none left out.
fn cut_from(
    pieces: &BTreeMap<String, Piece>,
    cut_for: &dyn Fn(&str) -> Vec<String>,
) -> BTreeMap<String, Piece> {
    let mut out = BTreeMap::new();
    for (name, p) in pieces {
        let cut = cut_for(name);
        if cut.is_empty() {
            out.insert(name.clone(), p.clone());
            continue;
        }
        let kept: Vec<usize> = (0..p.weights.len() / 12)
            .filter(|&f| {
                let heaviest = |k: usize| {
                    let c = f * 3 + k;
                    let most = (0..4)
                        .max_by(|&a, &b| p.weights[c * 4 + a].total_cmp(&p.weights[c * 4 + b]))
                        .unwrap_or(0);
                    p.joints[c * 4 + most].as_str()
                };
                !super::assemble::cut_face(&cut, heaviest)
            })
            .collect();
        if kept.is_empty() {
            continue;
        }
        let take = |v: &Vec<f32>, per: usize| -> Vec<f32> {
            if v.is_empty() {
                return Vec::new();
            }
            kept.iter()
                .flat_map(|&f| v[f * 3 * per..(f + 1) * 3 * per].iter().copied())
                .collect()
        };
        let corners = |f: usize| f * 3..(f + 1) * 3;
        out.insert(
            name.clone(),
            Piece {
                positions: take(&p.positions, 3),
                colors: take(&p.colors, 3),
                joints: kept
                    .iter()
                    .flat_map(|&f| p.joints[f * 12..(f + 1) * 12].iter().cloned())
                    .collect(),
                weights: take(&p.weights, 4),
                paints: kept
                    .iter()
                    .flat_map(|&f| p.paints[corners(f)].iter().cloned())
                    .collect(),
                wears: kept
                    .iter()
                    .flat_map(|&f| p.wears[corners(f)].iter().cloned())
                    .collect(),
                mail: take(&p.mail, 1),
                pattern_at: take(&p.pattern_at, 3),
                glows: take(&p.glows, 1),
                flows: take(&p.flows, 6),
            },
        );
    }
    out
}

/// The slider builds of a look: each of `sliders` at 0, then at 1, by target. `height` goes from
/// the least of HEIGHTS to the most, and its builds are kept as what scaling the plain build to
/// their height leaves out, put on the plain build: a reader scales the body to its height, then
/// puts on the height's moves.
fn ends(raw: &Value, build: &dyn Fn(&Value, bool) -> BodyMesh, sliders: &[&str]) -> Vec<BodyMesh> {
    let plain = sliders.contains(&"height").then(|| build(raw, false));
    let own = Look::from_value(raw).height;
    sliders
        .iter()
        .flat_map(|s| {
            [0.0, 1.0].map(|v| {
                if *s != "height" {
                    return build(&patched(raw, &json!({*s: v})), false);
                }
                let tall = HEIGHTS[0] + v * (HEIGHTS[1] - HEIGHTS[0]);
                let mut end = build(&patched(raw, &json!({"height": tall})), false);
                let plain = plain.as_ref().expect("built");
                let k = (tall / own) as f32;
                for (e, p) in end.positions.iter_mut().zip(&plain.positions) {
                    *e = *e - p * k + p;
                }
                for (e, p) in end.bones.iter_mut().zip(&plain.bones) {
                    e.at = [0, 1, 2].map(|i| e.at[i] - p.at[i] * f64::from(k) + p.at[i]);
                }
                end.scale = plain.scale;
                end
            })
        })
        .collect()
}

/// A person of a raw look, built steady on the new bodies: each region of the body a part of its
/// own, named for its region, so an armor piece replaces only its own; and, where `paints`, each
/// corner painted by the area its color comes from.
pub(super) fn person(raw: &Value, paints: bool) -> BodyMesh {
    person_as(raw, paints, true)
}

/// A person of a raw look as `person` has them, built steady or not.
pub(super) fn person_as(raw: &Value, paints: bool, steady: bool) -> BodyMesh {
    use super::toon::{REGIONS, person_paints, person_regions};
    let mut look = Look::from_value(raw);
    look.steady = steady;
    let (mut mesh, regions) = person_regions(&look);
    let mut names: Vec<String> = Vec::new();
    let parts: Vec<u16> = (0..mesh.parts.len())
        .map(|c| {
            let own = &mesh.part_names[mesh.parts[c] as usize];
            let name = if own == "body" {
                REGIONS[regions[c] as usize].to_string()
            } else {
                own.clone()
            };
            match names.iter().position(|n| *n == name) {
                Some(i) => i as u16,
                None => {
                    names.push(name);
                    (names.len() - 1) as u16
                }
            }
        })
        .collect();
    mesh.parts = parts;
    mesh.part_names = names;
    if paints {
        let (list, _) = person_paints(&look);
        let mut paint_list: Vec<Paint> = Vec::new();
        mesh.paints = list
            .into_iter()
            .map(|p| match paint_list.iter().position(|q| *q == p) {
                Some(i) => i as u16,
                None => {
                    paint_list.push(p);
                    (paint_list.len() - 1) as u16
                }
            })
            .collect();
        mesh.paint_list = paint_list;
    }
    mesh
}

/// A color as glTF has it: linear, not sRGB.
fn linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// A paint as the model's extras hold it, with what its note says besides.
pub fn paint_value((p, note): &(Paint, Value)) -> Value {
    let mut out = match p {
        Paint::Rgb(c) => json!({"rgb": c}),
        Paint::Area(a, tone) => json!({"area": a, "tone": tone}),
        Paint::Tinted(a, shares) => json!({"area": a, "tint": shares}),
    };
    for (k, v) in note.as_object().into_iter().flatten() {
        out[k] = v.clone();
    }
    out
}

/// A wear as the model's extras hold it.
pub fn wear_value(w: &Wear) -> Value {
    json!({
        "style": w.style,
        "seed": w.seed,
        "jitter": w.jitter,
        "holes": w.holes,
        "spikes": w.spikes,
        "only": w.only,
    })
}

/// What's gathered as the model's written: its bones, paints and wears, each by its place.
struct Gathered {
    bones: Vec<Bone>,
    bone_at: HashMap<String, usize>,
    /// Each bone's move at each target, from the first build that has it.
    joints: Vec<Vec<[f64; 3]>>,
    paints: Vec<(Paint, Value)>,
    wears: Vec<Wear>,
    /// The parts some slider build gave other corners, with the slider: it doesn't move them.
    uneven: Vec<String>,
    /// The sliders, by target pair.
    sliders: Vec<String>,
}

impl Gathered {
    /// Takes in the bones of `plain` and of its slider builds `ends`, any not yet seen.
    fn bones_of(&mut self, plain: &BodyMesh, ends: &[BodyMesh]) {
        for b in &plain.bones {
            if self.bone_at.contains_key(&b.name) {
                continue;
            }
            self.bone_at.insert(b.name.clone(), self.bones.len());
            self.bones.push(b.clone());
            let moves = ends
                .iter()
                .map(|m| {
                    m.bones
                        .iter()
                        .find(|e| e.name == b.name)
                        .map_or([0.0; 3], |e| [0, 1, 2].map(|k| e.at[k] - b.at[k]))
                })
                .collect();
            self.joints.push(moves);
        }
    }

    fn paint(&mut self, p: &(Paint, Value)) -> u16 {
        match self.paints.iter().position(|x| x == p) {
            Some(i) => i as u16,
            None => {
                self.paints.push(p.clone());
                (self.paints.len() - 1) as u16
            }
        }
    }

    fn wear(&mut self, w: &Option<Wear>) -> u16 {
        let Some(w) = w else { return 0 };
        match self.wears.iter().position(|x| x == w) {
            Some(i) => i as u16 + 1,
            None => {
                self.wears.push(w.clone());
                self.wears.len() as u16
            }
        }
    }

    /// A part as the file holds it: `piece`, with its moves at each end of each slider where the
    /// slider builds have the part with the same corners.
    fn part(
        &mut self,
        name: String,
        shown: bool,
        extras: Value,
        piece: &Piece,
        ends: &[BTreeMap<String, Piece>],
        part: &str,
    ) -> Part {
        let mut targets = Vec::new();
        for (t, e) in ends.iter().enumerate() {
            match e.get(part) {
                Some(p) if p.positions.len() == piece.positions.len() => {
                    targets.push(
                        p.positions
                            .iter()
                            .zip(&piece.positions)
                            .map(|(a, b)| a - b)
                            .collect(),
                    );
                }
                _ => {
                    let what = format!("{name} {}", self.sliders[t / 2]);
                    if !self.uneven.contains(&what) {
                        self.uneven.push(what);
                    }
                    targets.push(vec![0.0; piece.positions.len()]);
                }
            }
        }
        Part {
            name,
            shown,
            extras,
            positions: piece.positions.clone(),
            colors: piece.colors.iter().copied().map(linear).collect(),
            joints: piece.joints.iter().map(|j| self.bone_at[j] as u16).collect(),
            weights: piece.weights.clone(),
            paints: piece.paints.iter().map(|p| self.paint(p)).collect(),
            wears: piece.wears.iter().map(|w| self.wear(w)).collect(),
            mail: piece.mail.clone(),
            pattern_at: piece.pattern_at.clone(),
            glows: piece.glows.clone(),
            flows: piece.flows.clone(),
            targets,
        }
    }
}

/// How often clips are sampled, a second.
pub const FPS: f64 = 30.0;

/// `clip` sampled from `rig` at FPS, for `bones` (the rig's first, in its order): each bone's
/// place, turn and size against its parent's, left out where it rests throughout.
pub fn sample(rig: &Rig, clip: &Clip, bones: &[Bone]) -> Sampled {
    // A clip a hair over a whole number of frames long ends on its last frame, not on another at
    // the same time.
    let frames = (clip.duration * FPS - 1e-3).ceil().max(1.0) as usize;
    let times: Vec<f32> = (0..=frames)
        .map(|f| (f as f64 / FPS).min(clip.duration) as f32)
        .collect();
    let n = rig.bones.len();
    let at = |i: usize| DVec3::from(rig.bones[i].at);
    let parent = |i: usize| {
        rig.bones[i]
            .parent
            .as_deref()
            .and_then(|p| rig.bones.iter().position(|b| b.name == p))
    };
    let rest = |i: usize| parent(i).map_or(at(i), |p| at(i) - at(p));
    let (mut tr, mut ro, mut sc) = (vec![Vec::new(); n], vec![Vec::new(); n], vec![Vec::new(); n]);
    for &t in &times {
        // Just short of the end, so a looping clip's last sample isn't its first again.
        let skin = rig.pose(Some(clip), f64::from(t).min(clip.duration - 1e-6));
        let world: Vec<DMat4> = (0..n)
            .map(|i| DMat4::from_cols_array(&skin[i].map(f64::from)) * DMat4::from_translation(at(i)))
            .collect();
        for i in 0..n {
            let local = parent(i).map_or(world[i], |p| world[p].inverse() * world[i]);
            let (s, r, t) = local.to_scale_rotation_translation();
            tr[i].push(t.as_vec3().to_array());
            ro[i].push(r.as_quat().to_array());
            sc[i].push(s.as_vec3().to_array());
        }
    }
    let still = |v: &[[f32; 3]], to: [f32; 3]| v.iter().all(|x| (0..3).all(|k| (x[k] - to[k]).abs() < 1e-5));
    for i in 0..n {
        if still(&tr[i], rest(i).as_vec3().to_array()) {
            tr[i].clear();
        }
        if ro[i].iter().all(|q| (q[3].abs() - 1.0).abs() < 1e-6) {
            ro[i].clear();
        }
        if still(&sc[i], [1.0; 3]) {
            sc[i].clear();
        }
    }
    let extra = bones.len().saturating_sub(n);
    tr.extend(vec![Vec::new(); extra]);
    ro.extend(vec![Vec::new(); extra]);
    sc.extend(vec![Vec::new(); extra]);
    Sampled {
        name: clip.name.clone(),
        times,
        translations: tr,
        rotations: ro,
        scales: sc,
    }
}

/// The clips of a raw look's mesh: a creature frame's own, or every baked and hand-posed clip
/// made for a person's rig.
fn clips_of(raw: &Value, mesh: &BodyMesh, bodies: &Bodies, baked: Option<&Baked>) -> (Rig, Vec<Clip>) {
    let look = Look::from_value(raw);
    if frames::frame_of_look(&look, bodies).is_some() {
        let rig = frames::rig_of(mesh);
        let clips = frames::clip_names(&look, bodies)
            .iter()
            .filter_map(|n| frames::clip(&look, bodies, &rig, n))
            .collect();
        return (rig, clips);
    }
    let rig = Rig::new(&mesh.bones, &look);
    let mut names: Vec<String> = super::posed::POSED.iter().map(|n| n.to_string()).collect();
    names.extend(baked.into_iter().flat_map(|b| b.clips.keys().cloned()));
    names.sort();
    names.dedup();
    let clips = match baked {
        Some(b) => names.iter().filter_map(|n| rig.clip(b, n)).collect(),
        None => Vec::new(),
    };
    (rig, clips)
}

/// Body `body` as a model, with variants for `choices` and the clips `baked` holds or its frame
/// poses.
pub fn export(body: &str, bodies: &Bodies, choices: &[Choice], baked: Option<&Baked>) -> Model {
    let plain_raw = json!({"body": body, "hair": "bald"});
    let made = |raw: &Value, _: bool| build(raw, bodies);
    let clips = |mesh: &BodyMesh| clips_of(&plain_raw, mesh, bodies, baked);
    let mut model = export_with(
        body,
        &plain_raw,
        &made,
        choices,
        &clips,
        How {
            sliders: &SLIDERS,
            shader_marks: frames::rebuilt(body, bodies),
            by_paint: false,
            dressed_dead: false,
            covering: None,
            cuts: None,
            carries: None,
            together: &[],
        },
    );
    // Its look is a preset of its model's.
    if let Some(p) = super::source::preset(body, bodies) {
        model.extras["presets"] = json!({body: p});
    }
    // A creature on a frame names the clip it plays for each role.
    let look = Look::from_value(&plain_raw);
    if frames::frame_of_look(&look, bodies).is_some() {
        let roles: Map<String, Value> = frames::roles(&look, bodies)
            .into_iter()
            .filter_map(|(role, clip)| Some((role.to_string(), json!(clip?))))
            .collect();
        model.extras["roles"] = Value::Object(roles);
    }
    model
}

/// A creature on a person's skeleton as a model, `mesh` as its look `look` builds it, with no
/// sliders or variants, and the person clips `baked` holds, the rig held upright as the game holds
/// it.
pub fn export_built(body: &str, look: &Look, mesh: BodyMesh, baked: Option<&Baked>) -> Model {
    let plain_raw = json!({"body": body, "height": look.height});
    let made = move |_: &Value, _: bool| mesh.clone();
    let clips = |m: &BodyMesh| {
        let mut rig = Rig::new(&m.bones, look);
        let clips = match baked {
            Some(b) => {
                rig = rig.upright(b);
                let mut names: Vec<&String> = b.clips.keys().collect();
                names.sort();
                names.iter().filter_map(|n| rig.clip(b, n)).collect()
            }
            None => Vec::new(),
        };
        (rig, clips)
    };
    let how = How {
        sliders: &[],
        shader_marks: false,
        by_paint: false,
        dressed_dead: false,
        covering: None,
        cuts: None,
        carries: None,
        together: &[],
    };
    export_with(body, &plain_raw, &made, &[], &clips, how)
}

/// A person of body type `body_type` (`male`, `andro` or `female`, as looks name them) on the new
/// bodies as a model: a part for each region of the body, variants for `choices`, and the
/// person clips `baked` holds with those posed by hand, the rig held upright as the game holds it.
pub fn export_person(body_type: &str, choices: &[Choice], baked: Option<&Baked>) -> Model {
    export_person_with(body_type, choices, &[], baked)
}

/// A person as `export_person` makes them, with options for what's worn together in `together`
/// that the options alone don't make.
pub fn export_person_with(
    body_type: &str,
    choices: &[Choice],
    together: &[Vec<(String, String)>],
    baked: Option<&Baked>,
) -> Model {
    let mut sliders = SLIDERS.to_vec();
    sliders.extend(BODY_SHAPES);
    sliders.push("height");
    export_person_on(body_type, choices, together, &sliders, baked)
}

/// A person as `export_person_with` makes them, with only `sliders`.
pub(super) fn export_person_on(
    body_type: &str,
    choices: &[Choice],
    together: &[Vec<(String, String)>],
    sliders: &[&str],
    baked: Option<&Baked>,
) -> Model {
    // Its body shapes are its sliders, so a trapping that shapes the body changes only what else
    // it puts on.
    let plain_raw =
        json!({"body": "humanoid", "bodyType": body_type, "hair": "bald", "muscle": 0.0, "fat": 0.0});
    let clips = |mesh: &BodyMesh| {
        let look = Look::from_value(&plain_raw);
        let mut rig = Rig::new(&mesh.bones, &look);
        let clips = match baked {
            Some(b) => {
                rig = rig.upright(b);
                let mut names: Vec<&str> = b.clips.keys().map(String::as_str).collect();
                names.extend(super::posed::POSED);
                names.sort();
                names.dedup();
                names.iter().filter_map(|n| rig.clip(b, n)).collect()
            }
            None => Vec::new(),
        };
        (rig, clips)
    };
    // Its height is a slider of its own, as a person's builder doesn't scale evenly with height.
    // Its skin's marks are the shader's, laid over it by its coloration as it's read.
    let how = How {
        sliders,
        shader_marks: true,
        by_paint: true,
        dressed_dead: true,
        covering: Some(("armor:head", &["hair", "jewelry"])),
        cuts: Some(&|raw: &Value| super::toon::cut_bones(&Look::from_value(raw))),
        carries: Some(&|raw: &Value| {
            let look = Look::from_value(raw);
            let carry = super::toon::undead::carry_of(&super::toon::shape_of(&look));
            look.headless.then(|| carry.to_value())
        }),
        together,
    };
    let mut model = export_with("humanoid", &plain_raw, &person, choices, &clips, how);
    model.extras["person"] = json!(body_type);
    model
}

/// The bones a raw look cuts away.
type Cuts = dyn Fn(&Value) -> Vec<String>;

/// What a raw look carries in a hand, as a model keeps it (`Carry`), if anything.
type Carries = dyn Fn(&Value) -> Option<Value>;

/// What an option put on: the options it's made of, by key and value, the parts it took away and
/// those it put in their place.
/// What an option put on and took away, by the options it's made of, and the parts it keeps
/// whole where its own limb's cut, with that limb's bones.
type PutOn = (
    Vec<(String, String)>,
    Vec<String>,
    BTreeMap<String, Piece>,
    Vec<(String, Vec<String>)>,
);

/// How a kind of body is written as a model.
struct How<'a> {
    /// Its sliders, each a target at either end.
    sliders: &'a [&'a str],
    /// Whether its paints' marks are the shader's.
    shader_marks: bool,
    /// Whether an option changes a part only where it paints it otherwise, not where it's
    /// merely shown in another color.
    by_paint: bool,
    /// Whether its dead keep their clothes, torn by the clothes' own wear, their flesh wearing
    /// nothing over every face, as a person's builder dresses them.
    dressed_dead: bool,
    /// The options of one key that can cover others' parts, and the keys of those they can
    /// cover: a helm, over hair and a crown.
    covering: Option<(&'a str, &'a [&'a str])>,
    /// The bones a raw look takes away, each with all below it, such as a limb given up.
    cuts: Option<&'a Cuts>,
    /// What a raw look carries in a hand, such as a headless body's head.
    carries: Option<&'a Carries>,
    /// Options worn together, by key and value, each set as some look wears them.
    together: &'a [Vec<(String, String)>],
}

/// A model of the look `plain_raw`, as `build` makes it (with its paints by area where asked),
/// with variants for `choices`, targets for `how`'s sliders, and the clips `clips` makes for its
/// plain mesh.
fn export_with(
    body: &str,
    plain_raw: &Value,
    build: &dyn Fn(&Value, bool) -> BodyMesh,
    choices: &[Choice],
    clips: &dyn Fn(&BodyMesh) -> (Rig, Vec<Clip>),
    how: How,
) -> Model {
    let How {
        sliders,
        shader_marks,
        by_paint,
        dressed_dead,
        covering,
        cuts,
        carries,
        together,
    } = how;
    let plain_raw = plain_raw.clone();
    let plain = build(&plain_raw, true);
    let plain_ends = ends(&plain_raw, build, sliders);
    let mut g = Gathered {
        bones: Vec::new(),
        bone_at: HashMap::new(),
        joints: Vec::new(),
        paints: Vec::new(),
        wears: Vec::new(),
        uneven: Vec::new(),
        sliders: sliders.iter().map(|s| s.to_string()).collect(),
    };
    g.bones_of(&plain, &plain_ends);
    let plain_pieces = pieces(&plain);
    let plain_end_pieces: Vec<_> = plain_ends.iter().map(pieces).collect();
    let mut parts = Vec::new();
    for (name, piece) in &plain_pieces {
        let part = g.part(name.clone(), true, Value::Null, piece, &plain_end_pieces, name);
        parts.push(part);
    }
    let mut options = Vec::new();
    // The parts each option that can be covered adds, by itself.
    let coverable: Vec<(&Choice, Vec<String>)> = match covering {
        Some((_, under)) => choices
            .iter()
            .filter(|o| under.contains(&o.key.as_str()))
            .map(|o| {
                let alone = pieces(&build(&patched(&plain_raw, &o.patch), false));
                (
                    o,
                    alone
                        .into_keys()
                        .filter(|n| !plain_pieces.contains_key(n))
                        .collect(),
                )
            })
            .collect(),
        None => Vec::new(),
    };
    // Whether a part stays whole where a limb's cut: what a trapping puts on, a part of its own.
    let whole =
        |name: &str| cuts.is_some() && !plain_pieces.contains_key(name) && !name.starts_with("armor:");
    // Options worn together that make what neither makes alone, such as a habit cut over a robe,
    // are options of their own, keyed and valued by theirs joined with `+`. Each is held to what
    // the options it's made of put on in turn, so it has only what they make together. Every
    // pair worn together in `together` is tried, then every three of one where two of its pairs
    // made something.
    let single: HashMap<(String, String), &Choice> = choices
        .iter()
        .map(|c| ((c.key.clone(), c.value.clone()), c))
        .collect();
    let mut queue: std::collections::VecDeque<Choice> = choices.iter().cloned().collect();
    let mut tried: Vec<Vec<(String, String)>> = Vec::new();
    for group in together {
        for (i, x) in group.iter().enumerate() {
            for y in &group[i + 1..] {
                let mut halves = vec![x.clone(), y.clone()];
                halves.sort();
                if let Some(c) = combined(&halves, &single, &mut tried) {
                    queue.push_back(c);
                }
            }
        }
    }
    // What each option put on and took away, in the model's order, by the options it's made of.
    let mut done: Vec<PutOn> = Vec::new();
    let mut threes = false;
    loop {
        let Some(choice) = queue.pop_front() else {
            if threes {
                break;
            }
            threes = true;
            let made: Vec<&Vec<(String, String)>> =
                done.iter().filter(|d| d.0.len() == 2).map(|d| &d.0).collect();
            for (i, p) in made.iter().enumerate() {
                for q in &made[i + 1..] {
                    let mut halves: Vec<(String, String)> = p.iter().chain(q.iter()).cloned().collect();
                    halves.sort();
                    halves.dedup();
                    let worn = together.iter().any(|g| halves.iter().all(|h| g.contains(h)));
                    if halves.len() == 3
                        && worn
                        && let Some(c) = combined(&halves, &single, &mut tried)
                    {
                        queue.push_back(c);
                    }
                }
            }
            continue;
        };
        let choice = &choice;
        let raw = patched(&plain_raw, &choice.patch);
        let with = build(&raw, true);
        let with_pieces = pieces(&with);
        let flesh = choice.key == "flesh";
        let halves: Vec<(String, String)> = choice
            .key
            .split('+')
            .zip(choice.value.split('+'))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let mut base = plain_pieces.clone();
        // The parts the options it's made of leave whole where their own limb's cut.
        let mut kept_by: Vec<(String, Vec<String>)> = Vec::new();
        if halves.len() > 1 {
            for (of, hides, changed, keeps) in &done {
                if of.iter().all(|h| halves.contains(h)) {
                    for h in hides {
                        base.remove(h);
                    }
                    base.extend(changed.iter().map(|(k, v)| (k.clone(), v.clone())));
                    kept_by.extend(keeps.iter().cloned());
                }
            }
        }
        // What it cuts away is cut from the parts it's held to.
        let own_cut = cuts.map(|c| c(&raw)).unwrap_or_default();
        let cut = super::assemble::cut_below(&plain.bones, &own_cut);
        // What it's held to before the cut, only where something's cut.
        let uncut_base = (!cut.is_empty()).then(|| base.clone());
        if !cut.is_empty() {
            let cut_for = |name: &str| -> Vec<String> {
                if whole(name) {
                    return Vec::new();
                }
                let left: Vec<String> = own_cut
                    .iter()
                    .filter(|c| !kept_by.iter().any(|(k, b)| k == name && b.contains(c)))
                    .cloned()
                    .collect();
                super::assemble::cut_below(&plain.bones, &left)
            };
            base = cut_from(&base, &cut_for);
        }
        let same = |a: Option<&Piece>, b: Option<&Piece>| match (a, b) {
            // A person's parts are told apart by their paints, not the colors they're shown in.
            (Some(a), Some(b)) if by_paint => {
                (&a.positions, &a.joints, &a.weights, &a.paints, &a.wears, &a.mail)
                    == (&b.positions, &b.joints, &b.weights, &b.paints, &b.wears, &b.mail)
            }
            (Some(a), Some(b)) if flesh => {
                (&a.positions, &a.joints, &a.weights, &a.mail)
                    == (&b.positions, &b.joints, &b.weights, &b.mail)
            }
            (a, b) => a == b,
        };
        let differs = |name: &String| !same(base.get(name), with_pieces.get(name));
        // A part worn together with a limb given up that's built whole, as a robe's skirt still
        // hangs where a leg's gone, is kept whole rather than held again.
        let keeps: Vec<String> = if halves.len() > 1 && !cut.is_empty() {
            with_pieces
                .keys()
                .filter(|name| {
                    differs(name)
                        && uncut_base
                            .as_ref()
                            .is_some_and(|u| same(u.get(*name), with_pieces.get(*name)))
                })
                .cloned()
                .collect()
        } else {
            Vec::new()
        };
        let changed: Vec<&String> = with_pieces
            .keys()
            .filter(|name| differs(name) && !keeps.contains(name))
            .collect();
        let hides: Vec<&String> = base
            .keys()
            .filter(|name| differs(name) && !keeps.contains(name))
            .collect();
        let nothing = changed.is_empty() && hides.is_empty() && keeps.is_empty() && !flesh;
        if halves.len() == 1 || !nothing {
            done.push((
                halves.clone(),
                hides.iter().map(|h| (*h).clone()).collect(),
                changed
                    .iter()
                    .map(|n| ((*n).clone(), with_pieces[*n].clone()))
                    .collect(),
                keeps.iter().map(|k| (k.clone(), own_cut.clone())).collect(),
            ));
        }
        // An option of its own is kept though it changes nothing, so a reader knows the model
        // draws it, as plain; worn together, one that makes nothing new isn't.
        if nothing && halves.len() > 1 {
            continue;
        }
        let with_ends = if changed.is_empty() {
            Vec::new()
        } else {
            ends(&raw, build, sliders)
        };
        if !changed.is_empty() {
            g.bones_of(&with, &with_ends);
        }
        let with_end_pieces: Vec<_> = with_ends.iter().map(pieces).collect();
        let mut names = Vec::new();
        for name in changed {
            let variant = format!("{name}|{}={}", choice.key, choice.value);
            let mut extras = json!({"option": choice.key, "value": choice.value});
            // What a trapping puts on is a part of its own, and stays whole where a limb's cut.
            if choice.key.contains("trappings") && whole(name) {
                extras["uncut"] = json!(true);
            } else if let Some(c) = cuts {
                // Built with a limb cut away already, it isn't cut for it again.
                let already = c(&raw);
                if !already.is_empty() {
                    extras["without"] = json!(already);
                }
            }
            let part = g.part(
                variant.clone(),
                false,
                extras,
                &with_pieces[name],
                &with_end_pieces,
                name,
            );
            parts.push(part);
            names.push(variant);
        }
        let mut option = json!({"key": choice.key, "value": choice.value, "parts": names, "hides": hides});
        if !keeps.is_empty() {
            option["keeps"] = json!(keeps);
        }
        if let Some(c) = cuts {
            let named = c(&raw);
            if !named.is_empty() {
                option["cuts"] = json!(named);
            }
        }
        if let Some(carry) = carries.and_then(|c| c(&raw)) {
            option["carries"] = carry;
        }
        // The parts others add that it takes away, worn together.
        if covering.is_some_and(|(key, _)| key == choice.key) {
            let mut covers: Vec<String> = Vec::new();
            for (other, adds) in &coverable {
                let both = pieces(&build(&patched(&raw, &other.patch), false));
                for name in adds.iter().filter(|n| !both.contains_key(*n)) {
                    if !covers.contains(name) {
                        covers.push(name.clone());
                    }
                }
            }
            covers.sort();
            option["covers"] = json!(covers);
        }
        if flesh {
            let flesh = choice.value.as_str();
            let dead = dressed_dead && super::toon::undead::DEAD.contains(&flesh);
            let wears: Vec<Value> = with.wear_list.iter().map(wear_value).collect();
            option["wear"] = match wears.first() {
                Some(w) if !dead => w.clone(),
                _ => Value::Null,
            };
            option["bare"] = json!(super::body::UNCLOTHED.contains(&flesh) && !dead);
        }
        options.push(option);
    }
    let targets: Vec<String> = sliders
        .iter()
        .flat_map(|s| [format!("{s}_lo"), format!("{s}_hi")])
        .collect();
    let mut joints = Map::new();
    for (t, name) in targets.iter().enumerate() {
        let moves: Vec<[f64; 3]> = g.joints.iter().map(|m| m[t]).collect();
        joints.insert(name.clone(), json!(moves));
    }
    let (rig, clips) = clips(&plain);
    let sampled = clips.iter().map(|c| sample(&rig, c, &g.bones)).collect();
    let mut clip_notes = Map::new();
    for c in &clips {
        clip_notes.insert(c.name.clone(), json!({"speed": c.speed, "breath": c.breath}));
    }
    Model {
        bones: g.bones,
        targets,
        parts,
        clips: sampled,
        extras: json!({
            "body": body,
            "height": Look::from_value(&plain_raw).height,
            "sliders": sliders
                .iter()
                .map(|s| (s.to_string(), json!(slider(&Look::from_value(&plain_raw), s))))
                .collect::<Map<String, Value>>(),
            "scale": plain.scale,
            "scaleMoves": plain_ends.iter().map(|e| e.scale - plain.scale).collect::<Vec<_>>(),
            "glow": plain.glow,
            "shaderMarks": shader_marks,
            "painter": plain.frame_painting.as_ref().map(|(groups, unit)| json!({"groups": groups, "unit": unit})),
            "paints": g.paints.iter().map(paint_value).collect::<Vec<_>>(),
            "wears": g.wears.iter().map(wear_value).collect::<Vec<_>>(),
            "options": options,
            "joints": joints,
            "clips": clip_notes,
            "uneven": g.uneven,
        }),
    }
}

/// Where an item rides, as the model's extras hold it.
fn place_value(p: &super::weapons::Place) -> Value {
    json!({"bone": p.bone, "at": p.at, "turn": p.turn})
}

/// Item `kind` in `style` as a model: one part on one bone, `weapon`, at its grip, its steel,
/// wood, metal and paint painted by area. Its extras hold where a plain look carries it, in hand
/// and put away, in the main hand and, for an off-hand item, in the off hand.
pub fn export_weapon(kind: &str, style: &str) -> Option<Model> {
    let areas = ["steel", "wood", "metal", "paint"].map(Paint::area);
    let mesh = super::weapons::painted_weapon(kind, areas, style, true)?;
    let plain = Look::default();
    let defaults: HashMap<&str, [f64; 3]> = ["steel", "wood", "metal", "paint"]
        .into_iter()
        .zip(super::weapons::weapon_mesh_colors(&plain))
        .collect();
    let mut g = Gathered {
        bones: vec![Bone {
            name: "weapon".into(),
            parent: None,
            at: [0.0; 3],
        }],
        bone_at: HashMap::from([("weapon".to_string(), 0)]),
        joints: Vec::new(),
        paints: Vec::new(),
        wears: Vec::new(),
        uneven: Vec::new(),
        sliders: Vec::new(),
    };
    let corners = mesh.positions.len() / 3;
    let colors: Vec<f32> = (0..corners)
        .flat_map(|c| {
            let rgb = match &mesh.paint_list[mesh.paints[c] as usize] {
                Paint::Rgb(rgb) => *rgb,
                Paint::Area(a, tone) => defaults.get(a.as_str()).map_or([0.5; 3], |d| d.map(|v| v * tone)),
                Paint::Tinted(a, shares) => {
                    let d = defaults.get(a.as_str()).copied().unwrap_or([0.5; 3]);
                    [0, 1, 2].map(|i| d[i] * shares[i])
                }
            };
            rgb.map(|v| linear(v.min(1.0) as f32))
        })
        .collect();
    let paints: Vec<u16> = (0..corners)
        .map(|c| g.paint(&(mesh.paint_list[mesh.paints[c] as usize].clone(), Value::Null)))
        .collect();
    let wears: Vec<u16> = (0..corners)
        .map(|c| match mesh.wears[c] {
            0 => 0,
            w => g.wear(&Some(mesh.wear_list[w as usize - 1].clone())),
        })
        .collect();
    let part = Part {
        name: kind.into(),
        shown: true,
        extras: Value::Null,
        positions: mesh.positions.iter().map(|&v| v as f32).collect(),
        colors,
        joints: (0..corners).flat_map(|_| [0, 0, 0, 0]).collect(),
        weights: (0..corners).flat_map(|_| [1.0, 0.0, 0.0, 0.0]).collect(),
        paints,
        wears,
        mail: mesh.marks.iter().map(|&v| v as f32).collect(),
        pattern_at: Vec::new(),
        glows: Vec::new(),
        flows: Vec::new(),
        targets: Vec::new(),
    };
    let mut places = Map::new();
    for (hand, raw) in [
        ("main", json!({"weapon": kind, "offhand": "none"})),
        ("off", json!({"weapon": "none", "offhand": kind})),
    ] {
        if hand == "off" && !look::OFFHANDS.contains(&kind) {
            continue;
        }
        if let Some(item) = super::weapons::items(&Look::from_value(&raw)).first() {
            places.insert(
                hand.into(),
                json!({"inHand": place_value(&item.in_hand), "away": place_value(&item.away)}),
            );
        }
    }
    Some(Model {
        bones: g.bones,
        targets: Vec::new(),
        parts: vec![part],
        clips: Vec::new(),
        extras: json!({
            "kind": kind,
            "style": style,
            "paints": g.paints.iter().map(paint_value).collect::<Vec<_>>(),
            "wears": g.wears.iter().map(wear_value).collect::<Vec<_>>(),
            "places": places,
        }),
    })
}

/// Writes every model into folder `out`, a package's `assets` folder, giving back the model
/// files written. Each is a `.glb` with a `.json` beside it naming it, as package assets are:
/// - `models/humanoid`, the person every body on the humanoid skeleton is a look of, with
///   variants for `choices`;
/// - `models/<body>` for each other body, a creature on a frame of its own;
/// - `weapons/<kind>-<style>` for each weapon and off-hand item in each style.
pub fn write_all(
    bodies: &Bodies,
    baked: Option<&Baked>,
    choices: &[Choice],
    out: &std::path::Path,
) -> anyhow::Result<Vec<std::path::PathBuf>> {
    use anyhow::Context;
    for kind in ["models", "weapons"] {
        std::fs::create_dir_all(out.join(kind))?;
    }
    let mut written = Vec::new();
    let mut put = |kind: &str, id: &str, name: &str, model: &Model| -> anyhow::Result<()> {
        let path = out.join(kind).join(format!("{id}.glb"));
        std::fs::write(&path, super::gltf::write(model))
            .with_context(|| format!("writing {}", path.display()))?;
        let meta = serde_json::to_string_pretty(&json!({"name": name, "file": format!("{id}.glb")}))?;
        std::fs::write(out.join(kind).join(format!("{id}.json")), meta + "\n")?;
        written.push(path);
        Ok(())
    };
    put(
        "models",
        "humanoid",
        "Person",
        &export("humanoid", bodies, choices, baked),
    )?;
    for (name, body) in bodies.iter() {
        if body.skeleton != "humanoid" {
            put("models", name, name, &export(name, bodies, &[], baked))?;
        }
    }
    let mut kinds: Vec<&str> = look::WEAPONS.iter().chain(&look::OFFHANDS).copied().collect();
    kinds.sort();
    kinds.dedup();
    for kind in kinds {
        for style in look::WEAPON_STYLES {
            if let Some(model) = export_weapon(kind, style) {
                let id = format!("{kind}-{style}");
                put("weapons", &id, &format!("{style} {kind}"), &model)?;
            }
        }
    }
    Ok(written)
}

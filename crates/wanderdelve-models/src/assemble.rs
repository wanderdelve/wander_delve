//! A person or creature put together from the glTF model `export` writes, for a look: the plain
//! parts with the variants of the options it picks, moved by its sliders, sized to its height,
//! then painted and worn as the builder paints and wears them. A new body's model has its marks
//! drawn by the shader, as its builder has them, its serpent laid out along its spine.

use std::collections::BTreeMap;

use serde_json::Value;

use super::bodies::Bodies;
use super::body::{BodyMesh, Bone};
use super::gltf::Model;
use super::look::Look;
use super::math::{V3, hash_at, js_min, middle};
use super::mesh::{Paint, Wear, dent, worn};
use super::paint::{Painter, ShaderMark, lifted};
use super::rules::slider;

/// Whether `look` picks option `key` `value`.
pub fn picks(look: &Look, key: &str, value: &str) -> bool {
    // A pair of options, as `expression+lips` `smile+full`, is picked where both are.
    if let (Some((k1, k2)), Some((v1, v2))) = (key.split_once('+'), value.split_once('+')) {
        return picks(look, k1, v1) && picks(look, k2, v2);
    }
    let is = |v: &str| v == value;
    match key {
        "hair" => is(&look.hair),
        "beard" => is(&look.beard),
        "expression" => is(&look.expression),
        "lips" => is(&look.lips),
        "ears" => is(&look.ears),
        "nose" => is(&look.nose),
        "tusks" => is(&look.tusks),
        "muzzle" => is(&look.muzzle),
        "horns" => is(&look.horns),
        "crest" => is(&look.crest),
        "tail" => is(&look.tail),
        "wings" => is(&look.wings),
        "flesh" => is(&look.flesh),
        "hands" => is(&look.hands),
        "eyeStyle" => is(super::rules::eye_style_of(look)),
        "lowerArms" => is(&look.lower_arms),
        "lower" => is(&look.lower),
        "headless" => look.headless && is("carried"),
        "face" => look.face.iter().any(|f| is(f)),
        "jewelry" => look.jewelry.iter().any(|j| is(j)),
        "trappings" => look.trappings.iter().any(|t| is(t)),
        _ => match key.strip_prefix("armor:") {
            // A worn piece's type, then its style unless it's fine. A style a body doesn't build,
            // such as plain, is fine.
            Some(slot) => look.armor_in(slot).is_some_and(|p| match p.style.as_str() {
                style if super::look::ARMOR_STYLES[1..].contains(&style) => {
                    is(&format!("{}-{style}", p.kind))
                }
                _ => is(&p.kind),
            }),
            None => false,
        },
    }
}

/// The bones `cuts` names and every bone below them, of `bones`.
pub fn cut_below(bones: &[Bone], cuts: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for b in bones {
        let mut at = Some(b.name.as_str());
        while let Some(name) = at {
            if cuts.iter().any(|c| c == name) {
                out.push(b.name.clone());
                break;
            }
            at = bones
                .iter()
                .find(|p| p.name == name)
                .and_then(|p| p.parent.as_deref());
        }
    }
    out
}

/// Whether a face is cut away with the bones `cut`: most of its corners follow one of them more
/// than any other bone. `heaviest(k)` is the bone corner `k` follows most.
pub fn cut_face<'a>(cut: &[String], heaviest: impl Fn(usize) -> &'a str) -> bool {
    (0..3).filter(|&k| cut.iter().any(|c| c == heaviest(k))).count() >= 2
}

/// A paint as a model's extras hold it.
pub fn paint_of(v: &Value) -> Paint {
    let three = |v: &Value| -> V3 {
        let n = |i: usize| v.get(i).and_then(Value::as_f64).unwrap_or(0.0);
        [n(0), n(1), n(2)]
    };
    let area = v
        .get("area")
        .and_then(Value::as_str)
        .unwrap_or("skin")
        .to_string();
    if let Some(rgb) = v.get("rgb") {
        Paint::Rgb(three(rgb))
    } else if let Some(tint) = v.get("tint") {
        Paint::Tinted(area, three(tint))
    } else {
        Paint::Area(area, v.get("tone").and_then(Value::as_f64).unwrap_or(1.0))
    }
}

/// A wear as a model's extras hold it.
pub fn wear_of(v: &Value) -> Wear {
    let num = |k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    Wear {
        style: v.get("style").and_then(Value::as_str).unwrap_or("").to_string(),
        seed: v.get("seed").and_then(Value::as_i64).unwrap_or(0),
        jitter: num("jitter"),
        holes: num("holes"),
        spikes: num("spikes"),
        only: v
            .get("only")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()),
    }
}

/// `look` put together from `model`, painted from `bodies`: a person from the person model, or a
/// creature from its body's. A creature's frame is painted and worn at its own size, before it's
/// scaled to the look's height, as the frame builds it.
/// Each of `model`'s targets' weight for `look`: how far its slider is from the plain look's,
/// toward that end.
fn weights(model: &Model, look: &Look) -> Vec<f32> {
    let x = &model.extras;
    model
        .targets
        .iter()
        .map(|t| {
            let (name, end) = t.rsplit_once('_').unwrap_or((t, ""));
            let plain = x["sliders"][name].as_f64().unwrap_or(0.5);
            // Sliders past their ends build as at their ends; height goes on in proportion, and
            // so does the head on a person's model, as a creature's smaller head is past its
            // slider's low end.
            let v = if name == "height" || (name == "head" && x.get("person").is_some()) {
                slider(look, name)
            } else {
                slider(look, name).clamp(0.0, 1.0)
            };
            let w = match end {
                "lo" if v < plain && plain > 0.0 => (plain - v) / plain,
                "hi" if v > plain && plain < 1.0 => (v - plain) / (1.0 - plain),
                _ => 0.0,
            };
            w as f32
        })
        .collect()
}

/// How tall a beast `model` stands on its own, in feet, before it's scaled to `look`'s height:
/// the plain look's height over its scale, which its sliders move. None for a model with no
/// scale of its own, such as a person's.
pub fn native_height(model: &Model, look: &Look) -> Option<f64> {
    let x = &model.extras;
    let scale = x["scale"].as_f64()?;
    let moves = x["scaleMoves"].as_array();
    let scale = scale
        + weights(model, look)
            .iter()
            .enumerate()
            .map(|(t, w)| f64::from(*w) * moves.and_then(|m| m.get(t)?.as_f64()).unwrap_or(0.0))
            .sum::<f64>();
    Some(x["height"].as_f64()? / scale).filter(|h| h.is_finite() && *h > 0.0)
}

pub fn put_together(model: &Model, look: &Look, bodies: &Bodies) -> BodyMesh {
    let x = &model.extras;
    let frame: Option<super::paint::FramePainting> = x.get("painter").and_then(|p| {
        let groups = p["groups"]
            .as_array()?
            .iter()
            .filter_map(|g| {
                let areas = g[1]
                    .as_array()?
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect();
                Some((g[0].as_str()?.to_string(), areas))
            })
            .collect();
        Some((groups, p["unit"].as_f64()?))
    });
    // The parts shown, by the plain part each stands for; each option the look picks, in the
    // model's order, puts its variants over what it hides.
    let mut on: BTreeMap<String, usize> = model
        .parts
        .iter()
        .enumerate()
        .filter(|(_, p)| p.shown)
        .map(|(i, p)| (p.name.clone(), i))
        .collect();
    let mut bare = false;
    let mut flesh_wear = None;
    // What a picked option covers, such as hair under a helm, whichever came first.
    let mut covered: Vec<String> = Vec::new();
    // The bones picked options cut away, such as a limb given up, with all below them.
    let mut cuts: Vec<String> = Vec::new();
    // The parts picked options worn together leave whole where their own limb's cut, with
    // the bones they'd be cut at.
    let mut keeps: Vec<(String, Vec<String>)> = Vec::new();
    // What a picked option carries in a hand, such as a headless body's head.
    let mut carry = None;
    for o in x["options"].as_array().into_iter().flatten() {
        let (Some(key), Some(value)) = (o["key"].as_str(), o["value"].as_str()) else {
            continue;
        };
        if !picks(look, key, value) {
            continue;
        }
        for h in o["hides"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            on.remove(h);
        }
        for name in o["parts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if let Some(i) = model.parts.iter().position(|p| p.name == name) {
                on.insert(name.split('|').next().unwrap_or(name).to_string(), i);
            }
        }
        if let Some(c) = super::body::Carry::from_value(&o["carries"]) {
            carry = Some(c);
        }
        if key == "flesh" {
            bare = o["bare"].as_bool().unwrap_or(false);
            flesh_wear = o.get("wear").filter(|w| !w.is_null()).map(wear_of);
        }
        cuts.extend(
            o["cuts"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_string),
        );
        let own: Vec<String> = o["cuts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        for k in o["keeps"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            keeps.push((k.to_string(), own.clone()));
        }
        covered.extend(
            o["covers"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_string),
        );
    }
    for c in &covered {
        on.remove(c);
    }
    cuts.sort();
    cuts.dedup();
    let weights = weights(model, look);
    let s = look.height / x["height"].as_f64().unwrap_or(6.0);
    // A person's height targets are what scaling leaves out, put on after it.
    let after: Vec<bool> = model.targets.iter().map(|t| t.starts_with("height_")).collect();
    let moved: Vec<Bone> = model
        .bones
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let (mut at, mut then) = (b.at, [0.0; 3]);
            for (t, name) in model.targets.iter().enumerate() {
                if weights[t] == 0.0 {
                    continue;
                }
                if let Some(m) = x["joints"][name].get(i) {
                    let to = if after[t] { &mut then } else { &mut at };
                    for k in 0..3 {
                        to[k] += f64::from(weights[t]) * m[k].as_f64().unwrap_or(0.0);
                    }
                }
            }
            Bone {
                at: [0, 1, 2].map(|k| at[k] * s + then[k]),
                ..b.clone()
            }
        })
        .collect();
    let notes: Vec<Value> = x["paints"].as_array().cloned().unwrap_or_default();
    let paints: Vec<Paint> = notes.iter().map(paint_of).collect();
    // Whether the shader draws the paints' marks, as the new bodies' builders have it.
    let shaded = x["shaderMarks"].as_bool().unwrap_or(false);
    let wears: Vec<Wear> = x["wears"].as_array().into_iter().flatten().map(wear_of).collect();
    // Its bones are the model's, in its order, moved: the order its rig poses them in.
    let bones = moved;
    let painter = match &frame {
        Some(f) => Painter::for_frame_painting(look, bodies, f),
        None => Painter::for_look(look, bodies),
    };
    // How big what's painted is against what's drawn: a frame's own size against its height.
    // A frame's own size moves with its sliders, as it's scaled to stand the look's height.
    let moves = x["scaleMoves"].as_array();
    let plain_scale = x["scale"].as_f64().unwrap_or(1.0)
        + (0..weights.len())
            .map(|t| f64::from(weights[t]) * moves.and_then(|m| m.get(t)?.as_f64()).unwrap_or(0.0))
            .sum::<f64>();
    let scale = plain_scale * s;
    let painted_at = if frame.is_some() { scale } else { 1.0 };
    // A laid-out spine's places, at the model's own size, grown as the body is.
    let laid_out = model.parts.iter().any(|p| p.shown && !p.pattern_at.is_empty());
    // Corners that glow or flow, kept a corner each only where some part has any.
    let glowing = model.parts.iter().any(|p| p.shown && !p.glows.is_empty());
    let flowing = model.parts.iter().any(|p| p.shown && !p.flows.is_empty());
    let laid_at = scale / x["scale"].as_f64().filter(|v| *v > 0.0).unwrap_or(1.0);
    let mut patterns: Vec<[[u32; 4]; 2]> = Vec::new();
    let mut out = BodyMesh {
        bones,
        positions: Vec::new(),
        colors: Vec::new(),
        skin_index: Vec::new(),
        skin_weight: Vec::new(),
        mail: Vec::new(),
        patterns: Vec::new(),
        pattern_at: Vec::new(),
        scale: 1.0,
        glow: x["glow"].as_bool().unwrap_or(false),
        glows: Vec::new(),
        flows: Vec::new(),
        tinted: Vec::new(),
        parts: Vec::new(),
        part_names: Vec::new(),
        paints: Vec::new(),
        paint_list: Vec::new(),
        paint_notes: Vec::new(),
        wears: Vec::new(),
        wear_list: Vec::new(),
        frame_painting: None,
    };
    for (name, &i) in &on {
        let part = &model.parts[i];
        let mut at = part.positions.clone();
        let mut then = vec![0.0f32; if after.contains(&true) { at.len() } else { 0 }];
        for (t, w) in weights.iter().enumerate() {
            if *w != 0.0
                && let Some(moves) = part.targets.get(t)
            {
                let to = if after[t] { &mut then } else { &mut at };
                for (a, d) in to.iter_mut().zip(moves) {
                    *a += w * d;
                }
            }
        }
        out.part_names.push(name.clone());
        let label = (out.part_names.len() - 1) as u16;
        // A piece put on over what's cut away, such as what takes a lost arm's place, stays whole;
        // one built without a limb isn't cut for it again.
        let cut = if part.extras["uncut"] == true {
            Vec::new()
        } else {
            let mut without: Vec<&str> = part.extras["without"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            for (k, bones) in &keeps {
                if k == name {
                    without.extend(bones.iter().map(String::as_str));
                }
            }
            let left: Vec<String> = cuts
                .iter()
                .filter(|c| !without.contains(&c.as_str()))
                .cloned()
                .collect();
            cut_below(&model.bones, &left)
        };
        for face in 0..at.len() / 9 {
            let heaviest = |k: usize| {
                let c = face * 3 + k;
                let most = (0..4)
                    .max_by(|&a, &b| part.weights[c * 4 + a].total_cmp(&part.weights[c * 4 + b]))
                    .unwrap_or(0);
                model.bones[part.joints[c * 4 + most] as usize].name.as_str()
            };
            if !cut.is_empty() && cut_face(&cut, heaviest) {
                continue;
            }
            // Snapped back to the builder's numbers, so wear hashes as it did.
            let corner = |k: usize| {
                [0, 1, 2].map(|j| {
                    let i = (face * 3 + k) * 3 + j;
                    let then = then.get(i).map_or(0.0, |v| f64::from(*v));
                    (super::mesh::unfloat(at[i]) * s + then) / painted_at
                })
            };
            let mut corners = [corner(0), corner(1), corner(2)];
            let c0 = face * 3;
            let mut paint = paints
                .get(part.paints[c0] as usize)
                .cloned()
                .unwrap_or(Paint::Rgb([0.5; 3]));
            // Bare flesh wears no clothes: they're its skin, as shaded.
            if bare
                && let Paint::Area(a, tone) = &paint
                && (a == "primary" || a == "secondary")
            {
                paint = Paint::Area("skin".into(), *tone);
            }
            let mid = middle(&corners);
            let note = notes.get(part.paints[c0] as usize).unwrap_or(&Value::Null);
            let mut marks = Vec::new();
            let mut kept = false;
            let mut rgb = match &paint {
                Paint::Rgb(c) => *c,
                Paint::Area(a, tone) if shaded => {
                    let (rgb, found, name) = marked(&painter, a, *tone, note, mid);
                    kept = !found.is_empty() || matches!(name, "eyes" | "pupils");
                    marks = found;
                    rgb
                }
                Paint::Area(a, tone) => painter.paint(a, *tone, mid),
                Paint::Tinted(a, shares) => {
                    let c = painter.paint(a, 1.0, mid);
                    [0, 1, 2].map(|k| js_min(c[k] * shares[k], 1.0))
                }
            };
            // A corner's own wear, or its flesh's, where it reaches the face's area.
            let own = match part.wears.get(c0).copied().unwrap_or(0) {
                0 => None,
                w => wears.get(w as usize - 1),
            };
            let area = match &paint {
                Paint::Area(a, _) => Some(a.as_str()),
                _ => None,
            };
            let wear = own.or(flesh_wear.as_ref()).filter(|w| {
                !kept
                    && w.only
                        .as_ref()
                        .is_none_or(|only| area.is_some_and(|a| only.iter().any(|o| o == a)))
            });
            let mut uncolored = matches!(paint, Paint::Tinted(..));
            if let Some(wear) = wear {
                if wear.holes != 0.0 && hash_at(&mid, wear.seed) < wear.holes {
                    continue;
                }
                let h = hash_at(&mid, wear.seed + 1);
                rgb = worn(rgb, &wear.style, h);
                uncolored &= worn([f64::NAN; 3], &wear.style, h).iter().any(|v| v.is_nan());
                corners = dent(corners, wear);
            }
            for (k, q) in corners.iter().enumerate() {
                let c = c0 + k;
                if uncolored {
                    out.tinted.push(out.positions.len() / 3);
                }
                out.positions.extend(q.map(|v| (v * painted_at) as f32));
                out.colors.extend(rgb.map(|v| v as f32));
                out.skin_index.extend_from_slice(&part.joints[c * 4..c * 4 + 4]);
                out.skin_weight.extend_from_slice(&part.weights[c * 4..c * 4 + 4]);
                out.mail.push(part.mail.get(c).copied().unwrap_or(0.0));
                if glowing {
                    out.glows.push(part.glows.get(c).is_some_and(|&g| g > 0.5));
                }
                if flowing {
                    // Along and sway in feet as the body is grown.
                    let f = part.flows.get(c * 6..c * 6 + 6).map_or([0.0; 6], |f| {
                        let grow = painted_at as f32;
                        [f[0], f[1], f[2] * grow, f[3], f[4] * grow, f[5]]
                    });
                    out.flows.push(f);
                }
                out.parts.push(label);
                if shaded {
                    patterns.push([0, 1].map(|k| marks.get(k).map_or([0; 4], |m| m.packed(scale))));
                }
                if laid_out {
                    let laid = match part.pattern_at.get(c * 3..c * 3 + 3) {
                        Some(p) => [0, 1, 2].map(|i| (f64::from(p[i]) * laid_at) as f32),
                        None => q.map(|v| (v * painted_at) as f32),
                    };
                    out.pattern_at.extend(laid);
                }
            }
        }
    }
    out.scale = match frame {
        Some(_) => scale,
        None => out
            .bones
            .iter()
            .find(|b| b.name == "pelvis")
            .map_or(1.0, |b| b.at[1] / 3.15),
    };
    if patterns.iter().any(|p| *p != [[0; 4]; 2]) {
        out.patterns = patterns;
    }
    out.frame_painting = frame;
    if let Some(c) = &carry {
        out.carry(c);
    }
    out
}

/// A face's color in area `area` at `tone` where its paint's note is `note`, in the shader's
/// marks' terms: its plain area where the coloration patches that, the marks the shader draws
/// over it (its note's own first, two at most), and its color under them, a near-black iris
/// lifted. Gives back the color, the marks and the area it's painted in.
pub fn marked<'a>(
    painter: &Painter,
    area: &'a str,
    tone: f64,
    note: &'a Value,
    mid: V3,
) -> (V3, Vec<ShaderMark>, &'a str) {
    let name = match note["plain"].as_str() {
        Some(plain) if painter.shader_marks_of(plain).iter().any(|m| m.style >= 5) => plain,
        _ => area,
    };
    let mut found = if note["only"].as_bool().unwrap_or(false) {
        Vec::new()
    } else {
        painter.shader_marks_of(name)
    };
    for (i, m) in note["marks"].as_array().into_iter().flatten().enumerate() {
        let num = |k: &str| m[k].as_f64().unwrap_or(0.0);
        let color = painter.paint_marked(m["area"].as_str().unwrap_or(area), num("tone"), [0.0; 3], false);
        let mark = ShaderMark {
            style: m["style"].as_u64().unwrap_or(0) as u32,
            color,
            scale: num("scale"),
            a: num("a"),
            b: num("b"),
            seed: num("seed"),
        };
        found.insert(i.min(found.len()), mark);
    }
    found.truncate(2);
    let mut rgb = painter.paint_marked(name, tone, mid, found.is_empty());
    if name == "eyes" {
        let c = lifted(rgb.map(|v| v as f32), note["lift"].as_str());
        rgb = c.map(f64::from);
    }
    (rgb, found, name)
}

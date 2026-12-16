//! What's laid on an object's pieces: images and words put on a face where it's clicked, moved, and
//! taken off.
use crate::catalog_definitions::text_names;
use crate::object_parts::{LEAST_FT, piece};
use crate::plan_walls::number;
use serde_json::{Value, json};
use wanderdelve_render::objects::{
    decals::{Seen, Spot, face_seen, spot_corners},
    primitives::TYPES,
};

/// How much of a face a new image or words take up: of its lesser way, across it, and how tall
/// words are for how wide the face is.
const IMAGE_PART: f64 = 0.8;
const WORDS_PART: f64 = 0.9;
const WORDS_TALL: f64 = 0.2;

/// What can be laid on a face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Laid {
    Image,
    Words,
}

impl Laid {
    /// The piece's list it's kept in.
    pub fn key(self) -> &'static str {
        match self {
            Laid::Image => "decals",
            Laid::Words => "texts",
        }
    }
}

/// Whether piece `p` has faces to lay things on: one with a shape of its own hasn't, nor has a hole.
pub fn has_faces(p: &Value) -> bool {
    p["cut"] != true && p["type"].as_str().is_some_and(|kind| TYPES.contains(&kind))
}

/// The place on piece `k` of object `o` a line of sight meets.
pub fn face_at(o: &Value, k: usize, from: [f64; 3], way: [f64; 3]) -> Option<Seen> {
    face_seen(&piece(o, k).filter(|p| !p.cut)?, from, way)
}

/// Whether what's laid on piece `k` still has its face, which another shape of piece may not.
pub fn on_a_face(o: &Value, k: usize, laid: &Value) -> bool {
    let spot: Option<Spot> = serde_json::from_value(laid.clone()).ok();
    let corners = |spot| spot_corners(&piece(o, k)?, &spot);
    spot.and_then(corners).is_some()
}

/// `v` to a hundredth of a foot, no less than the least.
fn feet(v: f64) -> Value {
    number(((v * 100.).round() / 100.).max(LEAST_FT))
}

/// Puts `new` on piece `k` of object `o` at `seen`, as big as suits the face, all of it on the face.
/// Gives its place in the list.
fn put(o: &mut Value, k: usize, what: Laid, mut new: Value, seen: &Seen) -> Option<usize> {
    settle(&mut new, seen);
    let p = o["pieces"].get_mut(k)?.as_object_mut()?;
    let list = p.entry(what.key()).or_insert(json!([])).as_array_mut()?;
    list.push(new);
    Some(list.len() - 1)
}

/// Has `laid` at `seen`, kept on the face where it's small enough to be.
fn settle(laid: &mut Value, seen: &Seen) {
    let at = [0, 1].map(|axis| {
        let edge = laid["size"][axis].as_f64().unwrap_or_default() / 4. / seen.half[axis];
        let at = if edge >= 0.5 {
            0.5
        } else {
            seen.at[axis].clamp(edge, 1. - edge)
        };
        number((at * 1000.).round() / 1000.)
    });
    laid["face"] = json!(seen.face);
    laid["at"] = json!(at);
}

/// Lays `image` on piece `k` at `seen`, square and nearly as big as fits. Gives its place among the
/// piece's images.
pub fn lay_image(o: &mut Value, k: usize, image: &str, seen: &Seen) -> Option<usize> {
    let side = feet(2. * IMAGE_PART * seen.half[0].min(seen.half[1]));
    let new = json!({"image": image, "size": [side, side], "turn": 0});
    put(o, k, Laid::Image, new, seen)
}

/// Writes on piece `k` at `seen`, in black in a strip across the face, with a name a placement can
/// give other words by. Gives its place among the piece's words.
pub fn write_words(o: &mut Value, k: usize, seen: &Seen) -> Option<usize> {
    let names = text_names(o);
    let free = (1..).map(|n| format!("text {n}")).find(|n| !names.contains(n))?;
    let [across, up] = seen.half.map(|half| 2. * half);
    let tall = (WORDS_PART * up).min(WORDS_TALL * across);
    let new = json!({"name": free, "text": "", "ink": "7",
        "size": [feet(WORDS_PART * across), feet(tall)], "turn": 0});
    put(o, k, Laid::Words, new, seen)
}

/// Moves the `n`th of what's laid on piece `k` to `seen`.
pub fn move_laid(o: &mut Value, k: usize, what: Laid, n: usize, seen: &Seen) {
    if let Some(laid) = o["pieces"][k]
        .get_mut(what.key())
        .and_then(|list| list.get_mut(n))
    {
        settle(laid, seen);
    }
}

/// Takes the `n`th of what's laid on piece `k` off.
pub fn take_off(o: &mut Value, k: usize, what: Laid, n: usize) {
    let Some(p) = o["pieces"].get_mut(k).and_then(Value::as_object_mut) else {
        return;
    };
    if let Some(list) = p.get_mut(what.key()).and_then(Value::as_array_mut) {
        if n < list.len() {
            list.remove(n);
        }
        if list.is_empty() {
            p.remove(what.key());
        }
    }
}

/// Whether other words on object `o` than the `n`th on piece `k` are called `name`.
pub fn name_taken(o: &Value, k: usize, n: usize, name: &str) -> bool {
    let mut others = o.clone();
    take_off(&mut others, k, Laid::Words, n);
    text_names(&others).contains(name)
}

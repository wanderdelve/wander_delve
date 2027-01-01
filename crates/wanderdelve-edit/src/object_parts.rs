//! A built object's pieces and the points its light shines from, as they're shaped: picked, moved,
//! turned, sized, copied and taken out. Its drafts are JSON, as its form has them.

use crate::catalog_definitions::{PALETTE_INKS, text_names};
use crate::object_scaling::scaled;
use crate::plan_walls::number;
use crate::slab_shapes::turn_point;
use serde_json::{Value, json};
use wanderdelve_render::objects::{build::piece_surface, primitives::TYPES, recipe::Piece};

/// The most pieces an object has, and the most points it shines from.
pub const MOST_PIECES: usize = 32;
pub const MOST_LIGHTS: usize = 8;
/// The least a piece measures any way, feet.
pub const LEAST_FT: f64 = 0.1;

/// One part of an object: a piece, or one of the points its light shines from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Piece(usize),
    Light(usize),
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or_default()
}

fn three(v: &Value) -> [f64; 3] {
    [0, 1, 2].map(|k| num(&v[k]))
}

/// `v` to a hundredth of a foot or a degree, as JSON.
fn fine(v: [f64; 3]) -> Value {
    json!(v.map(|v| number((v * 100.).round() / 100. + 0.)))
}

/// Where the points object `o`'s light shines from are.
pub fn light_points(o: &Value) -> Vec<[f64; 3]> {
    let Some(light) = o.get("light") else {
        return vec![];
    };
    let also = light["also"].as_array().into_iter().flatten();
    std::iter::once(&light["at"]).chain(also).map(three).collect()
}

fn set_light_points(o: &mut Value, points: &[[f64; 3]]) {
    let Some((first, also)) = points.split_first() else {
        o.as_object_mut().map(|o| o.remove("light"));
        return;
    };
    o["light"]["at"] = fine(*first);
    if also.is_empty() {
        o["light"].as_object_mut().map(|l| l.remove("also"));
    } else {
        o["light"]["also"] = also.iter().map(|p| fine(*p)).collect();
    }
}

/// Piece `k` of object `o`, read; None where there's no such piece or it doesn't read.
pub fn piece(o: &Value, k: usize) -> Option<Piece> {
    serde_json::from_value(o["pieces"].get(k)?.clone()).ok()
}

/// How many pieces object `o` has.
pub fn piece_count(o: &Value) -> usize {
    o["pieces"].as_array().map_or(0, Vec::len)
}

/// The corners of a box round piece `p` the way it's turned, in place in its object: each by which
/// ends of x, y and z it's at, the first three bits of where it is in the list.
pub fn corners(p: &Piece) -> [[f64; 3]; 8] {
    corners_round(p, [0.; 3], p.size)
}

/// The corners of the boxes object `o`'s pieces fill, but for its holes.
pub fn object_corners(o: &Value) -> Vec<[f64; 3]> {
    let pieces = (0..piece_count(o)).filter_map(|k| piece(o, k));
    pieces.filter(|p| !p.cut).flat_map(|p| corners(&p)).collect()
}

/// The same for a box `size` ft whose middle is at `centre` in the piece's own feet.
pub(crate) fn corners_round(p: &Piece, centre: [f64; 3], size: [f64; 3]) -> [[f64; 3]; 8] {
    std::array::from_fn(|i| {
        let local: [f64; 3] =
            std::array::from_fn(|k| centre[k] + size[k] * if i & (1 << k) == 0 { -0.5 } else { 0.5 });
        let turned = turn_point(local, p.turn);
        std::array::from_fn(|k| turned[k] + p.at[k])
    })
}

/// How far along `way` from `from` a triangle's met, in lengths of `way`, from either side.
fn triangle_hit(from: [f64; 3], way: [f64; 3], [a, b, c]: [[f64; 3]; 3]) -> Option<f64> {
    let less = |p: [f64; 3], q: [f64; 3]| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    let dot = |p: [f64; 3], q: [f64; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let cross = |p: [f64; 3], q: [f64; 3]| {
        [
            p[1] * q[2] - p[2] * q[1],
            p[2] * q[0] - p[0] * q[2],
            p[0] * q[1] - p[1] * q[0],
        ]
    };
    let (e1, e2) = (less(b, a), less(c, a));
    let h = cross(way, e2);
    let det = dot(e1, h);
    if det.abs() < 1e-12 {
        return None;
    }
    let s = less(from, a);
    let u = dot(s, h) / det;
    let q = cross(s, e1);
    let v = dot(way, q) / det;
    let t = dot(e2, q) / det;
    (u >= 0. && v >= 0. && u + v <= 1. && t > 0.).then_some(t)
}

/// How far along `way` from `from` piece `p` is met, and which of its surface's triangles is met.
pub fn piece_hit(p: &Piece, from: [f64; 3], way: [f64; 3]) -> Option<(f64, usize)> {
    let surface = piece_surface(p).into_iter().enumerate();
    surface
        .filter_map(|(n, t)| Some((triangle_hit(from, way, t)?, n)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// The nearest piece of object `o` along `way` from `from`, holes among them.
pub fn nearest_piece(o: &Value, from: [f64; 3], way: [f64; 3]) -> Option<(f64, usize)> {
    (0..piece_count(o))
        .filter_map(|k| Some((piece_hit(&piece(o, k)?, from, way)?.0, k)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// A new rounded box's radius, a quarter of its 2 ft sides.
pub const NEW_RADIUS_FT: f64 = 0.5;

/// Adds a piece of type `kind`, 2 ft each way, standing in the middle, in colour `color` of the
/// palette, a rounded box's edges rounded `NEW_RADIUS_FT`. Gives which it is.
pub fn add_piece(o: &mut Value, kind: &str, color: u64) -> Option<usize> {
    if !TYPES.contains(&kind) || piece_count(o) >= MOST_PIECES {
        return None;
    }
    let mut new =
        json!({"type": kind, "size": [2, 2, 2], "at": [0, 1, 0], "turn": [0, 0, 0], "color": color});
    if kind == "roundedBox" {
        new["radius"] = json!(NEW_RADIUS_FT);
    }
    o["pieces"].as_array_mut()?.push(new);
    Some(piece_count(o) - 1)
}

/// Adds a copy of piece `k` beside it, its words known by names of their own. Gives which it is.
pub fn copy_piece(o: &mut Value, k: usize) -> Option<usize> {
    if piece_count(o) >= MOST_PIECES {
        return None;
    }
    let mut copy = o["pieces"].get(k)?.clone();
    let mut at = three(&copy["at"]);
    at[0] += num(&copy["size"][0]);
    copy["at"] = fine(at);
    let mut names = text_names(o);
    let texts = copy.get_mut("texts").and_then(Value::as_array_mut);
    for text in texts.into_iter().flatten() {
        let name = text["name"].as_str().unwrap_or_default().to_owned();
        let free = (2..).map(|n| format!("{name} {n}")).find(|n| !names.contains(n));
        let free = free.expect("there's always another number");
        text["name"] = json!(free);
        names.insert(free);
    }
    o["pieces"].as_array_mut()?.push(copy);
    Some(piece_count(o) - 1)
}

/// Adds a point for object `o`'s light to shine from, a foot along from point `k`. Gives which it
/// is.
pub fn add_light_point(o: &mut Value, k: usize) -> Option<usize> {
    let mut points = light_points(o);
    if points.len() >= MOST_LIGHTS {
        return None;
    }
    let [x, y, z] = *points.get(k)?;
    points.push([x + 1., y, z]);
    set_light_points(o, &points);
    Some(points.len() - 1)
}

/// Which of the palette's colours has `color`, "#rrggbb", adding it where none has.
pub fn palette_place(o: &mut Value, color: &str) -> Option<usize> {
    let palette = o["palette"].as_array_mut()?;
    if let Some(k) = palette.iter().position(|s| s["color"] == color) {
        return Some(k);
    }
    if palette.len() >= PALETTE_INKS.len() {
        return None;
    }
    palette.push(json!({"color": color}));
    Some(palette.len() - 1)
}

/// Makes piece `k` of object `o`, which was `was` before, `size` ft each way. Each side it grows
/// toward is 1 or -1, the face across from it staying where it is, or 0 for both ways alike. One
/// with a shape of its own, as a tube set has, has it scaled to fill the size.
pub fn resize(o: &mut Value, k: usize, was: &Value, size: [f64; 3], sides: [f64; 3]) {
    let Ok(p) = serde_json::from_value::<Piece>(was.clone()) else {
        return;
    };
    let size = size.map(|s| s.max(LEAST_FT));
    let mut shift: [f64; 3] = std::array::from_fn(|a| sides[a] * (size[a] - p.size[a]) / 2.);
    let mut now = was.clone();
    now["size"] = fine(size);
    let factors = std::array::from_fn(|a| size[a] / p.size[a].max(1e-6));
    if let Some(made) = scaled(&p, was, factors) {
        for (key, value) in made.fields {
            now[key] = value;
        }
        now["size"] = fine(made.size);
        shift = std::array::from_fn(|a| shift[a] + made.middle[a]);
    }
    let by = turn_point(shift, p.turn);
    now["at"] = fine(std::array::from_fn(|a| p.at[a] + by[a]));
    if let Some(slot) = o["pieces"].get_mut(k) {
        *slot = now;
    }
}

impl Part {
    /// Where its middle is, feet; None where the object hasn't got it.
    pub fn place(self, o: &Value) -> Option<[f64; 3]> {
        match self {
            Part::Piece(k) => Some(three(&o["pieces"].get(k)?["at"])),
            Part::Light(k) => light_points(o).get(k).copied(),
        }
    }

    pub fn move_to(self, o: &mut Value, at: [f64; 3]) {
        match self {
            Part::Piece(k) => {
                if let Some(p) = o["pieces"].get_mut(k) {
                    p["at"] = fine(at);
                }
            }
            Part::Light(k) => {
                let mut points = light_points(o);
                if let Some(p) = points.get_mut(k) {
                    *p = at;
                    set_light_points(o, &points);
                }
            }
        }
    }

    /// A piece's yaw, pitch and roll, degrees; none for a point of light.
    pub fn turned(self, o: &Value) -> [f64; 3] {
        match self {
            Part::Piece(k) => three(&o["pieces"][k]["turn"]),
            Part::Light(_) => [0.; 3],
        }
    }

    /// Turns a piece to `turn`, each way from over -180 degrees to 180.
    pub fn turn_to(self, o: &mut Value, turn: [f64; 3]) {
        if let Part::Piece(k) = self
            && let Some(p) = o["pieces"].get_mut(k)
        {
            p["turn"] = fine(turn.map(|d| 180. - (180. - d).rem_euclid(360.)));
        }
    }

    /// Takes it out of the object. Its light goes with its last point.
    pub fn take_out(self, o: &mut Value) {
        match self {
            Part::Piece(k) => {
                if let Some(all) = o["pieces"].as_array_mut().filter(|all| k < all.len()) {
                    all.remove(k);
                }
            }
            Part::Light(k) => {
                let mut points = light_points(o);
                if k < points.len() {
                    points.remove(k);
                    set_light_points(o, &points);
                }
            }
        }
    }
}

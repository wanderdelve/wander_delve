//! Decals: images laid on one face of a piece, such as a sign's picture, as the old client lays
//! them (`render/builtMeshes.js` pieceFaces, faceFrame, decalCorners and decalGeometry). A decal
//! names its face by the face's outward direction in the piece's unit box, and says where on the
//! face its middle is, how big it is and how far it's spun.

use std::collections::{BTreeMap, HashMap};
use std::sync::{LazyLock, Mutex};

use glam::{DQuat, DVec3};
use serde::Deserialize;

use super::build::turn_of;
use super::lettering::layout_text;
use super::primitives::primitive;
use super::recipe::{Piece, Recipe};

/// How far a decal lies off its face, so it doesn't flicker into it.
const DECAL_LIFT_FT: f64 = 0.02;
/// How far in from its image's edges a decal's corners are, in images, so the image's far side
/// doesn't bleed in.
const INSET: f32 = 0.0003;

/// Where on a piece something laid on a face is: the face, where its middle is on the face (0 to 1
/// each way), its size in feet and how far it's spun, in degrees.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Spot {
    pub face: String,
    pub at: [f64; 2],
    pub size: [f64; 2],
    #[serde(default)]
    pub turn: f64,
}

/// An image laid on a face, by id.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Decal {
    pub image: String,
    #[serde(flatten)]
    pub spot: Spot,
}

/// Words written on a face, in one ink, as a sign's: its name, which a placement may give other
/// words by, and the words it has otherwise.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Text {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub text: String,
    pub ink: String,
    #[serde(flatten)]
    pub spot: Spot,
}

/// A face of a primitive, in its unit box: its middle, and its half extents across and up it.
#[derive(Debug, Clone, Copy)]
struct Face {
    center: DVec3,
    u: DVec3,
    v: DVec3,
}

/// A direction as a face's id: each part to two places, "0,0.71,0.71".
fn face_id(n: DVec3) -> String {
    let part = |x: f64| {
        let r = (x * 100.0).round() / 100.0;
        // Adding zero makes a -0 +0.
        format!("{}", r + 0.0)
    };
    [n.x, n.y, n.z].map(part).join(",")
}

/// A primitive's flat faces by id, worked out once for each primitive and taper.
fn piece_faces(kind: &str, taper: f64) -> HashMap<String, Face> {
    static FACES: LazyLock<Mutex<HashMap<String, HashMap<String, Face>>>> = LazyLock::new(Default::default);
    let key = format!("{kind}/{taper}");
    if let Some(faces) = FACES.lock().expect("faces").get(&key) {
        return faces.clone();
    }
    let mut groups: Vec<(String, DVec3, Vec<DVec3>)> = Vec::new();
    for t in primitive(kind, taper, false).unwrap_or_default() {
        let normal = (t[1] - t[0]).cross(t[2] - t[0]);
        if normal.length_squared() < 1e-12 {
            continue;
        }
        let normal = normal.normalize();
        let id = face_id(normal);
        match groups.iter_mut().find(|g| g.0 == id) {
            Some(g) => g.2.extend(t),
            None => groups.push((id, normal, t.to_vec())),
        }
    }
    let faces: HashMap<String, Face> = groups
        .into_iter()
        .map(|(id, normal, points)| {
            let u = if normal.y.abs() > 0.99 {
                DVec3::X
            } else {
                DVec3::Y.cross(normal).normalize()
            };
            let v = normal.cross(u);
            let across = |axis: DVec3| {
                let d = points.iter().map(|q| q.dot(axis));
                (
                    d.clone().fold(f64::INFINITY, f64::min),
                    d.fold(f64::NEG_INFINITY, f64::max),
                )
            };
            let ((u0, u1), (v0, v1)) = (across(u), across(v));
            let center = u * ((u0 + u1) / 2.0) + v * ((v0 + v1) / 2.0) + normal * points[0].dot(normal);
            let face = Face {
                center,
                u: u * ((u1 - u0) / 2.0),
                v: v * ((v1 - v0) / 2.0),
            };
            (id, face)
        })
        .collect();
    FACES.lock().expect("faces").insert(key, faces.clone());
    faces
}

/// Where a line of sight meets a piece: the face it meets, where on it (0 to 1 each way), and half
/// how far the face goes across and up, in feet.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    pub face: String,
    pub at: [f64; 2],
    pub half: [f64; 2],
}

/// The face of `piece` first met going `way` from `from`, places in its object; None where it's
/// missed, and for a piece with a shape of its own, which has no faces to lay things on.
pub fn face_seen(piece: &Piece, from: [f64; 3], way: [f64; 3]) -> Option<Seen> {
    let size = DVec3::from_array(piece.size);
    let back = turn_of(piece.turn).inverse();
    // In its unit box, where it's as far along the way as in its object.
    let from = back * (DVec3::from_array(from) - DVec3::from_array(piece.at)) / size;
    let way = back * DVec3::from_array(way) / size;
    let taper = piece.taper.unwrap_or(1.0);
    let met = |t: [DVec3; 3]| {
        let (a, b) = (t[1] - t[0], t[2] - t[0]);
        let normal = a.cross(b);
        let toward = normal.dot(way);
        if toward >= -1e-12 {
            return None;
        }
        let along = normal.dot(t[0] - from) / toward;
        let q = from + way * along;
        let within = (0..3).all(|k| (t[(k + 1) % 3] - t[k]).cross(q - t[k]).dot(normal) >= -1e-9);
        (along > 0.0 && within).then(|| (along, q, normal.normalize()))
    };
    let triangles = primitive(&piece.kind, taper, false)?;
    let (_, q, normal) = triangles
        .into_iter()
        .filter_map(met)
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
    let id = face_id(normal);
    let face = *piece_faces(&piece.kind, taper).get(&id)?;
    let on = |axis: DVec3| {
        let along = (q - face.center).dot(axis) / axis.length_squared();
        ((along + 1.0) / 2.0).clamp(0.0, 1.0)
    };
    Some(Seen {
        at: [on(face.u), on(face.v)],
        half: [(face.u * size).length(), (face.v * size).length()],
        face: id,
    })
}

/// Something laid on a face's four corners in its object, bottom left, bottom right, top right, top left, and
/// which way it faces; None when its piece hasn't got its face.
pub fn spot_corners(piece: &Piece, decal: &Spot) -> Option<([DVec3; 4], DVec3)> {
    let face = *piece_faces(&piece.kind, piece.taper.unwrap_or(1.0)).get(&decal.face)?;
    let size = DVec3::from_array(piece.size);
    let (center, u, v) = (face.center * size, face.u * size, face.v * size);
    let across = u.normalize();
    let up = (v - across * v.dot(across)).normalize();
    let normal = across.cross(up);
    let middle =
        center + u * (decal.at[0] * 2.0 - 1.0) + v * (decal.at[1] * 2.0 - 1.0) + normal * DECAL_LIFT_FT;
    let spin = DQuat::from_axis_angle(normal, decal.turn.to_radians());
    let (across, up) = (
        spin * across * (decal.size[0] / 2.0),
        spin * up * (decal.size[1] / 2.0),
    );
    let (q, at) = (turn_of(piece.turn), DVec3::from_array(piece.at));
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .map(|(i, j)| q * (middle + across * i + up * j) + at);
    Some((corners, q * normal))
}

/// One image's decals in an object, three corners a triangle, in place: where each corner is,
/// which way it faces, and where it is on the image (v up, as the old client has it).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DecalSet {
    pub image: String,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
}

/// The object's decals, a set an image in the order they're first met; `has_image` says which
/// images there are. Decals whose image or face is gone, and those on cut pieces, show none.
pub fn decal_sets(recipe: &Recipe, has_image: &dyn Fn(&str) -> bool) -> Vec<DecalSet> {
    let (lo, hi) = (INSET, 1.0 - INSET);
    let uvs = [[lo, lo], [hi, lo], [hi, hi], [lo, hi]];
    let mut sets: Vec<DecalSet> = Vec::new();
    for piece in recipe.pieces.iter().filter(|p| !p.cut) {
        for decal in &piece.decals {
            if !has_image(&decal.image) {
                continue;
            }
            let Some((corners, normal)) = spot_corners(piece, &decal.spot) else {
                continue;
            };
            let set = match sets.iter().position(|s| s.image == decal.image) {
                Some(i) => &mut sets[i],
                None => {
                    sets.push(DecalSet {
                        image: decal.image.clone(),
                        ..Default::default()
                    });
                    sets.last_mut().expect("just pushed")
                }
            };
            for k in [0, 1, 2, 0, 2, 3] {
                set.positions.push(corners[k].as_vec3().to_array());
                set.normals.push(normal.as_vec3().to_array());
                set.uvs.push(uvs[k]);
            }
        }
    }
    sets
}

/// A sign's words on an object, laid out: two triangles in place, where each corner is on its
/// lettering (v up), which way they face, and the lettering as RGBA, `size` pixels, top row first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SignSet {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
}

/// The object's signs, in its `colors`, each saying what `placed` gives its name, or else its own
/// words; a sign with nothing to say, or on a face its piece hasn't got or a cut piece, shows none.
pub fn sign_sets(recipe: &Recipe, colors: &[&str], placed: &BTreeMap<String, String>) -> Vec<SignSet> {
    let mut sets = Vec::new();
    for piece in recipe.pieces.iter().filter(|p| !p.cut) {
        for text in &piece.texts {
            let Some((corners, normal)) = spot_corners(piece, &text.spot) else {
                continue;
            };
            let says = placed.get(&text.name).unwrap_or(&text.text);
            let layout = layout_text(says, text.spot.size[0], text.spot.size[1]);
            if layout.on.is_empty() {
                continue;
            }
            let ink = super::images::ink_color(text.ink.bytes().next().unwrap_or(b'0'), colors);
            let (cols, rows) = (layout.cols as f32, layout.rows as f32);
            let (u0, u1) = (0.01 / cols, 1.0 - 0.01 / cols);
            let (v0, v1) = (0.01 / rows, 1.0 - 0.01 / rows);
            let uvs = [[u0, v0], [u1, v0], [u1, v1], [u0, v1]];
            let mut set = SignSet {
                size: [layout.cols as u32, layout.rows as u32],
                rgba: layout.rgba(ink),
                ..Default::default()
            };
            for k in [0, 1, 2, 0, 2, 3] {
                set.positions.push(corners[k].as_vec3().to_array());
                set.normals.push(normal.as_vec3().to_array());
                set.uvs.push(uvs[k]);
            }
            sets.push(set);
        }
    }
    sets
}

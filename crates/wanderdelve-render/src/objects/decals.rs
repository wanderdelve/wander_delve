//! Decals: images laid on one face of a piece, such as a sign's picture, as the old client lays
//! them (`render/builtMeshes.js` pieceFaces, faceFrame, decalCorners and decalGeometry). A decal
//! names its face by the face's outward direction in the piece's unit box, and says where on the
//! face its middle is, how big it is and how far it's spun.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use glam::{DQuat, DVec3};
use serde::Deserialize;

use super::build::turn_of;
use super::primitives::primitive;
use super::recipe::{Piece, Recipe};

/// How far a decal lies off its face, so it doesn't flicker into it.
const DECAL_LIFT_FT: f64 = 0.02;
/// How far in from its image's edges a decal's corners are, in images, so the image's far side
/// doesn't bleed in.
const INSET: f32 = 0.0003;

/// An image laid on a face: its id, the face, where its middle is on the face (0 to 1 each way),
/// its size in feet and how far it's spun, in degrees.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Decal {
    pub image: String,
    pub face: String,
    pub at: [f64; 2],
    pub size: [f64; 2],
    #[serde(default)]
    pub turn: f64,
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

/// A decal's four corners in its object, bottom left, bottom right, top right, top left, and
/// which way it faces; None when its piece hasn't got its face.
pub fn decal_corners(piece: &Piece, decal: &Decal) -> Option<([DVec3; 4], DVec3)> {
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
            let Some((corners, normal)) = decal_corners(piece, decal) else {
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

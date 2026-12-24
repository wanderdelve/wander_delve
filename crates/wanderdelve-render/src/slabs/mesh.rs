//! A slab as triangles (the old client's `slabGeometry` in `render/slabMeshes.js`): its top and
//! bottom faces, holes left out, and its sides round the outline and each hole, each triangle
//! facing out with its own flat normal. Across the top and bottom a picture lies by the outline's
//! own [u, v]; round the sides, by the distance along the outline and down from the top.

use crate::lighting::atlas::face_key;
use crate::lighting::faces::slab_faces;
use bytemuck::{Pod, Zeroable};
use wanderdelve_ground::Slab;

/// A corner of a slab's triangle, as the slab shader reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct SlabVertex {
    /// Continent feet.
    pub at: [f32; 3],
    /// Its picture's layer.
    pub layer: u32,
    pub normal: [f32; 3],
    /// Where it is across its picture, in copies of it.
    pub uv: [f32; 2],
    /// Its face's key in the placed lights' atlas (lighting/atlas.rs), 0 for none, and where it
    /// is on the face's grid of spots.
    pub light: u32,
    pub spot: [f32; 2],
    /// How much of the day reaches it, and the share of the sky's light it keeps where the day
    /// doesn't: both 1 under the open sky, less inside a structure (structures/daylight.rs,
    /// structures/ambient.rs).
    pub day: [f32; 2],
    /// How far it is from each edge of the flat plane it lies in, along and across it, the last
    /// two up from its foot and down from its head, as objects' faces carry them; and 1 on a side,
    /// 0.5 on a top or bottom, or 0 where it's drawn with no edges.
    pub edge: [f32; 4],
    pub edge_on: f32,
}

impl Default for SlabVertex {
    fn default() -> SlabVertex {
        SlabVertex {
            at: [0.0; 3],
            layer: 0,
            normal: [0.0; 3],
            uv: [0.0; 2],
            light: 0,
            spot: [0.0; 2],
            day: [1.0; 2],
            edge: [0.0; 4],
            edge_on: 0.0,
        }
    }
}

pub(crate) type V3 = [f64; 3];

pub(crate) fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn scale(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

pub(crate) fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// Adds a triangle to `out`, but for one with no area, wound to face about `facing`, with its own
/// flat normal, `flat` its
/// corners' places across picture `layer`, which spans `feet`.
pub(crate) fn triangle(
    out: &mut Vec<SlabVertex>,
    corners: [V3; 3],
    flat: [[f64; 2]; 3],
    facing: V3,
    layer: u32,
    feet: f64,
) {
    let face = cross(sub(corners[1], corners[0]), sub(corners[2], corners[0]));
    let order = if dot(face, facing) >= 0.0 {
        [0, 1, 2]
    } else {
        [0, 2, 1]
    };
    let length = dot(face, face).sqrt();
    // One with no area draws nothing.
    if length < 1e-9 {
        return;
    }
    let sign = if dot(face, facing) >= 0.0 { 1.0 } else { -1.0 };
    let normal = if length > 0.0 {
        scale(face, sign / length)
    } else {
        facing
    };
    for i in order {
        out.push(SlabVertex {
            at: corners[i].map(|v| v as f32),
            layer,
            normal: normal.map(|v| v as f32),
            uv: [(flat[i][0] / feet) as f32, (flat[i][1] / feet) as f32],
            ..Default::default()
        });
    }
}

/// Adds slab `slab`'s triangles to `out`, wearing picture `layer`, which spans `feet`, each
/// corner pointed at its spot on its face in the placed lights' atlas when `lit` gives the slab's
/// plate and its place among the plate's slabs.
pub fn slab_mesh(
    slab: &Slab,
    layer: u32,
    feet: f64,
    lit: Option<((i64, i64), usize)>,
    out: &mut Vec<SlabVertex>,
) {
    let faces = slab_faces(slab);
    let start = out.len();
    let mut ids = Vec::new();
    let mut add_triangle = |corners: [V3; 3], flat: [[f64; 2]; 3], facing: V3, face: usize| {
        let before = out.len();
        triangle(out, corners, flat, facing, layer, feet);
        ids.extend(std::iter::repeat_n(face, out.len() - before));
    };
    triangles(slab, &mut add_triangle);
    let Some((plate, index)) = lit else {
        return;
    };
    for (corner, &face) in out[start..].iter_mut().zip(&ids) {
        let face = &faces[face];
        corner.light = face_key(plate, index, face.id);
        let flat = corner.uv.map(|v| f64::from(v) * feet);
        corner.spot = face.spot_of(flat[0], flat[1]).map(|v| v as f32);
    }
}

/// Hands each of slab `slab`'s triangles to `add_triangle`: its corners, their places across the
/// face, which way it faces, and its face's place in slab_faces's list.
fn triangles(slab: &Slab, add_triangle: &mut dyn FnMut([V3; 3], [[f64; 2]; 3], V3, usize)) {
    let n = slab.up();
    let down = scale(n, -slab.thickness);
    let flat: Vec<[f64; 2]> = slab.outline.clone();
    let ring: Vec<V3> = slab.face(&flat);
    let top = ring.clone();
    let bottom: Vec<V3> = top.iter().map(|&p| add(p, down)).collect();
    let coords: Vec<f64> = flat.iter().flat_map(|p| [p[0], p[1]]).collect();
    let triangles = earcutr::earcut(&coords, &[], 2).unwrap_or_default();
    for t in triangles.as_chunks::<3>().0 {
        let uv = [flat[t[0]], flat[t[1]], flat[t[2]]];
        add_triangle([top[t[0]], top[t[1]], top[t[2]]], uv, n, 0);
        add_triangle([bottom[t[0]], bottom[t[1]], bottom[t[2]]], uv, scale(n, -1.0), 1);
    }
    // The sides round the outline face out.
    {
        let mut turning = [0.0; 3];
        for (i, &p) in ring.iter().enumerate() {
            turning = add(turning, cross(p, ring[(i + 1) % ring.len()]));
        }
        let sign = if dot(turning, n) >= 0.0 { 1.0 } else { -1.0 };
        let mut along = 0.0;
        for (i, &p) in ring.iter().enumerate() {
            let q = ring[(i + 1) % ring.len()];
            let length = dot(sub(q, p), sub(q, p)).sqrt();
            let facing = scale(cross(sub(q, p), n), sign);
            let (pb, qb) = (add(p, down), add(q, down));
            let (s0, s1, t) = (along, along + length, slab.thickness);
            add_triangle([p, q, qb], [[s0, 0.0], [s1, 0.0], [s1, -t]], facing, 2);
            add_triangle([p, qb, pb], [[s0, 0.0], [s1, -t], [s0, -t]], facing, 2);
            along += length;
        }
    }
}

/// A plane's key, its facing and place rounded, whether it's a top or bottom, and its corners'
/// places along and across it with their indices.
type Plane = ((i64, i64, i64, i64), bool, Vec<(f64, f64, usize)>);

/// Gives each flat triangle's corners their distances to the edges of the plane they lie in, as
/// objects' faces have them (`objects/build.rs` `edges`): the triangles in one plane, facing one
/// way, are one face, whatever pieces they were built in, so a wall's edges are its ends, foot and
/// head, not where it was cut round its openings. Triangles lit smooth have none.
pub fn edge_planes(corners: &mut [SlabVertex]) {
    // Planes a hundredth apart in facing or a twentieth of a foot apart in place are one: their
    // corners are kept in float32.
    let fixed = |v: f64, per: f64| (v * per).round() as i64;
    let mut planes: Vec<Plane> = Vec::new();
    for t in 0..corners.len() / 3 {
        let at = |k: usize| corners[t * 3 + k].at.map(f64::from);
        let (a, b, c) = (at(0), at(1), at(2));
        let face = cross(sub(b, a), sub(c, a));
        let length = dot(face, face).sqrt();
        let normals: Vec<V3> = (0..3).map(|k| corners[t * 3 + k].normal.map(f64::from)).collect();
        let smooth = normals
            .iter()
            .any(|m| (0..3).any(|i| (m[i] - normals[0][i]).abs() > 1e-4));
        if length < 1e-9 || smooth {
            continue;
        }
        let sign = if dot(face, normals[0]) >= 0.0 { 1.0 } else { -1.0 };
        let n = scale(face, sign / length);
        let flat = n[1].abs() > 0.99;
        let (u, v) = if flat {
            ([1.0, 0.0, 0.0], [0.0, 0.0, -1.0])
        } else {
            let u = cross([0.0, 1.0, 0.0], n);
            let ul = dot(u, u).sqrt();
            let u = scale(u, 1.0 / ul);
            (u, cross(n, u))
        };
        let key = (
            fixed(n[0], 100.0),
            fixed(n[1], 100.0),
            fixed(n[2], 100.0),
            fixed(dot(n, a), 20.0),
        );
        let at_plane = match planes.iter().position(|p| p.0 == key) {
            Some(k) => k,
            None => {
                planes.push((key, flat, Vec::new()));
                planes.len() - 1
            }
        };
        for (k, p) in [a, b, c].into_iter().enumerate() {
            planes[at_plane].2.push((dot(p, u), dot(p, v), t * 3 + k));
        }
    }
    for (_, flat, points) in planes {
        let lo_u = points.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
        let hi_u = points.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
        let lo_v = points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
        let hi_v = points.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
        for (x, y, i) in points {
            corners[i].edge = [x - lo_u, hi_u - x, y - lo_v, hi_v - y].map(|d| d as f32);
            corners[i].edge_on = if flat { 0.5 } else { 1.0 };
        }
    }
}

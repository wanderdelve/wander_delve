//! A slab as triangles (the old client's `slabGeometry` in `render/slabMeshes.js`): its top and
//! bottom faces, holes left out, and its sides round the outline and each hole, each triangle
//! facing out with its own flat normal. Across the top and bottom a picture lies by the outline's
//! own [u, v]; round the sides, by the distance along the outline and down from the top.

use bytemuck::{Pod, Zeroable};
use wanderdelve_ground::Slab;

/// A corner of a slab's triangle, as the slab shader reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct SlabVertex {
    /// Continent feet.
    pub at: [f32; 3],
    /// Its picture's layer.
    pub layer: u32,
    pub normal: [f32; 3],
    /// Where it is across its picture, in copies of it.
    pub uv: [f32; 2],
    pub pad: [f32; 3],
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

/// Adds slab `slab`'s triangles to `out`, wearing picture `layer`, which spans `feet`.
pub fn slab_mesh(slab: &Slab, layer: u32, feet: f64, out: &mut Vec<SlabVertex>) {
    let n = slab.up();
    let down = scale(n, -slab.thickness);
    let loops: Vec<&[[f64; 2]]> = std::iter::once(slab.outline.as_slice())
        .chain(slab.holes.iter().map(Vec::as_slice))
        .collect();
    let tops: Vec<Vec<V3>> = loops.iter().map(|l| slab.face(l)).collect();
    let mut add_triangle = |corners: [V3; 3], flat: [[f64; 2]; 3], facing: V3| {
        triangle(out, corners, flat, facing, layer, feet);
    };
    // The faces, holes left out: the triangles' corners count on through the holes' corners.
    let flat: Vec<[f64; 2]> = loops.iter().flat_map(|l| l.iter().copied()).collect();
    let top: Vec<V3> = tops.iter().flatten().copied().collect();
    let bottom: Vec<V3> = top.iter().map(|&p| add(p, down)).collect();
    let coords: Vec<f64> = flat.iter().flat_map(|p| [p[0], p[1]]).collect();
    let mut holes = Vec::new();
    let mut start = slab.outline.len();
    for hole in &slab.holes {
        holes.push(start);
        start += hole.len();
    }
    let triangles = earcutr::earcut(&coords, &holes, 2).unwrap_or_default();
    for t in triangles.as_chunks::<3>().0 {
        let uv = [flat[t[0]], flat[t[1]], flat[t[2]]];
        add_triangle([top[t[0]], top[t[1]], top[t[2]]], uv, n);
        add_triangle([bottom[t[0]], bottom[t[1]], bottom[t[2]]], uv, scale(n, -1.0));
    }
    // The sides round the outline face out, and round each hole, into it.
    for (k, ring) in tops.iter().enumerate() {
        let mut turning = [0.0; 3];
        for (i, &p) in ring.iter().enumerate() {
            turning = add(turning, cross(p, ring[(i + 1) % ring.len()]));
        }
        let sign = (if dot(turning, n) >= 0.0 { 1.0 } else { -1.0 }) * if k > 0 { -1.0 } else { 1.0 };
        let mut along = 0.0;
        for (i, &p) in ring.iter().enumerate() {
            let q = ring[(i + 1) % ring.len()];
            let length = dot(sub(q, p), sub(q, p)).sqrt();
            let facing = scale(cross(sub(q, p), n), sign);
            let (pb, qb) = (add(p, down), add(q, down));
            let (s0, s1, t) = (along, along + length, slab.thickness);
            add_triangle([p, q, qb], [[s0, 0.0], [s1, 0.0], [s1, -t]], facing);
            add_triangle([p, qb, pb], [[s0, 0.0], [s1, -t], [s0, -t]], facing);
            along += length;
        }
    }
}

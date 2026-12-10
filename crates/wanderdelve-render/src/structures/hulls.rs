//! A ship's hull (the old client's `hullFaces`): its planking, the skin of facets its stock shape
//! gives, lit smooth but at creases sharper than CREASE_DEG, outside in its theme's outside walls
//! and its inside its planking's thickness in, in its inside walls, with a cap along the sheer.

use std::collections::HashMap;

use serde_json::Value;
use wanderdelve_ground::{StructureHull, hull_facets, hull_thickness};

use crate::slabs::mesh::{V3, add, cross, dot, scale, sub};
use crate::structures::faces::Faces;

/// A crease sharper than this many degrees is lit as one.
const CREASE_DEG: f64 = 40.0;

fn unit(v: V3) -> V3 {
    let l = dot(v, v).sqrt();
    if l < 1e-9 { [0.0; 3] } else { scale(v, 1.0 / l) }
}

/// A corner, rounded so facets that share it find it.
type Key = [i64; 3];

fn key(p: V3) -> Key {
    p.map(|v| (v * 1e4).round() as i64)
}

/// A hull's faces, `outside` and `inside` its planking's.
pub fn hull_faces(faces: &mut Faces, hull: &StructureHull, outside: &Value, inside: &Value) {
    let tris = hull_facets(hull);
    let t = hull_thickness(hull);
    // Each facet's normal, as long as twice its area.
    let flat: Vec<V3> = tris
        .iter()
        .map(|[a, b, c]| cross(sub(*b, *a), sub(*c, *a)))
        .collect();
    let mut at: HashMap<Key, Vec<usize>> = HashMap::new();
    for (k, tri) in tris.iter().enumerate() {
        for p in tri {
            at.entry(key(*p)).or_default().push(k);
        }
    }
    let cos = CREASE_DEG.to_radians().cos();
    // A corner's normal on facet k: the facets there turned under CREASE_DEG from it, by area.
    let normal_at = |p: V3, k: usize| {
        let own = unit(flat[k]);
        unit(
            at[&key(p)]
                .iter()
                .filter(|&&j| dot(unit(flat[j]), own) >= cos)
                .fold([0.0; 3], |s, &j| add(s, flat[j])),
        )
    };
    // How far in the planking's inside is at a corner: along every facet there, so its facets meet.
    let inner = |p: V3| {
        let n = unit(at[&key(p)].iter().fold([0.0; 3], |s, &j| add(s, flat[j])));
        sub(p, scale(n, t))
    };
    for (k, tri) in tris.iter().enumerate() {
        let n = unit(flat[k]);
        let uv = |p: V3| {
            if n[1].abs() > 0.7 {
                [p[0], p[2]]
            } else {
                [p[0], p[1]]
            }
        };
        let normals = tri.map(|p| normal_at(p, k));
        faces.smooth_tri(outside, *tri, tri.map(uv), normals, true);
        faces.smooth_tri(
            inside,
            tri.map(inner),
            tri.map(uv),
            normals.map(|v| scale(v, -1.0)),
            false,
        );
    }
    // The cap: along each edge only one facet has, its top along the sheer.
    let mut uses: HashMap<(Key, Key), Vec<(V3, V3)>> = HashMap::new();
    for tri in &tris {
        for i in 0..3 {
            let (p, q) = (tri[i], tri[(i + 1) % 3]);
            let (a, b) = (key(p), key(q));
            uses.entry(if a < b { (a, b) } else { (b, a) })
                .or_default()
                .push((p, q));
        }
    }
    for list in uses.values() {
        if let [(p, q)] = list.as_slice() {
            let length = (q[0] - p[0]).hypot(q[2] - p[2]);
            faces.quad(
                outside,
                [*p, *q, inner(*q), inner(*p)],
                [[0.0, 0.0], [length, 0.0], [length, t], [0.0, t]],
                [0.0, 1.0, 0.0],
            );
        }
    }
}

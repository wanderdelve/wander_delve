//! Sloped roofs (the old client's `slopedRoofFaces` and `endWallFaces`): each face of a roof's shape
//! from its underside up its thickness, its picture laid along the slope, with a rim round the grown
//! outline, and a gable's or shed's end walls up from its eaves to its underside.

use serde_json::Value;
use wanderdelve_ground::{RoofEnd, RoofShape, height_on};

use crate::slabs::mesh::{V3, cross, dot, scale};
use crate::structures::faces::Faces;
use crate::structures::walls::left_of;

const EPS: f64 = 1e-9;
/// How far an end wall reaches down into the wall under it, so no crack shows between them.
const SEAM_FT: f64 = 0.05;

/// How far a point is from the nearest edge of a ring.
fn gap_to(ring: &[[f64; 2]], [x, z]: [f64; 2]) -> f64 {
    let mut best = f64::INFINITY;
    for (n, &a) in ring.iter().enumerate() {
        let b = ring[(n + 1) % ring.len()];
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let l2 = dx * dx + dz * dz;
        let t = if l2 > 0.0 {
            (((x - a[0]) * dx + (z - a[1]) * dz) / l2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        best = best.min((x - a[0] - dx * t).hypot(z - a[1] - dz * t));
    }
    best
}

fn middle_of(ring: &[[f64; 2]]) -> [f64; 2] {
    let n = ring.len() as f64;
    ring.iter()
        .fold([0.0, 0.0], |c, p| [c[0] + p[0] / n, c[1] + p[1] / n])
}

/// A sloped roof's faces, wearing `surface`, its end walls wearing `outside` away from the roof's
/// middle and `inside` toward it, standing from `y`, its eaves.
pub fn sloped_roof_faces(
    faces: &mut Faces,
    shape: &RoofShape,
    y: f64,
    surface: &Value,
    outside: &Value,
    inside: &Value,
) {
    let t = shape.thickness;
    let centre = middle_of(&shape.out);
    for face in &shape.faces {
        let (points, plane) = (&face.points, face.plane);
        // Its picture: across the slope, and up it as far as it runs.
        let g = plane[0].hypot(plane[1]);
        let up = if g > EPS {
            [plane[0] / g, plane[1] / g]
        } else {
            [0.0, 1.0]
        };
        let stretch = (1.0 + g * g).sqrt();
        let uv = |[x, z]: [f64; 2]| [x * up[1] - z * up[0], (x * up[0] + z * up[1]) * stretch];
        let v3 = |p: [f64; 2], lift: f64| -> V3 { [p[0], height_on(plane, p[0], p[1]) + lift, p[1]] };
        let normal = [-plane[0], 1.0, -plane[1]];
        // Its top and its underside are a light face each, along its slope.
        let n = scale(normal, 1.0 / dot(normal, normal).sqrt());
        let across = [up[1], 0.0, -up[0]];
        for (lift, sign) in [(t, 1.0), (0.0, -1.0)] {
            if let Some(&first) = points.first() {
                faces.face(
                    v3(first, lift),
                    across,
                    scale(cross(n, across), sign),
                    scale(n, sign),
                );
            }
            for k in 1..points.len().saturating_sub(1) {
                let tri = [points[0], points[k], points[k + 1]];
                faces.tri(
                    surface,
                    tri.map(|p| v3(p, lift)),
                    tri.map(uv),
                    normal.map(|v| v * sign),
                );
            }
            faces.end_face();
        }
        // Its rim, where its edge is on the grown outline.
        for (k, &p) in points.iter().enumerate() {
            let q = points[(k + 1) % points.len()];
            let middle = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
            if gap_to(&shape.out, middle) > 1e-4 {
                continue;
            }
            let length = (q[0] - p[0]).hypot(q[1] - p[1]);
            if length < EPS {
                continue;
            }
            let out = [(q[1] - p[1]) / length, -(q[0] - p[0]) / length];
            let away = (middle[0] - centre[0]) * out[0] + (middle[1] - centre[1]) * out[1];
            let facing = if away >= 0.0 {
                [out[0], 0.0, out[1]]
            } else {
                [-out[0], 0.0, -out[1]]
            };
            faces.quad(
                surface,
                [v3(p, 0.0), v3(q, 0.0), v3(q, t), v3(p, t)],
                [[0.0, 0.0], [length, 0.0], [length, t], [0.0, t]],
                facing,
            );
        }
    }
    for end in &shape.ends {
        end_wall_faces(faces, end, y - SEAM_FT, t / 2.0, centre, outside, inside);
    }
}

/// An end wall up a roof's edge from `y` to its underside, `half` ft either side of the edge,
/// `outside` on the side away from the roof's `middle` and `inside` on the other.
fn end_wall_faces(
    faces: &mut Faces,
    end: &RoofEnd,
    y: f64,
    half: f64,
    middle: [f64; 2],
    outside: &Value,
    inside: &Value,
) {
    let (from, to, profile) = (end.from, end.to, &end.profile);
    let length = (to[0] - from[0]).hypot(to[1] - from[1]);
    if length < EPS || profile.is_empty() {
        return;
    }
    let way = [(to[0] - from[0]) / length, (to[1] - from[1]) / length];
    let left = left_of(way);
    let left_out = (from[0] - middle[0]) * left[0] + (from[1] - middle[1]) * left[1] >= 0.0;
    let at = |along: f64, side: f64, h: f64| -> V3 {
        [
            from[0] + way[0] * along + left[0] * half * side,
            h,
            from[1] + way[1] * along + left[1] * half * side,
        ]
    };
    // Upright strips under each step of the profile, so a long one's pieces aren't lost.
    for side in [1.0, -1.0] {
        let surface = if (side == 1.0) == left_out {
            outside
        } else {
            inside
        };
        // Each side is one light face.
        let n = [left[0] * side, 0.0, left[1] * side];
        let u = [way[0], 0.0, way[1]];
        faces.face(at(0.0, side, y), u, cross(n, u), n);
        for w in profile.windows(2) {
            let ([a, ha], [b, hb]) = (w[0], w[1]);
            if b - a < EPS {
                continue;
            }
            for p in [[[a, y], [b, y], [b, hb]], [[a, y], [b, hb], [a, ha]]] {
                faces.tri(surface, p.map(|[a, h]| at(a, side, h)), p, n);
            }
        }
        faces.end_face();
    }
    for w in profile.windows(2) {
        let ([a, h], [b, hb]) = (w[0], w[1]);
        faces.quad(
            outside,
            [at(a, 1.0, h), at(b, 1.0, hb), at(b, -1.0, hb), at(a, -1.0, h)],
            [[a, half], [b, half], [b, -half], [a, -half]],
            [0.0, 1.0, 0.0],
        );
    }
    faces.quad(
        outside,
        [
            at(0.0, 1.0, y),
            at(length, 1.0, y),
            at(length, -1.0, y),
            at(0.0, -1.0, y),
        ],
        [[0.0, half], [length, half], [length, -half], [0.0, -half]],
        [0.0, -1.0, 0.0],
    );
    let last = profile[profile.len() - 1][1];
    for (a, h, out) in [(0.0, profile[0][1], -1.0), (length, last, 1.0)] {
        if h - y > EPS {
            faces.quad(
                outside,
                [at(a, 1.0, y), at(a, -1.0, y), at(a, -1.0, h), at(a, 1.0, h)],
                [[half, y], [-half, y], [-half, h], [half, h]],
                [way[0] * out, 0.0, way[1] * out],
            );
        }
    }
}

//! Pieces set along and in a wall (the old client's `along`, `onFace`, `wallPiece` and
//! `headCurve`): trim and bars along its line, boxes on its face, flat pieces cut to a shape in it,
//! and the curves of arched heads.

use serde_json::Value;

use crate::slabs::mesh::V3;
use crate::structures::faces::Faces;
use crate::structures::shapes::{prism, twice_area};
use crate::structures::walls::{Line, left_of};

const EPS: f64 = 1e-9;
/// About how long each straight run round an arc is.
const ARC_STEP_FT: f64 = 1.0;
/// The short runs up each side of an arch.
const HEAD_STEPS: usize = 8;

/// A point s ft along a line, `off` ft off it to the left.
pub fn off_line(line: &Line, s: f64, off: f64) -> [f64; 2] {
    let (p, l) = (line.point_at(s), left_of(line.way_at(s)));
    [p[0] + l[0] * off, p[1] + l[1] * off]
}

/// A piece of trim along a line from s0 to s1 ft, from `off0` to `off1` ft off it to the left
/// (less than 0 to the right), from `bottom` up to `top`, in short runs round an arc.
pub fn along(
    faces: &mut Faces,
    surface: &Value,
    line: &Line,
    (s0, s1): (f64, f64),
    (off0, off1): (f64, f64),
    bottom: f64,
    top: f64,
) {
    let steps = if line.arc() {
        ((s1 - s0) / ARC_STEP_FT).ceil().max(1.0) as usize
    } else {
        1
    };
    for n in 0..steps {
        let a = s0 + (s1 - s0) * n as f64 / steps as f64;
        let b = s0 + (s1 - s0) * (n + 1) as f64 / steps as f64;
        let ring = vec![
            off_line(line, a, off0),
            off_line(line, b, off0),
            off_line(line, b, off1),
            off_line(line, a, off1),
        ];
        prism(faces, surface, &[vec![ring]], top, top - bottom);
    }
}

/// A box on a wall's face: its front the four [s, y] corners `quad`, along the line and up, from
/// `off0` to `off1` ft off it to the left (less than 0 to the right). A brace's is slanted.
pub fn on_face(
    faces: &mut Faces,
    surface: &Value,
    line: &Line,
    quad: [[f64; 2]; 4],
    (off0, off1): (f64, f64),
) {
    let at = |[s, y]: [f64; 2], off: f64| -> V3 {
        let [x, z] = off_line(line, s, off);
        [x, y, z]
    };
    let front = quad.map(|q| at(q, off1));
    let back = quad.map(|q| at(q, off0));
    let mut mid = [0.0; 3];
    for p in front.iter().chain(&back) {
        for k in 0..3 {
            mid[k] += p[k] / 8.0;
        }
    }
    let away = |pts: &[V3; 4]| -> V3 {
        std::array::from_fn(|k| pts.iter().map(|p| p[k]).sum::<f64>() / 4.0 - mid[k])
    };
    faces.quad(surface, front, quad, away(&front));
    for n in 0..4 {
        let m = (n + 1) % 4;
        let side = [back[n], back[m], front[m], front[n]];
        let flat = [
            quad[n],
            quad[m],
            [quad[m][0], quad[m][1] + 0.3],
            [quad[n][0], quad[n][1] + 0.3],
        ];
        faces.quad(surface, side, flat, away(&side));
    }
}

/// A flat piece set in a wall along its line: `ring`, [s, y] points round it, from `off0` to `off1`
/// ft off the line to the left, its faces in `front` (the left one) and `back`, and its edges for
/// which `edged(k)` (from point k to the next) facing out of it in `edge`.
#[allow(clippy::too_many_arguments)]
pub fn wall_piece(
    faces: &mut Faces,
    line: &Line,
    ring: &[[f64; 2]],
    (off0, off1): (f64, f64),
    front: &Value,
    back: &Value,
    edge: &Value,
    edged: &dyn Fn(usize) -> bool,
) {
    let at = |[s, y]: [f64; 2], off: f64| -> V3 {
        let [x, z] = off_line(line, s, off);
        [x, y, z]
    };
    let area = twice_area(ring);
    if area.abs() < EPS {
        return;
    }
    let coords: Vec<f64> = ring.iter().flat_map(|p| [p[0], p[1]]).collect();
    let tris = earcutr::earcut(&coords, &[], 2).unwrap_or_default();
    for (off, surface, sign) in [(off0.max(off1), front, 1.0), (off0.min(off1), back, -1.0)] {
        for t in tris.as_chunks::<3>().0 {
            let p = [ring[t[0]], ring[t[1]], ring[t[2]]];
            let mid = (p[0][0] + p[1][0] + p[2][0]) / 3.0;
            let l = left_of(line.way_at(mid));
            faces.tri(surface, p.map(|q| at(q, off)), p, [l[0] * sign, 0.0, l[1] * sign]);
        }
    }
    let turn = area.signum();
    for (k, &[s0, y0]) in ring.iter().enumerate() {
        if !edged(k) {
            continue;
        }
        let [s1, y1] = ring[(k + 1) % ring.len()];
        let length = (s1 - s0).hypot(y1 - y0);
        if length < EPS {
            continue;
        }
        // Out of the ring, in [s, y], then into the world.
        let (ns, ny) = ((y1 - y0) / length * turn, -(s1 - s0) / length * turn);
        let way = line.way_at((s0 + s1) / 2.0);
        faces.quad(
            edge,
            [
                at([s0, y0], off0),
                at([s1, y1], off0),
                at([s1, y1], off1),
                at([s0, y0], off1),
            ],
            [
                [0.0, 0.0],
                [length, 0.0],
                [length, off1 - off0],
                [0.0, off1 - off0],
            ],
            [way[0] * ns, ny, way[1] * ns],
        );
    }
}

/// The curve under an arched head: its [s, y] points from its left foot up over to its right, the
/// index of its crown, and the height it springs from.
#[derive(Debug, Clone, PartialEq)]
pub struct Head {
    pub points: Vec<[f64; 2]>,
    pub crown: usize,
    pub spring: f64,
}

/// The curve under an arched opening's head, from its left foot `a` up over to its right foot `b`
/// ft along its wall, its crown at `high`; or None for a flat head. A round head is half a circle,
/// or less of a wider one where the opening's too short for that, rising at most half its height; a
/// pointed one is two arcs meeting at a point, rising as high as an even-sided triangle's would, or
/// straight sides where there isn't room.
pub fn head_curve(head: &str, a: f64, b: f64, high: f64, height: f64) -> Option<Head> {
    if head != "round" && head != "pointed" {
        return None;
    }
    let c = (b - a) / 2.0;
    let mid = a + c;
    if c <= EPS {
        return None;
    }
    if head == "round" {
        let r = c.min(height / 2.0);
        let big = (c * c + r * r) / (2.0 * r);
        let reach = (c / big).min(1.0).asin();
        let points = (0..=2 * HEAD_STEPS)
            .map(|k| {
                let t = -reach + 2.0 * reach * k as f64 / (2 * HEAD_STEPS) as f64;
                [mid + big * t.sin(), high - big + big * t.cos()]
            })
            .collect();
        return Some(Head {
            points,
            crown: HEAD_STEPS,
            spring: high - r,
        });
    }
    let r = (c * 3f64.sqrt()).min(height / 2.0);
    let spring = high - r;
    if r <= c + EPS {
        return Some(Head {
            points: vec![[a, spring], [mid, high], [b, spring]],
            crown: 1,
            spring,
        });
    }
    // Each side an arc round a centre on the spring line, through its foot and the crown.
    let big = (c * c + r * r) / (2.0 * c);
    let top = ((c - big) / big).acos();
    let left: Vec<[f64; 2]> = (0..=HEAD_STEPS)
        .map(|k| {
            let t = std::f64::consts::PI - (std::f64::consts::PI - top) * k as f64 / HEAD_STEPS as f64;
            [a + big + big * t.cos(), spring + big * t.sin()]
        })
        .collect();
    let right = left[..HEAD_STEPS].iter().rev().map(|&[s, y]| [2.0 * mid - s, y]);
    Some(Head {
        points: left.iter().copied().chain(right).collect(),
        crown: HEAD_STEPS,
        spring,
    })
}

/// The unit way out of the opening at each point of a head's curve, in [s, y]: up and away from
/// its middle, square to the curve.
pub fn out_of_head(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    (0..points.len())
        .map(|k| {
            let (q0, q1) = (points[k.saturating_sub(1)], points[(k + 1).min(points.len() - 1)]);
            let (ds, dy) = (q1[0] - q0[0], q1[1] - q0[1]);
            let l = ds.hypot(dy);
            let l = if l > 0.0 { l } else { 1.0 };
            [-dy / l, ds / l]
        })
        .collect()
}

/// How high a head's curve is `s` ft along its wall, or `high` off it or with no curve.
pub fn head_at(curve: Option<&Head>, s: f64, high: f64) -> f64 {
    let Some(curve) = curve else {
        return high;
    };
    for w in curve.points.windows(2) {
        let ([s0, y0], [s1, y1]) = (w[0], w[1]);
        if s >= s0.min(s1) && s <= s0.max(s1) {
            return if s1 == s0 {
                y0.max(y1)
            } else {
                y0 + (y1 - y0) * (s - s0) / (s1 - s0)
            };
        }
    }
    curve.spring
}

/// Where a head's curve is `y` ft up, either side: the stretch of the opening under it.
pub fn head_span(curve: Option<&Head>, a: f64, b: f64, y: f64) -> (f64, f64) {
    let Some(curve) = curve else {
        return (a, b);
    };
    if y <= curve.spring {
        return (a, b);
    }
    let points = &curve.points;
    let cross = |from: usize, to: usize| -> f64 {
        let mut k = from;
        while k != to {
            let next = if to > from { k + 1 } else { k - 1 };
            let ([s0, y0], [s1, y1]) = (points[k], points[next]);
            if (y0 - y) * (y1 - y) <= 0.0 && y1 != y0 {
                return s0 + (s1 - s0) * (y - y0) / (y1 - y0);
            }
            k = next;
        }
        points[curve.crown][0]
    };
    (cross(0, curve.crown), cross(points.len() - 1, curve.crown))
}

//! Sloped roofs (the old client's `slopedRoofFaces` and `endWallFaces`): each face of a roof's shape
//! from its underside up its thickness, its picture laid along the slope, with a rim round the grown
//! outline, and a gable's or shed's end walls up from its eaves to its underside.

use serde_json::Value;
use wanderdelve_ground::{RoofEnd, RoofFace, RoofShape, StructureRoof, height_on};

use crate::slabs::mesh::{V3, add, cross, dot, scale};
use crate::structures::faces::Faces;
use crate::structures::pieces::on_face;
use crate::structures::themes::Frame;
use crate::structures::walls::{Line, left_of};

const EPS: f64 = 1e-9;
/// How far an end wall reaches down into the wall under it, so no crack shows between them.
const SEAM_FT: f64 = 0.05;
/// Degrees a kicked roof's eaves slope at, unless it says.
const KICK_PITCH: f64 = 15.0;
/// How far apart a lifted roof's face is cut, along its ridge and up its slope.
const LIFT_CELL_FT: f64 = 4.0;
/// How far apart an upswept roof's face is cut, so its corners curve.
const UPSWEEP_CELL_FT: f64 = 2.0;

fn dot2(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn span(xs: impl Iterator<Item = f64>) -> (f64, f64) {
    xs.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| {
        (lo.min(x), hi.max(x))
    })
}

/// How far a sloped roof's drawn faces are lifted off their planes, by its `sag` and `kick`. Its
/// ridge dips `sag` ft at its middle along the ridge, less toward the eaves, which stay. Over the
/// `kick` ft of slope above its eaves, the slope eases to `kickPitch`°, so they turn up, or roll
/// down where that's steeper than the roof, as thatch does. The kick reaches no further in than the
/// overhang, so the roof still meets its walls' tops. At each outside corner of its grown outline
/// its eaves rise `upsweep` ft, easing back to none `reach` ft from the corner, the same on every
/// face there, so its hips stay closed. Only drawn: walking keeps the planes.
struct RoofLift {
    ridge: [f64; 2],
    along: (f64, f64),
    sag: f64,
    kick: f64,
    kick_rise: f64,
    upsweep: f64,
    reach: f64,
    corners: Vec<[f64; 2]>,
    /// Each face's lowest and highest underside.
    spans: Vec<(f64, f64)>,
    eaves: f64,
}

impl RoofLift {
    fn of(roof: &StructureRoof, shape: &RoofShape) -> Option<RoofLift> {
        let kick = roof.kick.min(roof.overhang).max(0.0);
        let upsweep = roof.upsweep.max(0.0);
        if roof.sag == 0.0 && kick == 0.0 && upsweep == 0.0 {
            return None;
        }
        let (sin, cos) = roof.ridge.to_radians().sin_cos();
        let ridge = [cos, sin];
        let spans: Vec<_> = shape
            .faces
            .iter()
            .map(|f| span(f.points.iter().map(|p| height_on(f.plane, p[0], p[1]))))
            .collect();
        Some(RoofLift {
            ridge,
            along: span(shape.out.iter().map(|&p| dot2(p, ridge))),
            sag: roof.sag,
            kick,
            kick_rise: roof.kick_pitch.unwrap_or(KICK_PITCH).to_radians().tan(),
            upsweep,
            reach: roof
                .upsweep_reach
                .filter(|&r| r > 0.0)
                .unwrap_or((roof.overhang * 3.0).max(4.0)),
            corners: outside_corners(&shape.out),
            eaves: spans.iter().map(|s| s.0).fold(f64::INFINITY, f64::min),
            spans,
        })
    }

    fn slope(face: &RoofFace) -> f64 {
        face.plane[0].hypot(face.plane[1])
    }

    /// Whether face `k` is kicked: it starts at the eaves and isn't already at the kick's pitch.
    fn kicked(&self, k: usize, face: &RoofFace) -> bool {
        self.kick > 0.0
            && (Self::slope(face) - self.kick_rise).abs() > 1e-6
            && self.spans[k].0 - self.eaves < 0.5
    }

    /// How far face `k` is lifted at `p`.
    fn lift(&self, k: usize, face: &RoofFace, p: [f64; 2]) -> f64 {
        let h = height_on(face.plane, p[0], p[1]);
        let (low, high) = self.spans[k];
        let g = Self::slope(face);
        let mut rise = 0.0;
        if self.kicked(k, face) {
            let u = (h - low) / g;
            if u < self.kick {
                rise += (self.kick - u) * (g - self.kick_rise);
            }
        }
        let (t0, t1) = self.along;
        if self.sag != 0.0 && high - low > EPS && t1 - t0 > EPS {
            let t = (dot2(p, self.ridge) - t0) / (t1 - t0);
            rise -= self.sag * 4.0 * t * (1.0 - t) * ((h - low) / (high - low));
        }
        rise + self.swept(p)
    }

    /// How far the upsweep lifts the roof at `p`: most at a corner, easing to none `reach` ft off,
    /// curving up as it nears.
    fn swept(&self, p: [f64; 2]) -> f64 {
        if self.upsweep <= 0.0 {
            return 0.0;
        }
        self.corners
            .iter()
            .map(|c| {
                let w = (1.0 - (p[0] - c[0]).hypot(p[1] - c[1]) / self.reach).max(0.0);
                self.upsweep * w * w
            })
            .fold(0.0, f64::max)
    }

    /// How far the roof is lifted at `p` on its lowest face there, as an end wall under it meets it.
    fn lift_at(&self, shape: &RoofShape, p: [f64; 2]) -> f64 {
        let under = |f: &RoofFace| height_on(f.plane, p[0], p[1]);
        shape
            .faces
            .iter()
            .enumerate()
            .min_by(|a, b| under(a.1).total_cmp(&under(b.1)))
            .map_or(0.0, |(k, f)| self.lift(k, f, p))
    }

    /// Face `k`'s triangles, cut finely enough to follow the lift: a grid of cells LIFT_CELL_FT
    /// across, across the slope and up it, with a cut along the kick's crease so it stays
    /// sharp. Lift is even along a cell's sides, so it bends only at their lines.
    fn cells(&self, k: usize, face: &RoofFace) -> Vec<[[f64; 2]; 3]> {
        let g = Self::slope(face);
        let mut lines = vec![];
        if g <= EPS {
            lines.push((self.ridge, vec![]));
            lines.push(([-self.ridge[1], self.ridge[0]], vec![]));
        } else {
            let up = [face.plane[0] / g, face.plane[1] / g];
            // Across its slope and up it: on a hip's end, its ridge runs up it.
            lines.push(([-up[1], up[0]], vec![]));
            let low = span(face.points.iter().map(|&p| dot2(p, up))).0;
            lines.push((
                up,
                if self.kicked(k, face) {
                    vec![low + self.kick]
                } else {
                    vec![]
                },
            ));
        }
        let mut pieces = vec![face.points.clone()];
        for (way, extra) in lines {
            let (d0, d1) = span(face.points.iter().map(|&p| dot2(p, way)));
            let cell = if self.upsweep > 0.0 {
                UPSWEEP_CELL_FT
            } else {
                LIFT_CELL_FT
            };
            let count = ((d1 - d0) / cell).round().max(1.0) as usize;
            let mut cuts: Vec<f64> = (1..count)
                .map(|n| d0 + (d1 - d0) * n as f64 / count as f64)
                .collect();
            cuts.extend(extra);
            cuts.retain(|&d| d > d0 + EPS && d < d1 - EPS);
            cuts.sort_by(f64::total_cmp);
            pieces = pieces
                .iter()
                .flat_map(|piece| sliced(piece, way, &cuts))
                .collect();
        }
        pieces
            .iter()
            .flat_map(|piece| (1..piece.len() - 1).map(|n| [piece[0], piece[n], piece[n + 1]]))
            .collect()
    }
}

/// The corners of `ring` that point out of it, whichever way round it runs, turning by 3° or more.
fn outside_corners(ring: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let n = ring.len();
    if n < 3 {
        return Vec::new();
    }
    let area: f64 = (0..n)
        .map(|k| {
            let (a, b) = (ring[k], ring[(k + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    (0..n)
        .filter(|&k| {
            let (a, b, c) = (ring[(k + n - 1) % n], ring[k], ring[(k + 1) % n]);
            let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
            let lengths = u[0].hypot(u[1]) * v[0].hypot(v[1]);
            // A real turn, not a point along a straight edge.
            lengths > EPS && (u[0] * v[1] - u[1] * v[0]) / lengths * area.signum() > 0.05
        })
        .map(|k| ring[k])
        .collect()
}

/// A convex polygon cut at each of `cuts`, sorted, along `way`: the pieces between them.
fn sliced(points: &[[f64; 2]], way: [f64; 2], cuts: &[f64]) -> Vec<Vec<[f64; 2]>> {
    let keep = |poly: &[[f64; 2]], d: f64, side: f64| {
        let mut out = Vec::new();
        for (k, &p) in poly.iter().enumerate() {
            let q = poly[(k + 1) % poly.len()];
            let (sp, sq) = ((dot2(p, way) - d) * side, (dot2(q, way) - d) * side);
            if sp >= 0.0 {
                out.push(p);
            }
            if (sp < 0.0) != (sq < 0.0) && (sp - sq).abs() > 1e-12 {
                let f = sp / (sp - sq);
                out.push([p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f]);
            }
        }
        out
    };
    let mut pieces = Vec::new();
    let mut rest = points.to_vec();
    for &d in cuts {
        let below = keep(&rest, d, -1.0);
        if below.len() >= 3 {
            pieces.push(below);
        }
        rest = keep(&rest, d, 1.0);
    }
    if rest.len() >= 3 {
        pieces.push(rest);
    }
    pieces
}

/// End wall `end` following a lifted roof: its profile looked at every foot along it.
fn lifted_end(end: &RoofEnd, lift_at: &dyn Fn([f64; 2]) -> f64) -> RoofEnd {
    let (from, to) = (end.from, end.to);
    let length = (to[0] - from[0]).hypot(to[1] - from[1]);
    let mut points = end.profile.clone();
    points.sort_by(|p, q| p[0].total_cmp(&q[0]));
    let Some(&[_, last]) = points.last() else {
        return end.clone();
    };
    let plain = |a: f64| {
        for w in points.windows(2) {
            let ([a0, h0], [a1, h1]) = (w[0], w[1]);
            if a >= a0 - EPS && a <= a1 + EPS {
                return if a1 - a0 < EPS {
                    h0.max(h1)
                } else {
                    h0 + (h1 - h0) * (a - a0) / (a1 - a0)
                };
            }
        }
        last
    };
    let steps = length.ceil().max(2.0) as usize;
    let mut along: Vec<f64> = (0..=steps).map(|k| length * k as f64 / steps as f64).collect();
    along.extend(points.iter().map(|p| p[0]));
    along.sort_by(f64::total_cmp);
    along.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let at = |a: f64| {
        let f = if length > EPS { a / length } else { 0.0 };
        [from[0] + (to[0] - from[0]) * f, from[1] + (to[1] - from[1]) * f]
    };
    RoofEnd {
        profile: along
            .into_iter()
            .map(|a| [a, plain(a) + lift_at(at(a))])
            .collect(),
        ..end.clone()
    }
}

/// How many lengths a horn's drawn in, and how many sides round it is.
const HORN_STEPS: usize = 12;
const HORN_SIDES: usize = 6;

/// The two ends of a sloped roof's ridge, where its faces are highest: none for a roof that peaks
/// at a point, as a square hip or a cone does.
fn ridge_ends(shape: &RoofShape) -> Option<[[f64; 2]; 2]> {
    let tops: Vec<([f64; 2], f64)> = shape
        .faces
        .iter()
        .flat_map(|f| f.points.iter().map(|&p| (p, height_on(f.plane, p[0], p[1]))))
        .collect();
    let top = tops.iter().map(|t| t.1).fold(f64::NEG_INFINITY, f64::max);
    let ridge: Vec<[f64; 2]> = tops.iter().filter(|t| top - t.1 < 0.01).map(|t| t.0).collect();
    let mut best: Option<([[f64; 2]; 2], f64)> = None;
    for (n, &a) in ridge.iter().enumerate() {
        for &b in &ridge[n + 1..] {
            let d = (b[0] - a[0]).hypot(b[1] - a[1]);
            if best.is_none_or(|(_, far)| d > far) {
                best = Some(([a, b], d));
            }
        }
    }
    best.filter(|(_, d)| *d >= 1.0).map(|(ends, _)| ends)
}

/// A roof's horns, `roof.horns` ft long, wearing `surface`: one at each end of its ridge, rising
/// from its top and curving out along the ridge and up, as a crescent, tapering to a point. Only
/// drawn: nothing stands on them.
pub fn roof_horn_faces(faces: &mut Faces, roof: &StructureRoof, shape: &RoofShape, surface: &Value) {
    let length = roof.horns;
    // A topped roof has no ridge: it's open where it stops.
    if length <= 0.0 || shape.flat || roof.top.is_some() {
        return;
    }
    let Some(ends) = ridge_ends(shape) else {
        return;
    };
    let lifted = RoofLift::of(roof, shape);
    // A gable's or hip's over a convex outline, so its top anywhere is its lowest face's plane.
    let top = |p: [f64; 2]| {
        let plane = shape
            .faces
            .iter()
            .map(|f| height_on(f.plane, p[0], p[1]))
            .fold(f64::INFINITY, f64::min);
        plane + lifted.as_ref().map_or(0.0, |l| l.lift_at(shape, p)) + shape.thickness
    };
    for (at, other) in [(ends[0], ends[1]), (ends[1], ends[0])] {
        let span = (at[0] - other[0]).hypot(at[1] - other[1]);
        let out = [(at[0] - other[0]) / span, (at[1] - other[1]) / span];
        horn(faces, surface, [at[0], top(at), at[1]], out, length);
    }
}

/// One horn from `base`, `length` ft long, curving out along `out` and up.
fn horn(faces: &mut Faces, surface: &Value, base: V3, out: [f64; 2], length: f64) {
    // Its line, out and up in the plane through `out`: from a little inside the roof, out, then
    // up, its tip curling back a little over its foot, as a crescent.
    let controls =
        [[-0.06, -0.06], [0.45, 0.05], [0.8, 0.45], [0.6, 1.0]].map(|[a, u]| [a * length, u * length]);
    let bezier = |t: f64| {
        let w = [
            (1.0 - t).powi(3),
            3.0 * t * (1.0 - t).powi(2),
            3.0 * t * t * (1.0 - t),
            t.powi(3),
        ];
        let [a, u] = (0..4).fold([0.0, 0.0], |c, k| {
            [c[0] + w[k] * controls[k][0], c[1] + w[k] * controls[k][1]]
        });
        [base[0] + out[0] * a, base[1] + u, base[2] + out[1] * a]
    };
    let side: V3 = [-out[1], 0.0, out[0]];
    let thick = (length * 0.09).clamp(0.25, 0.8);
    let rings: Vec<(V3, V3, f64)> = (0..=HORN_STEPS)
        .map(|n| {
            let t = n as f64 / HORN_STEPS as f64;
            let (c, ahead) = (bezier(t), bezier((t + 0.01).min(1.0)));
            let behind = bezier((t - 0.01).max(0.0));
            let way = [ahead[0] - behind[0], ahead[1] - behind[1], ahead[2] - behind[2]];
            let n = cross(way, side);
            let n = scale(n, 1.0 / dot(n, n).sqrt().max(1e-12));
            (c, n, thick * (1.0 - t) + 0.04 * t)
        })
        .collect();
    let round = |k: usize, (c, n, r): (V3, V3, f64)| {
        let a = std::f64::consts::TAU * k as f64 / HORN_SIDES as f64;
        let way = add(scale(side, a.cos()), scale(n, a.sin()));
        (add(c, scale(way, r)), way)
    };
    for w in rings.windows(2) {
        for k in 0..HORN_SIDES {
            let (p0, n0) = round(k, w[0]);
            let (p1, n1) = round(k + 1, w[0]);
            let (q0, m0) = round(k, w[1]);
            let (q1, m1) = round(k + 1, w[1]);
            let (u0, u1) = (k as f64, k as f64 + 1.0);
            faces.smooth_tri(
                surface,
                [p0, p1, q1],
                [[u0, 0.0], [u1, 0.0], [u1, 1.0]],
                [n0, n1, m1],
                true,
            );
            faces.smooth_tri(
                surface,
                [p0, q1, q0],
                [[u0, 0.0], [u1, 1.0], [u0, 1.0]],
                [n0, m1, m0],
                true,
            );
        }
    }
}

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

/// Roof `roof`'s sloped faces, `shape` its shape, wearing `surface`, its end walls wearing
/// `outside` away from the roof's middle and `inside` toward it, standing from its eaves, with a
/// timber frame on their outsides where `frame` gives one and what it wears.
pub fn sloped_roof_faces(
    faces: &mut Faces,
    roof: &StructureRoof,
    shape: &RoofShape,
    surface: &Value,
    (outside, inside): (&Value, &Value),
    frame: Option<(&Frame, &Value)>,
) {
    let t = shape.thickness;
    let centre = middle_of(&shape.out);
    let lifted = RoofLift::of(roof, shape);
    for (k, face) in shape.faces.iter().enumerate() {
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
        let off = |p: [f64; 2]| lifted.as_ref().map_or(0.0, |l| l.lift(k, face, p));
        let v3 =
            |p: [f64; 2], lift: f64| -> V3 { [p[0], height_on(plane, p[0], p[1]) + lift + off(p), p[1]] };
        let tris: Vec<[[f64; 2]; 3]> = match &lifted {
            Some(l) => l.cells(k, face),
            None => (1..points.len().saturating_sub(1))
                .map(|n| [points[0], points[n], points[n + 1]])
                .collect(),
        };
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
            // A lifted roof's top is drawn off its plane, where the day's found, so it's under
            // the open sky.
            if lifted.is_some() && sign > 0.0 {
                faces.under_sky();
            }
            for &tri in &tris {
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
            // Cut every 2 ft under a lifted roof, so it follows the lift.
            let steps = if lifted.is_some() {
                (length / 2.0).ceil().max(1.0) as usize
            } else {
                1
            };
            for n in 0..steps {
                let (f0, f1) = (n as f64 / steps as f64, (n + 1) as f64 / steps as f64);
                let a = [p[0] + (q[0] - p[0]) * f0, p[1] + (q[1] - p[1]) * f0];
                let b = [p[0] + (q[0] - p[0]) * f1, p[1] + (q[1] - p[1]) * f1];
                let (s0, s1) = (length * f0, length * f1);
                faces.quad(
                    surface,
                    [v3(a, 0.0), v3(b, 0.0), v3(b, t), v3(a, t)],
                    [[s0, 0.0], [s1, 0.0], [s1, t], [s0, t]],
                    facing,
                );
            }
        }
    }
    // Under a lifted roof, an end wall reaches up to the roof as it's drawn.
    for end in &shape.ends {
        let end = match &lifted {
            Some(l) => lifted_end(end, &|p| l.lift_at(shape, p)),
            None => end.clone(),
        };
        end_wall_faces(faces, &end, roof.y - SEAM_FT, t / 2.0, centre, outside, inside);
        if let Some((frame, worn)) = frame {
            gable_timbers(faces, &end, roof.y, t / 2.0, centre, frame, worn);
        }
    }
}

/// How high an end wall's profile, sorted along it, is `a` ft along it, or `beyond` past its ends.
fn profile_height(points: &[[f64; 2]], a: f64, beyond: f64) -> f64 {
    for w in points.windows(2) {
        let ([a0, h0], [a1, h1]) = (w[0], w[1]);
        if a >= a0 - EPS && a <= a1 + EPS {
            return if a1 - a0 < EPS {
                h0.max(h1)
            } else {
                h0 + (h1 - h0) * (a - a0) / (a1 - a0)
            };
        }
    }
    beyond
}

/// A gable's timbers on its outside, as its theme's frame has them: a rail along its foot at `y`,
/// bargeboards up under each slope, a collar rail across it, and posts up to the roof's underside.
fn gable_timbers(
    faces: &mut Faces,
    end: &RoofEnd,
    y: f64,
    half: f64,
    middle: [f64; 2],
    frame: &Frame,
    surface: &Value,
) {
    let (from, to) = (end.from, end.to);
    let length = (to[0] - from[0]).hypot(to[1] - from[1]);
    if length < 4.0 {
        return;
    }
    let line = Line::along(wanderdelve_ground::PlanEdge::new(from, to, 0.0));
    let left = left_of(line.way_at(0.0));
    let sign = if (from[0] - middle[0]) * left[0] + (from[1] - middle[1]) * left[1] >= 0.0 {
        1.0
    } else {
        -1.0
    };
    let offs = (sign * (half - 0.05), sign * (half + frame.proud));
    let w = frame.width;
    let mut points = end.profile.clone();
    points.sort_by(|p, q| p[0].total_cmp(&q[0]));
    let height_at = |a: f64| profile_height(&points, a, y);
    let peak = points.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max);
    if peak - y < 3.0 {
        return;
    }
    on_face(
        faces,
        surface,
        &line,
        [[0.0, y], [length, y], [length, y + w], [0.0, y + w]],
        offs,
    );
    // Bargeboards: a timber up under each slope, along the gable's top.
    for p in points.windows(2) {
        let ([a0, h0], [a1, h1]) = (p[0], p[1]);
        if a1 - a0 < EPS || h0.max(h1) - y < w {
            continue;
        }
        let quad = [
            [a0, h0 - w * 1.2],
            [a1, h1 - w * 1.2],
            [a1, h1 + 0.2],
            [a0, h0 + 0.2],
        ];
        on_face(faces, surface, &line, quad, (offs.0, offs.1 + 0.05 * sign));
    }
    // A collar rail across it a little under half way up, as far as the gable reaches there.
    let collar = y + (peak - y) * 0.45;
    let (mut a0, mut a1) = (length, 0.0f64);
    let steps = (length / 0.25).floor() as usize;
    for k in 0..=steps {
        let a = k as f64 * 0.25;
        if height_at(a) >= collar + w {
            (a0, a1) = (a0.min(a), a1.max(a));
        }
    }
    if a1 - a0 > w {
        on_face(
            faces,
            surface,
            &line,
            [[a0, collar], [a1, collar], [a1, collar + w], [a0, collar + w]],
            offs,
        );
    }
    for f in [0.25, 0.5, 0.75] {
        let a = length * f;
        let top = height_at(a - w / 2.0).min(height_at(a + w / 2.0));
        if top - (y + w) > 1.0 {
            let quad = [
                [a - w / 2.0, y + w],
                [a + w / 2.0, y + w],
                [a + w / 2.0, top],
                [a - w / 2.0, top],
            ];
            on_face(faces, surface, &line, quad, offs);
        }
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

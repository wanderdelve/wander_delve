//! Tube sets: a piece of type "tubes", a branching network of swept tubes, such as a tree's trunk
//! and limbs, as the old client keeps them (`world/tubes.js`) and builds them
//! (`render/builtMeshes.js` tubesGeometry). Each tube is a ring at every point, the rings carried
//! along it so they don't twist, each facing halfway between the ways in and out, and its ends
//! capped, but for the start of one growing from another that lies inside its parent or carries
//! on from its end.

use std::f64::consts::TAU;

use glam::DVec3;

/// How near a tube's first point must be to its parent's last for it to fork from the parent's
/// end, carrying on its ring, rather than branch from its side.
const FORK_FT: f64 = 0.25;
/// Tubes thinner than this at an end are left open there.
const CAP_FT: f64 = 0.05;
/// A flat cap's edge distances along the tube: far from any edge.
const FAR_FT: f64 = 99.0;
const POINT_STEP_FT: f64 = 0.1;
const RADIUS_STEP_FT: f64 = 0.01;
const HALF: i32 = 2048;
const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// A tube: the one it grows from, by its place in the set, and its points, [x, y, z, radius].
#[derive(Debug, Clone, PartialEq)]
pub struct Tube {
    pub parent: Option<usize>,
    pub points: Vec<[f64; 4]>,
}

fn digit(c: u8) -> i32 {
    DIGITS.iter().position(|&d| d == c).unwrap_or(0) as i32
}

fn unpack12(s: &[u8], i: usize) -> i32 {
    (digit(s[i]) << 6) | digit(s[i + 1])
}

/// A number as JavaScript's Math.round(v * 100) / 100 leaves it.
fn hundredths(v: f64) -> f64 {
    (v * 100.0 + 0.5).floor() / 100.0
}

/// A tube's packed string as its parent and points, back to the format's steps.
pub fn unpack_tube(text: &str) -> Tube {
    let s = text.as_bytes();
    let head = unpack12(s, 0);
    let points = (2..s.len().saturating_sub(7))
        .step_by(8)
        .map(|i| {
            let c = |k: usize| hundredths(f64::from(unpack12(s, i + k) - HALF) * POINT_STEP_FT);
            [
                c(0),
                c(2),
                c(4),
                hundredths(f64::from(unpack12(s, i + 6)) * RADIUS_STEP_FT),
            ]
        })
        .collect();
    Tube {
        parent: (head > 0).then(|| (head - 1) as usize),
        points,
    }
}

/// How a tube set's section is shaped and built: flat `sides` or round, its `aspect`, built
/// `crude` with fewer sides for far off, and, for a bark, the feet it covers round and along.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Section {
    pub sides: Option<usize>,
    pub aspect: f64,
    pub crude: bool,
    pub bark: [f64; 2],
}

/// One corner: where it is, which way it faces, where it is on the bark, and its distances from
/// its flat face's edges, for flat sides.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TubeCorner {
    pub at: DVec3,
    pub out: DVec3,
    pub uv: [f64; 2],
    pub edge: Option<[f64; 4]>,
}

/// How many sides a tube of a radius has round it.
fn tube_sides(r: f64, crude: bool) -> usize {
    match (crude, r) {
        (false, r) if r >= 1.0 => 12,
        (false, r) if r >= 0.3 => 8,
        (false, _) => 5,
        (true, r) if r >= 1.0 => 6,
        (true, _) => 4,
    }
}

/// three.js's Vector3.normalize, which leaves a zero vector as it is.
fn normalized(v: DVec3) -> DVec3 {
    let l = v.length();
    if l == 0.0 { v } else { v / l }
}

/// The way across a swept path at a point heading `along`, carried on from the way across at the
/// point before, `across`, so it doesn't roll of its own: that way with its part along the path
/// taken out. A path's first point starts it straight up, or east where the path heads nearly
/// straight up or down.
pub(crate) fn carried(across: Option<DVec3>, along: DVec3) -> DVec3 {
    let mut a = across.unwrap_or(if along.y.abs() < 0.9 { DVec3::Y } else { DVec3::X });
    a -= along * a.dot(along);
    if a.length_squared() < 1e-8 {
        a = DVec3::Z.cross(along);
    }
    normalized(a)
}

/// What a tube left behind for those growing from it.
struct Done {
    points: Vec<[f64; 4]>,
    frames: Vec<DVec3>,
    lengths: Vec<f64>,
    repeats: f64,
}

/// Where a tube leaves its parent.
struct Leave {
    off: f64,
    r: f64,
    length: f64,
    frame: DVec3,
    end: bool,
}

/// A tube set's tubes as triangles, three corners each, in the piece's own feet.
pub fn tubes_geometry(texts: &[String], section: Section) -> Vec<TubeCorner> {
    let v = |p: &[f64; 4]| DVec3::new(p[0], p[1], p[2]);
    let aspect = section.aspect;
    let [bark_round, bark_along] = section.bark;
    let mut out: Vec<TubeCorner> = Vec::new();
    let mut done: Vec<Done> = Vec::new();
    for text in texts {
        let Tube { parent, points } = unpack_tube(text);
        if points.is_empty() {
            done.push(Done {
                points,
                frames: Vec::new(),
                lengths: Vec::new(),
                repeats: 1.0,
            });
            continue;
        }
        let widest = points.iter().map(|p| p[3]).fold(f64::NEG_INFINITY, f64::max);
        let sides = section
            .sides
            .unwrap_or_else(|| tube_sides(widest * aspect.max(1.0), section.crude));
        // Corners turned half a side round, so a face looks along the ring's first direction, and
        // pushed out so the faces lie the radius out.
        let (turned, corner) = match section.sides {
            Some(s) => (0.5, 1.0 / (std::f64::consts::PI / s as f64).cos()),
            None => (0.0, 1.0),
        };
        let from = parent.and_then(|p| done.get(p));
        let mut leave: Option<Leave> = None;
        if let Some(from) = from {
            let first = v(&points[0]);
            for i in 0..from.points.len().saturating_sub(1) {
                let (a, b) = (v(&from.points[i]), v(&from.points[i + 1]));
                let span = b - a;
                let t = if span.length_squared() > 0.0 {
                    ((first - a).dot(span) / span.length_squared()).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let off = (a + span * t).distance(first);
                if leave.as_ref().is_some_and(|l| off >= l.off) {
                    continue;
                }
                let r = from.points[i][3] + (from.points[i + 1][3] - from.points[i][3]) * t;
                leave = Some(Leave {
                    off,
                    r,
                    length: from.lengths[i] + (from.lengths[i + 1] - from.lengths[i]) * t,
                    frame: from.frames[if t < 0.5 { i } else { i + 1 }],
                    end: i + 2 == from.points.len() && t == 1.0,
                });
            }
        }
        let forks = leave.as_ref().is_some_and(|l| l.end && l.off <= FORK_FT);
        let hidden = leave.as_ref().is_some_and(|l| l.off + points[0][3] <= l.r * 1.02);
        let repeats = match (forks, from) {
            (true, Some(from)) => from.repeats,
            _ => {
                let mid = points[points.len() / 2][3];
                // Math.round, halves up.
                ((TAU * mid * aspect.max(1.0) / bark_round) + 0.5)
                    .floor()
                    .max(1.0)
            }
        };
        let mut rings: Vec<(Vec<TubeCorner>, DVec3, DVec3, f64)> = Vec::new();
        let mut frames = Vec::new();
        let mut lengths = Vec::new();
        let mut across: Option<DVec3> = leave.as_ref().map(|l| l.frame);
        let mut length = leave.as_ref().map_or(0.0, |l| l.length);
        for (i, p) in points.iter().enumerate() {
            let (i0, i1) = (i.saturating_sub(1), (i + 1).min(points.len() - 1));
            let (before, after) = (v(&points[i0]), v(&points[i1]));
            let run = after.distance(before);
            let slope = if run > 0.0 {
                (points[i1][3] - points[i0][3]) / run
            } else {
                0.0
            };
            let mut along = normalized(after - before);
            if along.length_squared() == 0.0 {
                along = DVec3::Y;
            }
            let a = carried(across, along);
            across = Some(a);
            let side = along.cross(a);
            if i > 0 {
                length += v(p).distance(v(&points[i - 1]));
            }
            frames.push(a);
            lengths.push(length);
            let ring = (0..=sides)
                .map(|k| {
                    let angle = (k as f64 + turned) / sides as f64 * TAU;
                    let reach = a * (angle.cos() * corner) + side * (angle.sin() * corner * aspect);
                    let facing = normalized(a * angle.cos() + side * (angle.sin() / aspect));
                    TubeCorner {
                        at: v(p) + reach * p[3],
                        out: normalized(facing - along * slope),
                        uv: [k as f64 / sides as f64 * repeats, length / bark_along],
                        edge: None,
                    }
                })
                .collect();
            rings.push((ring, along, v(p), p[3]));
        }
        let (start, end) = (lengths[0], lengths[lengths.len() - 1]);
        let flat = section.sides.is_some();
        // A flat side's corner with its distances from its face's edges: across the face from its
        // two corners, and along the tube from its two ends.
        let side_corner = |ring: &[TubeCorner], k: usize, right: bool| {
            let c = ring[if right { k + 1 } else { k }];
            if !flat {
                return c;
            }
            let wide = ring[k].at.distance(ring[k + 1].at);
            let along = c.uv[1] * bark_along;
            TubeCorner {
                edge: Some([
                    if right { wide } else { 0.0 },
                    if right { 0.0 } else { wide },
                    along - start,
                    end - along,
                ]),
                ..c
            }
        };
        for i in 0..rings.len().saturating_sub(1) {
            let (a, b) = (&rings[i].0, &rings[i + 1].0);
            for k in 0..sides {
                out.extend([
                    side_corner(a, k, false),
                    side_corner(b, k, true),
                    side_corner(b, k, false),
                    side_corner(a, k, false),
                    side_corner(a, k, true),
                    side_corner(b, k, true),
                ]);
            }
        }
        let last = rings.len() - 1;
        for (n, facing) in [(0, -1.0), (last, 1.0)] {
            let (ring, along, middle, r) = &rings[n];
            if *r < CAP_FT || (facing < 0.0 && (hidden || forks)) {
                continue;
            }
            let face = *along * facing;
            for k in 0..sides {
                let inward = if flat {
                    middle.distance(ring[k].at.lerp(ring[k + 1].at, 0.5))
                } else {
                    0.0
                };
                let rim = flat.then_some([0.0, 0.0, FAR_FT, FAR_FT]);
                let a = TubeCorner {
                    out: face,
                    edge: rim,
                    ..ring[k]
                };
                let b = TubeCorner {
                    out: face,
                    edge: rim,
                    ..ring[k + 1]
                };
                let m = TubeCorner {
                    at: *middle,
                    out: face,
                    uv: [(a.uv[0] + b.uv[0]) / 2.0, a.uv[1]],
                    edge: rim.map(|_| [inward, inward, FAR_FT, FAR_FT]),
                };
                out.extend(if facing > 0.0 { [m, a, b] } else { [m, b, a] });
            }
        }
        done.push(Done {
            points,
            frames,
            lengths,
            repeats,
        });
    }
    // Flat sides each face their own way.
    if section.sides.is_some() {
        for t in out.chunks_mut(3) {
            let n = normalized((t[2].at - t[1].at).cross(t[0].at - t[1].at));
            for c in t {
                c.out = n;
            }
        }
    }
    out
}

fn pack12(n: i32) -> [u8; 2] {
    [DIGITS[(n >> 6) as usize], DIGITS[(n & 63) as usize]]
}

/// A tube as its packed string, values past what the format holds kept to its ends.
pub fn pack_tube(tube: &Tube) -> String {
    let step = |v: f64, by: f64, lo: i32, hi: i32| ((v / by + 0.5).floor() as i32).clamp(lo, hi);
    let mut out = pack12(tube.parent.map_or(0, |p| p as i32 + 1)).to_vec();
    for &[x, y, z, r] in &tube.points {
        for v in [x, y, z] {
            out.extend(pack12(step(v, POINT_STEP_FT, -HALF, HALF - 1) + HALF));
        }
        out.extend(pack12(step(r, RADIUS_STEP_FT, 0, 2 * HALF - 1)));
    }
    String::from_utf8(out).expect("digits are ASCII")
}

/// A line's points, [x, y, z, radius] each, thinned by the standard line-simplifying method: the
/// ends are kept, and a point between kept ones is kept where it's more than `tolerance` off the
/// line between them, its radius counting as a fourth way to be off.
pub fn simplified(points: &[[f64; 4]], tolerance: f64) -> Vec<[f64; 4]> {
    if points.len() <= 2 {
        return points.to_vec();
    }
    let off = |p: &[f64; 4], a: &[f64; 4], b: &[f64; 4]| {
        let ab: [f64; 4] = std::array::from_fn(|k| b[k] - a[k]);
        let ap: [f64; 4] = std::array::from_fn(|k| p[k] - a[k]);
        let long: f64 = ab.iter().map(|v| v * v).sum();
        let t = if long > 0.0 {
            (ab.iter().zip(&ap).map(|(u, v)| u * v).sum::<f64>() / long).clamp(0.0, 1.0)
        } else {
            0.0
        };
        ap.iter()
            .zip(&ab)
            .map(|(p, d)| (p - t * d).powi(2))
            .sum::<f64>()
            .sqrt()
    };
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    let mut spans = vec![(0, points.len() - 1)];
    while let Some((lo, hi)) = spans.pop() {
        let mut far = None;
        let mut most = tolerance;
        for i in lo + 1..hi {
            let d = off(&points[i], &points[lo], &points[hi]);
            if d > most {
                (far, most) = (Some(i), d);
            }
        }
        if let Some(far) = far {
            keep[far] = true;
            spans.push((lo, far));
            spans.push((far, hi));
        }
    }
    points
        .iter()
        .zip(keep)
        .filter(|(_, k)| *k)
        .map(|(p, _)| *p)
        .collect()
}

//! Roofs' shapes, worked out from their plans as client/src/world/structures/roofs.js has them: a
//! sloped roof over a convex outline is flat faces, each a convex piece of the outline grown by its
//! overhang with the plane its underside lies in, and a gable or shed has end walls up the edges it
//! rises over its eaves along. Anything else is a slab, and a balcony's edge runs along every side
//! not against a wall.

use std::f64::consts::{PI, SQRT_2};

use super::edges::{PlanEdge, PlanRing};
use super::plan::{Structure, StructureConnection, StructureFloor, StructureRoof};
use super::slopes::slope_parts;

const ROOF_EPS: f64 = 1e-6;
/// As roofs.js's DOME_RINGS.
const DOME_RINGS: usize = 8;
/// A balcony's rail or parapet's height, as EDGE_FT.
pub(super) const EDGE_FT: f64 = 3.0;
/// A rail's thickness.
pub(super) const RAIL_FT: f64 = 0.5;
/// A parapet's.
const PARAPET_FT: f64 = 1.0;
/// How far a roof rises over its eaves along an edge for an end wall.
const END_FT: f64 = 0.05;
/// How far a roof's straight runs round an arc stray inside it.
const SAG_FT: f64 = 0.05;
/// The least share of a grown corner's push that's out from its edges.
const LEAST_TURN: f64 = 0.25;

/// A convex piece of a sloped roof, its underside on h = plane[0] x + plane[1] z + plane[2].
#[derive(Debug, Clone)]
pub struct RoofFace {
    pub points: Vec<[f64; 2]>,
    pub plane: [f64; 3],
}

/// An end wall up a roof's edge: profile is [along, height] of the underside over it.
#[derive(Debug, Clone)]
pub struct RoofEnd {
    pub from: [f64; 2],
    pub to: [f64; 2],
    pub profile: Vec<[f64; 2]>,
}

#[derive(Debug, Clone, Default)]
pub struct RoofShape {
    pub flat: bool,
    pub thickness: f64,
    pub faces: Vec<RoofFace>,
    pub ends: Vec<RoofEnd>,
    /// A sloped roof's outline grown by its overhang, round its faces' outer edges.
    pub out: Vec<[f64; 2]>,
}

pub fn height_on(plane: [f64; 3], x: f64, z: f64) -> f64 {
    plane[0] * x + plane[1] * z + plane[2]
}

/// A roof's outline with its arcs as straight runs short enough to keep within SAG_FT of them, as
/// roofs.js's.
fn roof_points(outline: &[Vec<f64>]) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    for e in &PlanRing::new(outline).0 {
        out.push(e.from);
        if !e.arc {
            continue;
        }
        let sweep = e.sweep.abs();
        let n = 4f64.max((sweep / (2.0 * (-1f64).max(1.0 - SAG_FT / e.radius).acos())).ceil()) as i64;
        for k in 1..n {
            out.push(e.point_at(k as f64 / n as f64));
        }
    }
    out
}

pub(super) fn twice_area(points: &[[f64; 2]]) -> f64 {
    let mut area = 0.0;
    for (n, p) in points.iter().enumerate() {
        let q = points[(n + 1) % points.len()];
        area += p[0] * q[1] - q[0] * p[1];
    }
    area
}

/// An outline pushed out by feet, each corner along the bisector of its edges.
pub fn grown_points(points: &[[f64; 2]], by: f64) -> Vec<[f64; 2]> {
    if by == 0.0 {
        return points.to_vec();
    }
    let out = if twice_area(points) < 0.0 { -1.0 } else { 1.0 };
    let normal = |a: [f64; 2], b: [f64; 2]| {
        let l = (b[0] - a[0]).hypot(b[1] - a[1]);
        [(b[1] - a[1]) / l * out, -(b[0] - a[0]) / l * out]
    };
    let len = points.len();
    let mut grown = vec![[0.0; 2]; len];
    for (n, &p) in points.iter().enumerate() {
        let (n1, n2) = (
            normal(points[(n + len - 1) % len], p),
            normal(p, points[(n + 1) % len]),
        );
        let m = [n1[0] + n2[0], n1[1] + n2[1]];
        let ml = m[0].hypot(m[1]);
        if ml < ROOF_EPS {
            grown[n] = p;
            continue;
        }
        let scale = by / ((m[0] * n1[0] + m[1] * n1[1]) / ml).max(LEAST_TURN);
        grown[n] = [p[0] + m[0] / ml * scale, p[1] + m[1] / ml * scale];
    }
    grown
}

fn sign(v: f64) -> f64 {
    if v < 0.0 { -1.0 } else { 1.0 }
}

/// Whether a sloped roof over `outline` is drawn flat, as one whose corners turn in is.
pub fn falls_flat(outline: &[Vec<f64>]) -> bool {
    !is_convex(&roof_points(outline))
}

fn is_convex(points: &[[f64; 2]]) -> bool {
    if points.len() < 3 || twice_area(points).abs() < ROOF_EPS {
        return false;
    }
    let mut way = 0.0;
    for n in 0..points.len() {
        let (a, b, c) = (
            points[n],
            points[(n + 1) % points.len()],
            points[(n + 2) % points.len()],
        );
        let turn = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
        if turn.abs() < ROOF_EPS {
            continue;
        }
        if way != 0.0 && sign(turn) != way {
            return false;
        }
        way = sign(turn);
    }
    true
}

fn outline_middle(points: &[[f64; 2]]) -> [f64; 2] {
    let a = twice_area(points);
    let (mut x, mut z) = (0.0, 0.0);
    for (n, p) in points.iter().enumerate() {
        let q = points[(n + 1) % points.len()];
        let c = p[0] * q[1] - q[0] * p[1];
        x += (p[0] + q[0]) * c;
        z += (p[1] + q[1]) * c;
    }
    [x / (3.0 * a), z / (3.0 * a)]
}

/// The part of a convex polygon where a x + b z + c <= 0.
fn clip_polygon(points: &[[f64; 2]], a: f64, b: f64, c: f64) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    let side = |p: [f64; 2]| a * p[0] + b * p[1] + c;
    for (n, &p) in points.iter().enumerate() {
        let q = points[(n + 1) % points.len()];
        let (sp, sq) = (side(p), side(q));
        if sp <= ROOF_EPS {
            out.push(p);
        }
        if (sp < -ROOF_EPS && sq > ROOF_EPS) || (sp > ROOF_EPS && sq < -ROOF_EPS) {
            let t = sp / (sp - sq);
            out.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
        }
    }
    out
}

pub(crate) fn plane_through(p: [f64; 3], q: [f64; 3], r: [f64; 3]) -> Option<[f64; 3]> {
    let (ux, uz, uh, vx, vz, vh) = (
        q[0] - p[0],
        q[1] - p[1],
        q[2] - p[2],
        r[0] - p[0],
        r[1] - p[1],
        r[2] - p[2],
    );
    let d = ux * vz - uz * vx;
    if d.abs() < ROOF_EPS {
        return None;
    }
    let (a, b) = ((uh * vz - uz * vh) / d, (ux * vh - uh * vx) / d);
    Some([a, b, p[2] - a * p[0] - b * p[1]])
}

/// Whether a convex polygon holds a point, its edges included.
pub(super) fn holds(points: &[[f64; 2]], x: f64, z: f64) -> bool {
    let mut way = 0.0;
    for (n, a) in points.iter().enumerate() {
        let b = points[(n + 1) % points.len()];
        let turn = (b[0] - a[0]) * (z - a[1]) - (b[1] - a[1]) * (x - a[0]);
        if turn.abs() <= ROOF_EPS * 1f64.max((b[0] - a[0]).hypot(b[1] - a[1])) {
            continue;
        }
        if way != 0.0 && sign(turn) != way {
            return false;
        }
        way = sign(turn);
    }
    true
}

/// The share of the way from a to b inside a convex polygon, from and to.
fn segment_in(points: &[[f64; 2]], a: [f64; 2], b: [f64; 2]) -> Option<(f64, f64)> {
    let (mut from, mut to) = (0.0f64, 1.0f64);
    let inward = sign(twice_area(points));
    for (n, &p) in points.iter().enumerate() {
        let q = points[(n + 1) % points.len()];
        let side = |pt: [f64; 2]| ((q[0] - p[0]) * (pt[1] - p[1]) - (q[1] - p[1]) * (pt[0] - p[0])) * inward;
        let (sa, sb) = (side(a), side(b));
        if sa < -ROOF_EPS && sb < -ROOF_EPS {
            return None;
        } else if sa < -ROOF_EPS {
            from = from.max(sa / (sa - sb));
        } else if sb < -ROOF_EPS {
            to = to.min(sa / (sa - sb));
        }
    }
    (from <= to + ROOF_EPS).then_some((from, to))
}

/// The nearest point to (x, z) on a polygon's edges, and how far it is.
pub(super) fn nearest_on(points: &[[f64; 2]], x: f64, z: f64) -> (f64, [f64; 2]) {
    let (mut best, mut at) = (f64::INFINITY, points[0]);
    for (n, a) in points.iter().enumerate() {
        let b = points[(n + 1) % points.len()];
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let mut t = 0.0;
        let l2 = dx * dx + dz * dz;
        if l2 > ROOF_EPS {
            t = 0f64.max(1f64.min(((x - a[0]) * dx + (z - a[1]) * dz) / l2));
        }
        let q = [a[0] + dx * t, a[1] + dz * t];
        let g = (x - q[0]).hypot(z - q[1]);
        if g < best {
            (best, at) = (g, q);
        }
    }
    (best, at)
}

/// A roof's faces, hip or gable alike: a face for each sloping edge's line, where that line is the
/// nearest. lifted(way), when given, is how far in from its edge (ft) a line starts rising: a
/// clipped gable's ends, hipped from part way up.
fn edge_faces(
    points: &[[f64; 2]],
    out: &[[f64; 2]],
    y: f64,
    rise: f64,
    slopes: impl Fn([f64; 2]) -> bool,
    lifted: Option<&dyn Fn([f64; 2]) -> f64>,
) -> Vec<RoofFace> {
    let middle = outline_middle(points);
    struct Line {
        inward: [f64; 2],
        k: f64,
    }
    let mut lines: Vec<Line> = Vec::new();
    for (n, &p) in points.iter().enumerate() {
        let q = points[(n + 1) % points.len()];
        let length = (q[0] - p[0]).hypot(q[1] - p[1]);
        if length < ROOF_EPS {
            continue;
        }
        let way = [(q[0] - p[0]) / length, (q[1] - p[1]) / length];
        if !slopes(way) {
            continue;
        }
        let mut inward = [way[1], -way[0]];
        if inward[0] * (middle[0] - p[0]) + inward[1] * (middle[1] - p[1]) < 0.0 {
            inward = [-inward[0], -inward[1]];
        }
        let mut k = inward[0] * p[0] + inward[1] * p[1];
        if let Some(lifted) = lifted {
            k -= lifted(way);
        }
        let same = lines.iter().any(|l| {
            (l.inward[0] - inward[0]).abs() < ROOF_EPS
                && (l.inward[1] - inward[1]).abs() < ROOF_EPS
                && (l.k - k).abs() < ROOF_EPS
        });
        if !same {
            lines.push(Line { inward, k });
        }
    }
    let mut faces = Vec::new();
    let count = lines.len();
    for (i, e) in lines.iter().enumerate() {
        // Its neighbours first: they cut it down to a few corners, so the rest clip quickly.
        let mut piece = out.to_vec();
        let mut step = 1;
        while step < count && piece.len() >= 3 {
            let j = if step % 2 == 1 {
                (i + step.div_ceil(2)) % count
            } else {
                (i + count - step / 2) % count
            };
            if j != i {
                let f = &lines[j];
                piece = clip_polygon(
                    &piece,
                    e.inward[0] - f.inward[0],
                    e.inward[1] - f.inward[1],
                    f.k - e.k,
                );
            }
            step += 1;
        }
        if piece.len() >= 3 && twice_area(&piece).abs() > ROOF_EPS {
            faces.push(RoofFace {
                points: piece,
                plane: [rise * e.inward[0], rise * e.inward[1], y - rise * e.k],
            });
        }
    }
    faces
}

fn triangle_faces(tris: &[[[f64; 3]; 3]]) -> Vec<RoofFace> {
    let mut faces = Vec::new();
    for t in tris {
        if let Some(plane) = plane_through(t[0], t[1], t[2]) {
            faces.push(RoofFace {
                points: vec![[t[0][0], t[0][1]], [t[1][0], t[1][1]], [t[2][0], t[2][1]]],
                plane,
            });
        }
    }
    faces
}

fn farthest(points: &[[f64; 2]], middle: [f64; 2]) -> f64 {
    let mut best = 0.0f64;
    for p in points {
        best = best.max((p[0] - middle[0]).hypot(p[1] - middle[1]));
    }
    best
}

fn cone_faces(points: &[[f64; 2]], out: &[[f64; 2]], y: f64, rise: f64) -> Vec<RoofFace> {
    let middle = outline_middle(points);
    let height = rise * farthest(points, middle);
    let top = [middle[0], middle[1], y + height];
    let ring: Vec<[f64; 3]> = out
        .iter()
        .enumerate()
        .map(|(n, q)| {
            let reach = (points[n][0] - middle[0]).hypot(points[n][1] - middle[1]);
            [
                q[0],
                q[1],
                y + height * (1.0 - (q[0] - middle[0]).hypot(q[1] - middle[1]) / reach),
            ]
        })
        .collect();
    let tris: Vec<[[f64; 3]; 3]> = (0..ring.len())
        .map(|n| [top, ring[n], ring[(n + 1) % ring.len()]])
        .collect();
    triangle_faces(&tris)
}

fn dome_faces(points: &[[f64; 2]], out: &[[f64; 2]], y: f64) -> Vec<RoofFace> {
    let middle = outline_middle(points);
    let height = farthest(points, middle);
    let rings: Vec<Vec<[f64; 3]>> = (0..DOME_RINGS)
        .map(|j| {
            let a = j as f64 / DOME_RINGS as f64 * PI / 2.0;
            let (share, h) = (a.cos(), y + height * a.sin());
            out.iter()
                .map(|q| {
                    [
                        middle[0] + (q[0] - middle[0]) * share,
                        middle[1] + (q[1] - middle[1]) * share,
                        h,
                    ]
                })
                .collect()
        })
        .collect();
    let top = [middle[0], middle[1], y + height];
    let mut tris = Vec::new();
    for (j, ring) in rings.iter().enumerate() {
        for (n, &p) in ring.iter().enumerate() {
            let q = ring[(n + 1) % ring.len()];
            if j + 1 == rings.len() {
                tris.push([p, q, top]);
                continue;
            }
            let (pu, qu) = (rings[j + 1][n], rings[j + 1][(n + 1) % ring.len()]);
            tris.push([p, q, qu]);
            tris.push([p, qu, pu]);
        }
    }
    triangle_faces(&tris)
}

impl RoofShape {
    /// The underside's height at (x, z), the highest face holding it.
    pub(super) fn underside_at(&self, x: f64, z: f64) -> Option<f64> {
        let mut best = None::<f64>;
        for f in &self.faces {
            if holds(&f.points, x, z) {
                let h = height_on(f.plane, x, z);
                best = Some(best.map_or(h, |b| b.max(h)));
            }
        }
        best
    }

    fn end_walls(&self, points: &[[f64; 2]], y: f64) -> Vec<RoofEnd> {
        let mut ends = Vec::new();
        for (n, &from) in points.iter().enumerate() {
            let to = points[(n + 1) % points.len()];
            let length = (to[0] - from[0]).hypot(to[1] - from[1]);
            if length < ROOF_EPS {
                continue;
            }
            let mut shares = vec![0.0, 1.0];
            for f in &self.faces {
                if let Some((t0, t1)) = segment_in(&f.points, from, to) {
                    shares.push(0f64.max(1f64.min(t0)));
                    shares.push(0f64.max(1f64.min(t1)));
                }
            }
            shares.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let mut profile = Vec::new();
            let mut highest = f64::NEG_INFINITY;
            for (k, &t) in shares.iter().enumerate() {
                if k > 0 && t - shares[k - 1] <= ROOF_EPS {
                    continue;
                }
                let h = self
                    .underside_at(from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t)
                    .unwrap_or(y);
                profile.push([t * length, h]);
                highest = highest.max(h);
            }
            if highest - y > END_FT {
                ends.push(RoofEnd { from, to, profile });
            }
        }
        ends
    }
}

pub fn shape_of(r: &StructureRoof, s: &Structure) -> RoofShape {
    let thickness = s.roof_thickness(r);
    let flat = RoofShape {
        flat: true,
        thickness,
        ..Default::default()
    };
    if !matches!(r.style.as_str(), "gable" | "hip" | "shed" | "cone" | "dome") {
        return flat;
    }
    let points = roof_points(&r.outline);
    if !is_convex(&points) {
        return flat;
    }
    let out = grown_points(&points, r.overhang);
    let rise = (r.pitch * PI / 180.0).tan();
    let ridge = [(r.ridge * PI / 180.0).cos(), (r.ridge * PI / 180.0).sin()];
    let along = |w: [f64; 2]| (w[0] * ridge[0] + w[1] * ridge[1]).abs() >= SQRT_2 / 2.0 - ROOF_EPS;
    let faces = match r.style.as_str() {
        "hip" => edge_faces(&points, &out, r.y, rise, |_| true, None),
        "gable" if r.clip <= 0.0 => edge_faces(&points, &out, r.y, rise, along, None),
        "gable" => {
            // A clipped gable: its ends hipped back over the top Clip of its rise, as a hip's ends
            // would be from that height.
            let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
            for p in &points {
                let a = -p[0] * ridge[1] + p[1] * ridge[0];
                lo = lo.min(a);
                hi = hi.max(a);
            }
            let lift = (1.0 - 1f64.min(r.clip)) * (hi - lo) / 2.0;
            let lifted = |w: [f64; 2]| if along(w) { 0.0 } else { lift };
            edge_faces(&points, &out, r.y, rise, |_| true, Some(&lifted))
        }
        "shed" => {
            let mut low = f64::NEG_INFINITY;
            for p in &points {
                low = low.max(p[0] * ridge[0] + p[1] * ridge[1]);
            }
            vec![RoofFace {
                points: out.clone(),
                plane: [-rise * ridge[0], -rise * ridge[1], r.y + rise * low],
            }]
        }
        "cone" => cone_faces(&points, &out, r.y, rise),
        _ => dome_faces(&points, &out, r.y),
    };
    let faces = match r.top {
        Some(top) if matches!(r.style.as_str(), "gable" | "hip") && top > r.y => topped(faces, top),
        _ => faces,
    };
    if faces.is_empty() {
        return flat;
    }
    let mut shape = RoofShape {
        thickness,
        faces,
        out,
        ..Default::default()
    };
    if r.style == "gable" || r.style == "shed" {
        shape.ends = shape.end_walls(&points, r.y);
    }
    shape
}

/// A gable's or hip's faces stopped at `top`, open above it, where a story set back on it stands.
fn topped(faces: Vec<RoofFace>, top: f64) -> Vec<RoofFace> {
    faces
        .into_iter()
        .filter_map(|f| {
            let [a, b, c] = f.plane;
            let points = clip_polygon(&f.points, a, b, c - top);
            (points.len() >= 3).then_some(RoofFace { points, ..f })
        })
        .collect()
}

/// A balcony's rail or parapet along one side.
#[derive(Debug, Clone)]
pub struct BalconyEdge {
    pub rail: bool,
    pub from: [f64; 2],
    pub to: [f64; 2],
    pub half: f64,
    pub bottom: f64,
    pub top: f64,
}

/// A wall's line and half its thickness, for what's against it.
fn wall_lines(f: &StructureFloor, s: &Structure) -> Vec<(PlanEdge, f64)> {
    f.walls
        .iter()
        .map(|w| (PlanEdge::new(w.from, w.to, w.arc), s.wall_thickness(w) / 2.0))
        .collect()
}

pub fn balcony_edges(r: &StructureRoof, s: &Structure) -> Vec<BalconyEdge> {
    if r.style != "balcony" || (r.edge != "rail" && r.edge != "parapet") {
        return Vec::new();
    }
    let top = r.y + s.roof_thickness(r);
    let mut walls = Vec::new();
    for f in &s.floors {
        if (f.y - top).abs() > 1.0 {
            continue;
        }
        walls.extend(wall_lines(f, s));
    }
    let points = roof_points(&r.outline);
    let out = grown_points(&points, r.overhang);
    let half = if r.edge == "rail" {
        RAIL_FT / 2.0
    } else {
        PARAPET_FT / 2.0
    };
    let mut edges = Vec::new();
    for (n, p) in points.iter().enumerate() {
        let q = points[(n + 1) % points.len()];
        let (mx, mz) = ((p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0);
        let against = walls.iter().any(|(edge, h)| edge.near(mx, mz).0 <= h + 0.5);
        if !against {
            edges.push(BalconyEdge {
                rail: r.edge == "rail",
                from: out[n],
                to: out[(n + 1) % out.len()],
                half,
                bottom: top,
                top: top + EDGE_FT,
            });
        }
    }
    edges
}

/// How finely a stairwell's rail is fitted to the floor round it, as RAIL_CELL_FT.
const RAIL_CELL_FT: f64 = 0.5;
/// How near a stretch where you step off a stairwell's rail leaves open, as EXIT_FT.
const EXIT_FT: f64 = 0.3;

/// A flight's or ramp's rail with Rail round its footprint in the floor it climbs to (slopes.rs),
/// but its exits, as roofs.js's slopeRails: only where that floor is (its areas, less its own holes)
/// and not against its walls, looked at in RAIL_CELL_FT runs.
pub fn slope_rails(c: &StructureConnection, s: &Structure) -> Vec<BalconyEdge> {
    if !c.rail || (c.kind != "stairs" && c.kind != "ramp") {
        return Vec::new();
    }
    let (mut lower, mut upper) = (None, None);
    for f in &s.floors {
        if f.id == c.upper {
            upper = Some(f);
        }
        if f.id == c.lower {
            lower = Some(f);
        }
    }
    let (Some(lower), Some(upper)) = (lower, upper) else {
        return Vec::new();
    };
    let parts = slope_parts(c, lower, upper);
    let areas: Vec<PlanRing> = upper.areas.iter().map(|a| PlanRing::new(a)).collect();
    let holes: Vec<PlanRing> = upper.holes.iter().map(|h| PlanRing::new(h)).collect();
    let walls = wall_lines(upper, s);
    let exits: Vec<PlanEdge> = parts
        .exits
        .iter()
        .map(|e| PlanEdge::new(e[0], e[1], 0.0))
        .collect();
    // A run lies on an exit when both its ends do.
    let on_exit = |p: [f64; 2], q: [f64; 2]| {
        exits
            .iter()
            .any(|e| e.near(p[0], p[1]).0 <= EXIT_FT && e.near(q[0], q[1]).0 <= EXIT_FT)
    };
    let on = |x: f64, z: f64| {
        let mut into = false;
        for a in &areas {
            into = into || a.inside(x, z);
        }
        for h in &holes {
            into = into && !h.inside(x, z);
        }
        if walls.iter().any(|(edge, h)| edge.near(x, z).0 <= h + 0.5) {
            return false;
        }
        into
    };
    let mut edges = Vec::new();
    let fp = &parts.footprint;
    for n in 0..fp.len() {
        let (a, b) = (
            [fp[n][0], fp[n][1]],
            [fp[(n + 1) % fp.len()][0], fp[(n + 1) % fp.len()][1]],
        );
        let span = (b[0] - a[0]).hypot(b[1] - a[1]);
        if span < 1e-6 {
            continue;
        }
        let cells = 1f64.max((span / RAIL_CELL_FT - 1e-6).ceil()) as i64;
        let at = |t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        let mut start = -1;
        for k in 0..=cells {
            let mut inside = false;
            if k < cells {
                let p = at((k as f64 + 0.5) / cells as f64);
                inside = on(p[0], p[1])
                    && !on_exit(at(k as f64 / cells as f64), at((k + 1) as f64 / cells as f64));
            }
            if inside && start < 0 {
                start = k;
            }
            if !inside && start >= 0 {
                edges.push(BalconyEdge {
                    rail: true,
                    from: at(start as f64 / cells as f64),
                    to: at(k as f64 / cells as f64),
                    half: RAIL_FT / 2.0,
                    bottom: upper.y,
                    top: upper.y + EDGE_FT,
                });
                start = -1;
            }
        }
    }
    edges
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A clipped gable's ends are hipped back over the top share of its rise, as the client draws
    /// them (client/src/world/structures/roofs.test.js has the same numbers).
    #[test]
    fn clipped_gable() {
        let t40 = (40.0 * PI / 180.0).tan();
        let mut roof = StructureRoof {
            outline: vec![vec![0.0, 0.0], vec![32.0, 0.0], vec![32.0, 24.0], vec![0.0, 24.0]],
            y: 13.0,
            style: "gable".into(),
            pitch: 40.0,
            overhang: 2.0,
            clip: 0.5,
            ..Default::default()
        };
        let shape = shape_of(&roof, &Structure::default());
        assert_eq!(shape.faces.len(), 4);
        for (x, z, want) in [
            (-1.0, 12.0, 13.0 + 5.0 * t40),
            (20.0, 12.0, 13.0 + 12.0 * t40),
            (20.0, -1.0, 13.0 - t40),
        ] {
            let got = shape.underside_at(x, z);
            assert!(
                got.is_some_and(|g| (g - want).abs() <= 1e-6),
                "underside at {x},{z}: {got:?}, want {want}"
            );
        }
        // Its end walls reach up under the hipped ends, 6 ft up the slope.
        let mut top = 0.0f64;
        for e in &shape.ends {
            for p in &e.profile {
                top = top.max(p[1]);
            }
        }
        assert!((top - (13.0 + 6.0 * t40)).abs() <= 1e-6, "end walls reach {top}");
        // With none, a plain gable.
        roof.clip = 0.0;
        assert_eq!(shape_of(&roof, &Structure::default()).faces.len(), 2);
    }
}

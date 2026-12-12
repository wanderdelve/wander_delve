//! The shapes of slabs, as the old browser editor made and checked them: `client/src/world/slabs.js`
//! (the checks, cutting holes, fitting floors to walls, raising walls to roofs, splitting big slabs,
//! stairs, ramps and triangles) and the piece builders in `client/src/create/slabTool.js` (floors,
//! walls, rooms and roofs, cut into pieces small enough to be slabs).
//!
//! A slab is `{ at, turn, outline, holes, thickness, surface, kind, steps, risers, hull }`: `at` a
//! point on its top face, `turn` [yaw, pitch, roll] degrees applied roll, pitch, yaw, `outline` its
//! top face as [u, v] points from `at` before turning, `holes` right through it.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use solidmesh_clipper::clipper6::{
    ClipType, Clipper, IntPoint, Path, PolyFillType, PolyTree, PolyType, orientation,
};

type Vec3 = [f64; 3];
type Ring = Vec<[f64; 2]>;
/// An outline and the holes in it.
pub type Polygon = Vec<Ring>;

pub const MAX_CORNERS: usize = 32;
pub const MAX_HOLES: usize = 16;
pub const MAX_THICKNESS_FT: f64 = 16.0;
pub const DEFAULT_THICKNESS_FT: f64 = 1.0;
/// How far every corner of a slab is from its home corner, at most.
pub const REACH_FT: f64 = 256.0;
/// As steep as a character walks.
pub const MAX_STAIR_DEG: f64 = 50.0;
pub const MAX_STEPS: u32 = 128;
/// About how tall a stair's steps are by default.
pub const STEP_FT: f64 = 0.6;
/// The most a cut-up rectangle can be along a side.
pub const MAX_RECTANGLE_FT: f64 = 2048.0;
/// The most a piece of a cut-up rectangle is along each side.
pub const MAX_PIECE_FT: f64 = 160.0;
/// The roofs a room or the roof tool makes.
pub const ROOF_STYLES: [&str; 4] = ["flat", "shed", "gable", "hip"];
/// The ground's patterns a surface can wear, and how many feet each repeats every.
pub const PATTERNS: [(&str, f64); 9] = [
    ("grass", 12.0),
    ("dirt", 14.0),
    ("sand", 16.0),
    ("rock", 30.0),
    ("path", 12.0),
    ("shore", 16.0),
    ("mud", 24.0),
    ("moss", 16.0),
    ("litter", 12.0),
];
/// Strips of a fitted floor narrower than this go.
const NARROW_FT: f64 = 1.0;
/// Clipper's whole units in a foot.
const SCALE: f64 = 1000.0;

/// A slab, as a Land's slabs records hold it.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct SlabShape {
    pub at: Vec3,
    pub turn: Vec3,
    pub outline: Ring,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holes: Option<Vec<Ring>>,
    pub thickness: f64,
    #[serde(default)]
    pub surface: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<u32>,
    /// Its id, template, risers, hull and anything else, as they are.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

/// What a slab's made of: its thickness and surface.
#[derive(Clone, Debug, PartialEq)]
pub struct Stuff {
    pub thickness: f64,
    pub surface: Value,
}

/// `v` to a hundredth.
fn tidy(v: f64) -> f64 {
    (v * 100.0).round() / 100.0 + 0.0
}

/// `v` to a thousandth.
fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0 + 0.0
}

fn add(p: Vec3, q: Vec3) -> Vec3 {
    [p[0] + q[0], p[1] + q[1], p[2] + q[2]]
}

fn sub(p: Vec3, q: Vec3) -> Vec3 {
    [p[0] - q[0], p[1] - q[1], p[2] - q[2]]
}

fn dot(p: Vec3, q: Vec3) -> f64 {
    p[0] * q[0] + p[1] * q[1] + p[2] * q[2]
}

fn cross(p: Vec3, q: Vec3) -> Vec3 {
    [
        p[1] * q[2] - p[2] * q[1],
        p[2] * q[0] - p[0] * q[2],
        p[0] * q[1] - p[1] * q[0],
    ]
}

fn length(p: Vec3) -> f64 {
    dot(p, p).sqrt()
}

fn unit(p: Vec3) -> Vec3 {
    let l = length(p);
    [p[0] / l, p[1] / l, p[2] / l]
}

/// Turns a point by [yaw, pitch, roll] degrees: roll, then pitch, then yaw.
pub fn turn_point(p: Vec3, turn: Vec3) -> Vec3 {
    let (sz, cz) = turn[2].to_radians().sin_cos();
    let (sx, cx) = turn[1].to_radians().sin_cos();
    let (sy, cy) = turn[0].to_radians().sin_cos();
    let (x, y) = (p[0] * cz - p[1] * sz, p[0] * sz + p[1] * cz);
    let (y, z) = (y * cx - p[2] * sx, y * sx + p[2] * cx);
    let (x, z) = (x * cy + z * sy, -x * sy + z * cy);
    [x, y, z]
}

/// As turn_point, rounded so a right angle gives whole numbers.
fn turned(p: Vec3, turn: Vec3) -> Vec3 {
    turn_point(p, turn).map(|v| (v * 1e6).round() / 1e6 + 0.0)
}

/// A ring's area, its sign the way round it goes.
pub fn area(points: &[[f64; 2]]) -> f64 {
    let mut sum = 0.0;
    for (i, p) in points.iter().enumerate() {
        let q = points[(i + 1) % points.len()];
        sum += p[0] * q[1] - q[0] * p[1];
    }
    sum / 2.0
}

fn perimeter(points: &[[f64; 2]]) -> f64 {
    (0..points.len())
        .map(|i| {
            let (p, q) = (points[i], points[(i + 1) % points.len()]);
            (q[0] - p[0]).hypot(q[1] - p[1])
        })
        .sum()
}

/// Whether [u, v] is inside a ring.
pub fn in_polygon(polygon: &[[f64; 2]], [x, z]: [f64; 2]) -> bool {
    let mut into = false;
    for (i, &[x0, z0]) in polygon.iter().enumerate() {
        let [x1, z1] = polygon[(i + 1) % polygon.len()];
        if (z0 > z) != (z1 > z) && x < x0 + (z - z0) * (x1 - x0) / (z1 - z0) {
            into = !into;
        }
    }
    into
}

fn side(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> i8 {
    let v = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if v > 0.0 {
        1
    } else if v < 0.0 {
        -1
    } else {
        0
    }
}

fn between(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> bool {
    a[0].min(b[0]) <= c[0] && c[0] <= a[0].max(b[0]) && a[1].min(b[1]) <= c[1] && c[1] <= a[1].max(b[1])
}

/// Whether segments a-b and c-d touch.
fn touch(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let (d1, d2, d3, d4) = (side(c, d, a), side(c, d, b), side(a, b, c), side(a, b, d));
    if d1 != d2 && d3 != d4 && d1 != 0 && d2 != 0 && d3 != 0 && d4 != 0 {
        return true;
    }
    (d1 == 0 && between(c, d, a))
        || (d2 == 0 && between(c, d, b))
        || (d3 == 0 && between(a, b, c))
        || (d4 == 0 && between(a, b, d))
}

/// Whether any two of a closed ring's edges that don't share a corner touch.
pub fn crosses(points: &[[f64; 2]]) -> bool {
    let n = points.len();
    for i in 0..n {
        for j in i + 1..n {
            if j == i + 1 || (i == 0 && j == n - 1) {
                continue;
            }
            if touch(points[i], points[(i + 1) % n], points[j], points[(j + 1) % n]) {
                return true;
            }
        }
    }
    false
}

fn edges_touch(a: &[[f64; 2]], b: &[[f64; 2]]) -> bool {
    (0..a.len()).any(|i| (0..b.len()).any(|j| touch(a[i], a[(i + 1) % a.len()], b[j], b[(j + 1) % b.len()])))
}

/// A ring as a Clipper path, wound counter-clockwise, or clockwise for a hole.
fn path(ring: &[[f64; 2]], hole: bool) -> Path {
    let mut p: Path = ring
        .iter()
        .map(|q| IntPoint::new((q[0] * SCALE).round() as i64, (q[1] * SCALE).round() as i64))
        .collect();
    if orientation(&p) == hole {
        p.reverse();
    }
    p
}

/// Polygons, outlines and their holes, as Clipper paths that fill as they say.
fn paths(polygons: &[Polygon]) -> Vec<Path> {
    polygons
        .iter()
        .flat_map(|p| p.iter().enumerate().map(|(k, r)| path(r, k > 0)))
        .collect()
}

/// `subject` cut by `clip` as `kind` says, as polygons with their holes, to a hundredth.
fn clip(kind: ClipType, subject: &[Polygon], clip: &[Polygon]) -> Vec<Polygon> {
    let mut c = Clipper::new();
    let _ = c.add_paths(&paths(subject), PolyType::Subject, true);
    let _ = c.add_paths(&paths(clip), PolyType::Clip, true);
    let mut tree = PolyTree::new();
    let _ = c.execute_tree(kind, &mut tree, PolyFillType::NonZero, PolyFillType::NonZero);
    let ring = |p: &Path| -> Ring {
        p.iter()
            .map(|q| [tidy(q.x as f64 / SCALE), tidy(q.y as f64 / SCALE)])
            .collect()
    };
    fn walk(tree: &PolyTree, node: usize, ring: &dyn Fn(&Path) -> Ring, out: &mut Vec<Polygon>) {
        let mut polygon = vec![ring(tree.contour(node))];
        for &h in tree.childs(node) {
            polygon.push(ring(tree.contour(h)));
            for &island in tree.childs(h) {
                walk(tree, island, ring, out);
            }
        }
        out.push(polygon);
    }
    let mut out = Vec::new();
    for &node in tree.childs(PolyTree::ROOT) {
        walk(&tree, node, &ring, &mut out);
    }
    out
}

impl SlabShape {
    /// Points [u, v] of its top face in continent feet.
    pub fn face(&self, points: &[[f64; 2]]) -> Vec<Vec3> {
        points
            .iter()
            .map(|&[u, v]| add(self.at, turned([u, 0.0, v], self.turn)))
            .collect()
    }

    /// Its top corners, in outline order.
    pub fn top(&self) -> Vec<Vec3> {
        self.face(&self.outline)
    }

    /// Its bottom corners, under the top ones.
    pub fn bottom(&self) -> Vec<Vec3> {
        let down = turned([0.0, -self.thickness, 0.0], self.turn);
        self.top().into_iter().map(|p| add(p, down)).collect()
    }

    /// The corner it's kept by: the north-most top corner, the west-most of those.
    pub fn home(&self) -> Vec3 {
        self.top()
            .into_iter()
            .reduce(|best, p| {
                if p[2] < best[2] || (p[2] == best[2] && p[0] < best[0]) {
                    p
                } else {
                    best
                }
            })
            .unwrap_or(self.at)
    }

    /// Which way its top face faces.
    pub fn up(&self) -> Vec3 {
        turn_point([0.0, 1.0, 0.0], self.turn)
    }

    /// A continent point as [u, h, v]: across its top face from `at`, and up from it.
    pub fn unturned(&self, [x, y, z]: Vec3) -> Vec3 {
        let [yaw, pitch, roll] = self.turn.map(|v| (-v).to_radians());
        let (mut u, mut h, mut v) = (x - self.at[0], y - self.at[1], z - self.at[2]);
        (u, v) = (u * yaw.cos() + v * yaw.sin(), -u * yaw.sin() + v * yaw.cos());
        (h, v) = (
            h * pitch.cos() - v * pitch.sin(),
            h * pitch.sin() + v * pitch.cos(),
        );
        (u, h) = (u * roll.cos() - h * roll.sin(), u * roll.sin() + h * roll.cos());
        [u, h, v]
    }

    /// Where the upright line through (x, z) passes through it, [low, high] feet, or None where it
    /// misses, or it stands near enough upright that it hardly would.
    pub fn span_at(&self, x: f64, z: f64) -> Option<[f64; 2]> {
        let n = self.up();
        if n[1].abs() < 0.05 {
            return None;
        }
        let [ax, ay, az] = self.at;
        let y = ay - (n[0] * (x - ax) + n[2] * (z - az)) / n[1];
        let [u, _, v] = self.unturned([x, y, z]);
        if !in_polygon(&self.outline, [u, v]) || self.holes().iter().any(|h| in_polygon(h, [u, v])) {
            return None;
        }
        let bottom = y - self.thickness / n[1];
        Some([y.min(bottom), y.max(bottom)])
    }

    fn holes(&self) -> &[Ring] {
        self.holes.as_deref().unwrap_or_default()
    }

    /// Its outline and holes as a polygon.
    fn polygon(&self) -> Polygon {
        let mut p = vec![self.outline.clone()];
        p.extend(self.holes().iter().cloned());
        p
    }

    /// It with polygon `p` as its outline and holes.
    fn with_polygon(&self, p: Polygon) -> SlabShape {
        let mut out = self.clone();
        let mut rings = p.into_iter();
        out.outline = rings.next().unwrap_or_default();
        let holes: Vec<Ring> = rings.collect();
        out.holes = (!holes.is_empty()).then_some(holes);
        out
    }

    fn area(&self) -> f64 {
        area(&self.outline).abs() - self.holes().iter().map(|h| area(h).abs()).sum::<f64>()
    }

    /// What's wrong with it, as messages; none when it's fine.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let finite = |l: &[f64]| l.iter().all(|v| v.is_finite());
        if !finite(&self.at) {
            out.push("needs at: [x, y, z]".to_string());
        }
        if !finite(&self.turn) {
            out.push("needs turn: [yaw, pitch, roll]".to_string());
        }
        let o = &self.outline;
        if o.len() < 3 || o.len() > MAX_CORNERS || !o.iter().all(|p| finite(p)) {
            out.push(format!("needs an outline of 3 to {MAX_CORNERS} [u, v] points"));
        } else if crosses(o) {
            out.push("has an outline whose edges cross".to_string());
        } else if area(o).abs() < 1e-6 {
            out.push("has an outline with no area".to_string());
        }
        if out.is_empty() {
            out.extend(self.hole_problems());
        }
        if !(self.thickness > 0.0 && self.thickness <= MAX_THICKNESS_FT) {
            out.push(format!(
                "needs a thickness over 0 and at most {MAX_THICKNESS_FT} ft"
            ));
        }
        out.extend(surface_problems(&self.surface));
        if self.rest.get("hull").is_some_and(|h| h != &Value::Bool(true)) {
            out.push("has hull, which can only be true".to_string());
        }
        if out.is_empty() {
            out.extend(self.stair_problems());
        }
        if out.is_empty() {
            let home = self.home();
            if self
                .top()
                .into_iter()
                .chain(self.bottom())
                .any(|p| length(sub(p, home)) > REACH_FT + 1e-6)
            {
                out.push(format!("reaches more than {REACH_FT} ft from its home corner"));
            }
        }
        out
    }

    fn hole_problems(&self) -> Vec<String> {
        let Some(holes) = &self.holes else {
            return Vec::new();
        };
        if holes.len() > MAX_HOLES || holes.iter().any(|h| h.len() < 3 || h.len() > MAX_CORNERS) {
            return vec![format!(
                "needs holes as up to {MAX_HOLES} lists of 3 to {MAX_CORNERS} [u, v] points"
            )];
        }
        for (n, hole) in holes.iter().enumerate() {
            let name = format!("hole {}", n + 1);
            if crosses(hole) || area(hole).abs() < 1e-6 {
                return vec![format!("has {name} whose edges cross, or with no area")];
            }
            if !hole.iter().all(|&p| in_polygon(&self.outline, p)) || edges_touch(hole, &self.outline) {
                return vec![format!("has {name} reaching outside its outline")];
            }
            for other in &holes[..n] {
                if edges_touch(hole, other) || in_polygon(other, hole[0]) || in_polygon(hole, other[0]) {
                    return vec![format!("has {name} overlapping another")];
                }
            }
        }
        Vec::new()
    }

    fn stair_problems(&self) -> Vec<String> {
        let Some(kind) = &self.kind else {
            return Vec::new();
        };
        if kind != "stairs" {
            return vec![format!("has kind {kind:?}, which isn't \"stairs\"")];
        }
        let o = &self.outline;
        let rectangle = o.len() == 4 && {
            let (w, l) = (o[1][0], o[2][1]);
            o[0] == [0.0, 0.0] && o[1][1] == 0.0 && o[2][0] == w && o[3] == [0.0, l] && w > 0.0 && l > 0.0
        };
        if !rectangle {
            return vec![
                "is stairs, so needs an outline [[0, 0], [width, 0], [width, length], [0, length]]".into(),
            ];
        }
        if self.holes.is_some() {
            return vec!["is stairs, so has no holes".into()];
        }
        if self.turn[2] != 0.0 || !(self.turn[1] < 0.0 && self.turn[1] >= -MAX_STAIR_DEG) {
            return vec![format!(
                "is stairs, so needs a turn [yaw, pitch, 0], pitch -{MAX_STAIR_DEG} to under 0"
            )];
        }
        if !self.steps.is_some_and(|s| (1..=MAX_STEPS).contains(&s)) {
            return vec![format!("is stairs, so needs 1 to {MAX_STEPS} steps")];
        }
        match self.rest.get("risers") {
            None | Some(Value::Null) => Vec::new(),
            Some(r) => surface_problems(r)
                .into_iter()
                .map(|p| format!("has risers that {p}"))
                .collect(),
        }
    }

    /// It with each cut ([u, v] points) taken out: what's left, as slabs. A cut inside it joins
    /// its holes; one reaching its edge cuts a notch, and one across it splits it in pieces.
    pub fn cut(&self, cuts: &[Ring]) -> Vec<SlabShape> {
        let cuts: Vec<Polygon> = cuts.iter().map(|c| vec![c.clone()]).collect();
        clip(ClipType::Difference, &[self.polygon()], &cuts)
            .into_iter()
            .map(|p| self.with_polygon(p))
            .collect()
    }

    /// It cut into pieces small enough to be slabs: squares `size` feet a side across its outline,
    /// each piece what's of it in one, keeping its holes. One small enough already comes back alone.
    pub fn split(&self, size: f64) -> Vec<SlabShape> {
        if !self.problems().iter().any(|p| p.starts_with("reaches")) {
            return vec![self.clone()];
        }
        let (u0, u1, v0, v1) = bounds(&self.outline);
        let mut out = Vec::new();
        let mut u = u0;
        while u < u1 - 1e-6 {
            let mut v = v0;
            while v < v1 - 1e-6 {
                let cell = vec![vec![[u, v], [u + size, v], [u + size, v + size], [u, v + size]]];
                for p in clip(ClipType::Intersection, &[self.polygon()], &[cell]) {
                    out.push(self.with_polygon(p));
                }
                v += size;
            }
            u += size;
        }
        out
    }
}

/// A ring's least and greatest u and v.
fn bounds(ring: &[[f64; 2]]) -> (f64, f64, f64, f64) {
    ring.iter()
        .fold((f64::MAX, f64::MIN, f64::MAX, f64::MIN), |(a, b, c, d), p| {
            (a.min(p[0]), b.max(p[0]), c.min(p[1]), d.max(p[1]))
        })
}

fn is_hex(v: &Value) -> bool {
    v.as_str().is_some_and(|s| {
        s.len() == 7
            && s.starts_with('#')
            && s[1..]
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
    })
}

fn is_preset(name: &str) -> bool {
    wanderdelve_render::slabs::pictures::PRESETS
        .iter()
        .any(|p| p.0 == name)
}

/// How many feet a surface's picture spans before it repeats.
pub fn repeat_ft(surface: &Value) -> f64 {
    let preset = |name: &str| {
        wanderdelve_render::slabs::pictures::PRESETS
            .iter()
            .find(|p| p.0 == name)
            .map_or(1.0, |p| p.2)
    };
    match surface {
        Value::String(name) => preset(name),
        Value::Object(s) => {
            if let Some(p) = s.get("preset").and_then(Value::as_str) {
                preset(p)
            } else if let Some(every) = s.get("tile").and_then(|t| t.get("every")).and_then(Value::as_f64) {
                every
            } else if let Some(p) = s.get("pattern").and_then(Value::as_str) {
                PATTERNS.iter().find(|q| q.0 == p).map_or(1.0, |q| q.1)
            } else {
                1.0
            }
        }
        _ => 1.0,
    }
}

/// What's wrong with a surface, as messages.
pub fn surface_problems(surface: &Value) -> Vec<String> {
    let s = match surface {
        Value::String(name) if is_preset(name) => return Vec::new(),
        Value::String(name) => return vec![format!("has surface {name:?}, which isn't a preset")],
        Value::Object(s) if s.get("color").is_some_and(is_hex) => s,
        _ => return vec!["needs a surface: a preset's name, or { color }".into()],
    };
    let mut out = Vec::new();
    if let Some(p) = s.get("pattern")
        && !p.as_str().is_some_and(|p| PATTERNS.iter().any(|q| q.0 == p))
    {
        out.push(format!("has pattern {p}, which isn't a ground pattern"));
    }
    if let Some(p) = s.get("preset")
        && !p.as_str().is_some_and(is_preset)
    {
        out.push(format!("has preset {p}, which isn't one"));
    }
    if ["preset", "pattern", "tile"]
        .iter()
        .filter(|k| s.contains_key(**k))
        .count()
        > 1
    {
        out.push("has more than one of a preset, a pattern and a tile".into());
    }
    if let Some(t) = s.get("tile") {
        let every = t.get("every").and_then(Value::as_f64).unwrap_or(0.0);
        let jitter = t.get("jitter").and_then(Value::as_f64).unwrap_or(-1.0);
        if !(t.get("image").is_some_and(Value::is_string) && every > 0.0 && (0.0..=1.0).contains(&jitter)) {
            out.push("has a tile without an image, a width (feet) and a jitter (0 to 1)".into());
        }
    }
    if let Some(p) = s.get("palette")
        && !p
            .as_array()
            .is_some_and(|l| l.len() <= 26 && l.iter().all(is_hex))
    {
        out.push("has a palette that isn't a list of up to 26 \"#rrggbb\" colors".into());
    }
    out
}

/// Where upright slab `wall` stands between heights low and high, as [x, z] rectangles, one for
/// each stretch of it at those heights.
pub fn wall_footprint(wall: &SlabShape, low: f64, high: f64) -> Vec<Ring> {
    let n = wall.up();
    if n[1].abs() >= 0.05 {
        return Vec::new();
    }
    let across = n[0].hypot(n[2]);
    let along = [-n[2] / across, n[0] / across];
    let flat = |ring: &[[f64; 2]]| -> Ring {
        wall.face(ring)
            .into_iter()
            .map(|[x, y, z]| [(x - wall.at[0]) * along[0] + (z - wall.at[2]) * along[1], y])
            .collect()
    };
    let s: Vec<f64> = wall
        .top()
        .iter()
        .map(|p| (p[0] - wall.at[0]) * along[0] + (p[2] - wall.at[2]) * along[1])
        .collect();
    let (s0, s1) = (
        s.iter().cloned().fold(f64::MAX, f64::min) - 1.0,
        s.iter().cloned().fold(f64::MIN, f64::max) + 1.0,
    );
    let band = vec![vec![[s0, low], [s1, low], [s1, high], [s0, high]]];
    let mut face = vec![flat(&wall.outline)];
    face.extend(wall.holes().iter().map(|h| flat(h)));
    let down = turned([0.0, -wall.thickness, 0.0], wall.turn);
    clip(ClipType::Intersection, &[face], &[band])
        .into_iter()
        .map(|p| {
            let (from, to) = p[0]
                .iter()
                .fold((f64::MAX, f64::MIN), |(a, b), q| (a.min(q[0]), b.max(q[0])));
            let at = |t: f64| [wall.at[0] + along[0] * t, wall.at[2] + along[1] * t];
            let (f, t) = (at(from), at(to));
            vec![
                f,
                t,
                [t[0] + down[0], t[1] + down[2]],
                [f[0] + down[0], f[1] + down[2]],
            ]
        })
        .collect()
}

/// A floor fitted inside the walls it runs into: what's left once each wall's footprint at the
/// floor's height is cut out, strips under NARROW_FT wide going too. None when no wall reaches it
/// or what's left would be no good.
pub fn fit_floor(floor: &SlabShape, walls: &[SlabShape]) -> Option<Vec<SlabShape>> {
    if floor.up()[1] < 0.95 {
        return None;
    }
    let ys: Vec<f64> = floor
        .top()
        .into_iter()
        .chain(floor.bottom())
        .map(|p| p[1])
        .collect();
    let (low, high) = (
        ys.iter().cloned().fold(f64::MAX, f64::min) + 0.01,
        ys.iter().cloned().fold(f64::MIN, f64::max) - 0.01,
    );
    let y = floor.at[1];
    let cuts: Vec<Ring> = walls
        .iter()
        .flat_map(|w| wall_footprint(w, low, high))
        .map(|ring| {
            ring.into_iter()
                .map(|[x, z]| {
                    let [u, _, v] = floor.unturned([x, y, z]);
                    [u, v]
                })
                .collect()
        })
        .collect();
    if cuts.is_empty() {
        return None;
    }
    let pieces: Vec<SlabShape> = floor
        .cut(&cuts)
        .into_iter()
        .filter(|p| area(&p.outline).abs() / perimeter(&p.outline) >= NARROW_FT / 2.0)
        .collect();
    if (pieces.iter().map(SlabShape::area).sum::<f64>() - floor.area()).abs() < 0.01 {
        return None;
    }
    (!pieces.iter().any(|p| !p.problems().is_empty())).then_some(pieces)
}

/// How high a ring reaches over u, in its second coordinate.
fn top_at(polygon: &[[f64; 2]], u: f64) -> f64 {
    let mut top = f64::NEG_INFINITY;
    for (i, a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        if a[0].min(b[0]) <= u && u <= a[0].max(b[0]) {
            let h = if a[0] == b[0] {
                a[1].max(b[1])
            } else {
                a[1] + (u - a[0]) * (b[1] - a[1]) / (b[0] - a[0])
            };
            top = top.max(h);
        }
    }
    top
}

/// How far along a line from `from` in direction `along` it crosses the ground edge a to b.
fn crossing(from: Vec3, along: Vec3, a: [f64; 2], b: [f64; 2]) -> Option<f64> {
    let (dx, dz) = (along[0], along[2]);
    let (ex, ez) = (b[0] - a[0], b[1] - a[1]);
    let c = dx * ez - dz * ex;
    if c.abs() < 1e-12 {
        return None;
    }
    let (fx, fz) = (a[0] - from[0], a[1] - from[2]);
    let t = (fx * ez - fz * ex) / c;
    let s = (fx * dz - fz * dx) / c;
    (-1e-9..=1.0 + 1e-9).contains(&s).then_some(t)
}

/// Points along a line with those in a straight run between their neighbours left out.
fn straightened(points: &[[f64; 2]]) -> Ring {
    let mut out = vec![points[0]];
    for i in 1..points.len() - 1 {
        let (a, b, c) = (out[out.len() - 1], points[i], points[i + 1]);
        if ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() > 1e-6 {
            out.push(b);
        }
    }
    out.push(points[points.len() - 1]);
    out
}

/// A wall raised, or cut down, to meet the undersides of roofs over it: its top edge follows the
/// lowest roof over each point along it. Its foot, doorways and windows stay. With `any_size`, a
/// wall too big for one slab is still given, for split to cut up. Err says why it can't.
pub fn raise_wall(wall: &SlabShape, roofs: &[SlabShape], any_size: bool) -> Result<SlabShape, String> {
    let n = wall.up();
    let up = turn_point([0.0, 0.0, 1.0], wall.turn)[1];
    if n[1].abs() >= 0.05 || (up.abs() - 1.0).abs() > 1e-6 {
        return Err("isn't standing straight up".into());
    }
    let (u0, u1, _, _) = bounds(&wall.outline);
    let to_w = |p: &[f64; 2]| [p[0], p[1] * up];
    let outline: Ring = wall.outline.iter().map(to_w).collect();
    let lowest_top = outline
        .iter()
        .map(|p| top_at(&outline, p[0]))
        .fold(f64::MAX, f64::min);
    let base = wall.face(&[[0.0, 0.0]])[0];
    let along = sub(wall.face(&[[1.0, 0.0]])[0], base);
    let down = turned([0.0, -wall.thickness, 0.0], wall.turn);
    let faces = [base, add(base, down)];
    struct Under {
        ground: Ring,
        lines: [[f64; 2]; 2],
    }
    let undersides: Vec<Under> = roofs
        .iter()
        .map(|roof| {
            let bottom = roof.bottom();
            let m = roof.up();
            let [x0, y0, z0] = bottom[0];
            let height = |p: Vec3| y0 - (m[0] * (p[0] - x0) + m[2] * (p[2] - z0)) / m[1];
            Under {
                ground: bottom.iter().map(|p| [p[0], p[2]]).collect(),
                lines: faces.map(|f| {
                    let a = height(f);
                    [a - wall.at[1], height(add(f, along)) - a]
                }),
            }
        })
        .collect();
    let point = |k: usize, u: f64| add(faces[k], along.map(|v| v * u));
    let mut breaks = vec![u0, u1];
    for k in 0..2 {
        for under in &undersides {
            let g = &under.ground;
            for i in 0..g.len() {
                if let Some(u) = crossing(point(k, 0.0), along, g[i], g[(i + 1) % g.len()])
                    && u > u0
                    && u < u1
                {
                    breaks.push(u);
                }
            }
        }
        for i in 0..undersides.len() {
            for j in i + 1..undersides.len() {
                let ([a, b], [c, d]) = (undersides[i].lines[k], undersides[j].lines[k]);
                if (b - d).abs() > 1e-9 {
                    let u = (c - a) / (b - d);
                    if u > u0 && u < u1 {
                        breaks.push(u);
                    }
                }
            }
        }
    }
    breaks.sort_by(f64::total_cmp);
    breaks.dedup();
    let mut curve: Ring = Vec::new();
    for w in breaks.windows(2) {
        let (from, to) = (w[0], w[1]);
        if to - from < 1e-6 {
            continue;
        }
        let middle = (from + to) / 2.0;
        let mut lines = [[0.0; 2]; 2];
        for (k, line) in lines.iter_mut().enumerate() {
            let [x, _, z] = point(k, middle);
            let lowest = undersides
                .iter()
                .filter(|un| in_polygon(&un.ground, [x, z]))
                .map(|un| un.lines[k])
                .reduce(|low, l| {
                    if l[0] + l[1] * middle < low[0] + low[1] * middle {
                        l
                    } else {
                        low
                    }
                });
            *line = lowest.ok_or("isn't under the roof all along")?;
        }
        let at = |u: f64| lines.iter().map(|l| l[0] + l[1] * u).fold(f64::MAX, f64::min);
        let ([a, b], [c, d]) = (lines[0], lines[1]);
        if curve.is_empty() {
            curve.push([from, at(from)]);
        }
        if (b - d).abs() > 1e-9 {
            let meet = (c - a) / (b - d);
            if meet > from + 1e-6 && meet < to - 1e-6 {
                curve.push([meet, at(meet)]);
            }
        }
        curve.push([to, at(to)]);
    }
    if curve.is_empty() {
        return Err("has no length".into());
    }
    let roof_line = straightened(&curve);
    if roof_line.iter().any(|p| p[1] < 0.5) {
        return Err("would be under half a foot tall somewhere".into());
    }
    let mut below_ring = vec![[u0, -1e4], [u1, -1e4]];
    below_ring.extend(roof_line.iter().rev());
    let above = vec![
        [u0, lowest_top - 0.01],
        [u1, lowest_top - 0.01],
        [u1, 1e4],
        [u0, 1e4],
    ];
    let joined = clip(ClipType::Union, &[vec![outline], vec![above]], &[]);
    let raised = clip(ClipType::Intersection, &joined, &[vec![below_ring]]);
    let holes: Vec<Polygon> = wall
        .holes()
        .iter()
        .map(|h| vec![h.iter().map(to_w).collect()])
        .collect();
    let left = if holes.is_empty() {
        raised
    } else {
        clip(ClipType::Difference, &raised, &holes)
    };
    if left.len() != 1 {
        return Err("would come apart".into());
    }
    let back = |ring: &Ring| -> Ring { ring.iter().map(|p| [tidy(p[0]), tidy(p[1] * up)]).collect() };
    let polygon: Polygon = left[0].iter().map(back).collect();
    let raised = wall.with_polygon(polygon);
    let problem = raised
        .problems()
        .into_iter()
        .find(|p| !(any_size && p.starts_with("reaches")));
    match problem {
        Some(p) => Err(format!("would be a slab that {p}")),
        None => Ok(raised),
    }
}

/// How many steps a flight rising `rise` ft has by default.
pub fn default_steps(rise: f64) -> u32 {
    ((rise / STEP_FT).round() as i64).clamp(1, i64::from(MAX_STEPS)) as u32
}

/// A flight of stairs whose bottom edge runs from `a` to `b`, level at a's height, its top edge
/// `run` ft across from it, to the right looking from a to b, and `rise` ft up. `risers` is their
/// surface, Some(null) for none, or None for the treads'. None where it'd have no size.
pub fn stair_slab(
    a: Vec3,
    b: Vec3,
    run: f64,
    rise: f64,
    stuff: &Stuff,
    risers: Option<Value>,
    steps: Option<u32>,
) -> Option<SlabShape> {
    let width = (b[0] - a[0]).hypot(b[2] - a[2]);
    let len = run.hypot(rise);
    if width < 0.5 || run <= 0.0 || len < 0.5 {
        return None;
    }
    let yaw = (-(b[2] - a[2])).atan2(b[0] - a[0]).to_degrees();
    let pitch = -rise.atan2(run).to_degrees();
    let mut rest = Map::new();
    if let Some(r) = risers {
        rest.insert("risers".into(), r);
    }
    Some(SlabShape {
        kind: Some("stairs".into()),
        at: a.map(round3),
        turn: [round3(yaw), round3(pitch), 0.0],
        outline: vec![
            [0.0, 0.0],
            [round3(width), 0.0],
            [round3(width), round3(len)],
            [0.0, round3(len)],
        ],
        thickness: stuff.thickness,
        surface: stuff.surface.clone(),
        steps: Some(steps.unwrap_or_else(|| default_steps(rise))),
        rest,
        ..SlabShape::default()
    })
}

/// A plane through `a`, u along a to b and n its top face's normal: the slab's at and turn, and
/// a point's [u, v] on it.
fn plane_of(a: Vec3, b: Vec3, n: Vec3) -> (Vec3, Vec3, impl Fn(Vec3) -> [f64; 2]) {
    let u = unit(sub(b, a));
    let v = cross(u, n);
    let pitch = (-v[1].clamp(-1.0, 1.0)).asin();
    let (yaw, roll) = if v[1].abs() < 0.9999999 {
        (v[0].atan2(v[2]), u[1].atan2(n[1]))
    } else {
        ((-u[2]).atan2(u[0]), 0.0)
    };
    let deg = |r: f64| round3(r.to_degrees());
    (
        a.map(round3),
        [deg(yaw), deg(pitch), deg(roll)],
        move |p: Vec3| [round3(dot(sub(p, a), u)), round3(dot(sub(p, a), v))],
    )
}

/// A plain slab whose top face is the quadrilateral a, b, d, c: a ramp drawn as its bottom edge,
/// a to b, then its top edge, c to d. d moves into the plane a, b and c make. None where they make
/// no plane, or one too near upright to walk.
pub fn ramp_slab(a: Vec3, b: Vec3, c: Vec3, d: Vec3, stuff: &Stuff) -> Option<SlabShape> {
    let ab = sub(b, a);
    let mut n = cross(ab, sub(c, a));
    if length(ab) < 0.5 || length(n) < 1e-6 {
        return None;
    }
    n = unit(n);
    if n[1] < 0.0 {
        n = n.map(|v| -v);
    }
    if n[1] < 0.05 {
        return None;
    }
    let d = [
        d[0],
        a[1] - (n[0] * (d[0] - a[0]) + n[2] * (d[2] - a[2])) / n[1],
        d[2],
    ];
    let (at, turn, uv) = plane_of(a, b, n);
    let mut outline: Ring = [a, b, d, c].into_iter().map(&uv).collect();
    if crosses(&outline) {
        outline = [a, b, c, d].into_iter().map(&uv).collect();
    }
    Some(SlabShape {
        at,
        turn,
        outline,
        thickness: stuff.thickness,
        surface: stuff.surface.clone(),
        ..SlabShape::default()
    })
}

/// The slab through corners a, b and c, at any tilt: its top face up, or toward `toward` when it
/// stands upright. None when the corners are nearer than half a foot or in a line.
pub fn triangle_slab(a: Vec3, b: Vec3, c: Vec3, stuff: &Stuff, toward: Vec3) -> Option<SlabShape> {
    let ab = sub(b, a);
    let mut n = cross(ab, sub(c, a));
    if length(ab) < 0.5 || length(sub(c, a)) < 0.5 || length(sub(c, b)) < 0.5 || length(n) < 1e-6 {
        return None;
    }
    n = unit(n);
    let up = if n[1].abs() > 0.02 { n[1] } else { dot(n, toward) };
    if up < 0.0 {
        n = n.map(|v| -v);
    }
    let (at, turn, uv) = plane_of(a, b, n);
    let outline = [a, b, c].into_iter().map(uv).collect();
    Some(SlabShape {
        at,
        turn,
        outline,
        thickness: stuff.thickness,
        surface: stuff.surface.clone(),
        ..SlabShape::default()
    })
}

/// The longest a piece of a cut-up rectangle can be along a side with `room` feet to spare: a
/// whole number of `every` where that fits.
fn piece_ft(room: f64, every: f64) -> f64 {
    let room = MAX_PIECE_FT.min(room - 0.01);
    if room < 1.0 {
        0.0
    } else if every <= room {
        (room / every).floor() * every
    } else {
        room
    }
}

/// 0 to `length` (either way) cut into pieces `step` long and what's left, as [start, size].
fn cuts(length: f64, step: f64) -> Vec<[f64; 2]> {
    let sign = length.signum();
    let mut out = Vec::new();
    let mut at = 0.0;
    while at < length.abs() - 1e-6 {
        out.push([tidy(sign * at), tidy(sign * step.min(length.abs() - at))]);
        at += step;
    }
    out
}

/// A wall from `from` to `to`, standing `height` feet over `from`, its foot at `foot`.
pub fn wall_slab(from: Vec3, to: Vec3, foot: f64, height: f64, stuff: &Stuff) -> SlabShape {
    let (dx, dz) = (to[0] - from[0], to[2] - from[2]);
    let len = tidy(dx.hypot(dz));
    let tall = tidy(from[1] + height - foot);
    let yaw = ((-dz).atan2(dx).to_degrees() * 10.0).round() / 10.0 + 0.0;
    SlabShape {
        at: [from[0], foot, from[2]],
        turn: [yaw, -90.0, 0.0],
        outline: vec![[0.0, 0.0], [len, 0.0], [len, tall], [0.0, tall]],
        thickness: stuff.thickness,
        surface: stuff.surface.clone(),
        ..SlabShape::default()
    }
}

/// A floor from one corner to the opposite, `a` to `b`, its sides square to `yaw`, lying on a's
/// level. None for one with no size.
pub fn rectangle_slab(a: Vec3, b: Vec3, yaw: f64, stuff: &Stuff) -> Option<SlabShape> {
    let r = yaw.to_radians();
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let (w, d) = (
        tidy(dx * r.cos() - dz * r.sin()),
        tidy(dx * r.sin() + dz * r.cos()),
    );
    if w.abs() < 0.1 || d.abs() < 0.1 {
        return None;
    }
    Some(SlabShape {
        at: [a[0], a[1] + stuff.thickness, a[2]].map(tidy),
        turn: [yaw, 0.0, 0.0],
        outline: vec![[0.0, 0.0], [w, 0.0], [w, d], [0.0, d]],
        thickness: stuff.thickness,
        surface: stuff.surface.clone(),
        ..SlabShape::default()
    })
}

/// A floor lying on the level its corners are on: its top `thickness` over them.
pub fn floor_slab(corners: &[Vec3], stuff: &Stuff) -> Option<SlabShape> {
    let [x0, y0, z0] = *corners.first()?;
    Some(SlabShape {
        at: [x0, y0 + stuff.thickness, z0].map(tidy),
        turn: [0.0; 3],
        outline: corners
            .iter()
            .map(|p| [tidy(p[0] - x0), tidy(p[2] - z0)])
            .collect(),
        thickness: stuff.thickness,
        surface: stuff.surface.clone(),
        ..SlabShape::default()
    })
}

/// A slab standing up along the line from its first corner to its second, its face through all
/// its corners, as a gable end. None for fewer than two corners, or two on one spot.
pub fn face_slab(corners: &[Vec3], stuff: &Stuff) -> Option<SlabShape> {
    let (a, b) = (*corners.first()?, *corners.get(1)?);
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let len = dx.hypot(dz);
    if len < 1e-9 {
        return None;
    }
    let (ux, uz) = (dx / len, dz / len);
    let yaw = ((-dz).atan2(dx).to_degrees() * 10.0).round() / 10.0 + 0.0;
    Some(SlabShape {
        at: a.map(tidy),
        turn: [yaw, -90.0, 0.0],
        outline: corners
            .iter()
            .map(|p| [tidy((p[0] - a[0]) * ux + (p[2] - a[2]) * uz), tidy(p[1] - a[1])])
            .collect(),
        thickness: stuff.thickness,
        surface: stuff.surface.clone(),
        ..SlabShape::default()
    })
}

/// A rectangle floor as slabs, cut up as it needs to be. One too big to cut comes whole, to show
/// what's wrong.
pub fn rectangle_pieces(a: Vec3, b: Vec3, yaw: f64, stuff: &Stuff) -> Vec<SlabShape> {
    let Some(whole) = rectangle_slab(a, b, yaw, stuff) else {
        return Vec::new();
    };
    let (w, d) = (whole.outline[1][0], whole.outline[2][1]);
    let side = piece_ft(
        ((REACH_FT.powi(2) - stuff.thickness.powi(2)) / 2.0).sqrt(),
        repeat_ft(&stuff.surface),
    );
    if w.abs().max(d.abs()) > MAX_RECTANGLE_FT || side < 1.0 {
        return vec![whole];
    }
    let r = yaw.to_radians();
    let mut out = Vec::new();
    for [u, du] in cuts(w, side) {
        for [v, dv] in cuts(d, side) {
            let at = [
                whole.at[0] + u * r.cos() + v * r.sin(),
                whole.at[1],
                whole.at[2] - u * r.sin() + v * r.cos(),
            ]
            .map(tidy);
            out.push(SlabShape {
                at,
                outline: vec![[0.0, 0.0], [du, 0.0], [du, dv], [0.0, dv]],
                ..whole.clone()
            });
        }
    }
    out
}

/// A level floor over `points` ([x, z], in order round it), its top at `top`, as slabs cut into
/// squares. Empty for fewer than three points, edges that cross, or no area.
pub fn polygon_pieces(points: &[[f64; 2]], top: f64, stuff: &Stuff) -> Vec<SlabShape> {
    let ring: Ring = points.iter().map(|p| [tidy(p[0]), tidy(p[1])]).collect();
    if ring.len() < 3 || crosses(&ring) || area(&ring).abs() < 1e-6 {
        return Vec::new();
    }
    let side = piece_ft(
        ((REACH_FT.powi(2) - stuff.thickness.powi(2)) / 2.0).sqrt(),
        repeat_ft(&stuff.surface),
    );
    if side < 1.0 {
        return Vec::new();
    }
    let (x0, x1, z0, z1) = bounds(&ring);
    let mut out = Vec::new();
    for [u, du] in cuts(x1 - x0, side) {
        for [v, dv] in cuts(z1 - z0, side) {
            let (sx, sz) = (x0 + u, z0 + v);
            let square = vec![vec![[sx, sz], [sx + du, sz], [sx + du, sz + dv], [sx, sz + dv]]];
            for p in clip(ClipType::Intersection, &[vec![ring.clone()]], &[square]) {
                let [ax, az] = p[0][0];
                let local =
                    |r: &Ring| -> Ring { r.iter().map(|q| [tidy(q[0] - ax), tidy(q[1] - az)]).collect() };
                let mut rings = p.iter().map(local);
                let outline = rings.next().unwrap_or_default();
                let holes: Vec<Ring> = rings.collect();
                out.push(SlabShape {
                    at: [tidy(ax), tidy(top), tidy(az)],
                    turn: [0.0; 3],
                    outline,
                    holes: (!holes.is_empty()).then_some(holes),
                    thickness: stuff.thickness,
                    surface: stuff.surface.clone(),
                    ..SlabShape::default()
                });
            }
        }
    }
    out
}

/// A rectangle wall as slabs, cut along its length as it needs to be. One too tall to cut comes
/// whole.
pub fn wall_pieces(from: Vec3, to: Vec3, foot: f64, height: f64, stuff: &Stuff) -> Vec<SlabShape> {
    let whole = wall_slab(from, to, foot, height, stuff);
    let (len, tall) = (whole.outline[1][0], whole.outline[2][1]);
    let step = piece_ft(
        (REACH_FT.powi(2) - tall.powi(2) - stuff.thickness.powi(2))
            .max(0.0)
            .sqrt(),
        repeat_ft(&stuff.surface),
    );
    if len > MAX_RECTANGLE_FT || step < 1.0 || len < 1e-9 {
        return vec![whole];
    }
    let (ux, uz) = ((to[0] - from[0]) / len, (to[2] - from[2]) / len);
    cuts(len, step)
        .into_iter()
        .map(|[s, ds]| SlabShape {
            at: [from[0] + ux * s, whole.at[1], from[2] + uz * s].map(tidy),
            outline: vec![[0.0, 0.0], [ds, 0.0], [ds, tall], [0.0, tall]],
            ..whole.clone()
        })
        .collect()
}

/// A roof's settings.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Roof {
    /// flat, shed, gable or hip.
    pub style: String,
    /// Degrees.
    #[serde(default = "default_pitch")]
    pub pitch: f64,
    /// Feet past the walls.
    #[serde(default)]
    pub overhang: f64,
    /// A gable's ridge along the yaw's u (0) or v (1), rather than the longer side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ridge: Option<u8>,
    /// Which way a shed rises, [x, z] across the ground, rather than across the shorter side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rising: Option<[f64; 2]>,
}

fn default_pitch() -> f64 {
    30.0
}

/// A room from one corner of its floor to the opposite: the floor's pieces, then a wall along each
/// edge standing `height` over the floor's top, its thickness inward. `foot_under(from, to)` gives
/// a wall's foot. With `roof`, a roof goes over it, its eaves on the walls' tops, and the walls
/// rise to meet it.
pub fn room_pieces(
    a: Vec3,
    b: Vec3,
    yaw: f64,
    height: f64,
    stuff: &Stuff,
    foot_under: &dyn Fn(Vec3, Vec3) -> f64,
    roof: Option<&Roof>,
) -> Vec<SlabShape> {
    let floor = rectangle_pieces(a, b, yaw, stuff);
    if floor.is_empty() {
        return Vec::new();
    }
    let r = yaw.to_radians();
    let (w, d) = (
        (b[0] - a[0]) * r.cos() - (b[2] - a[2]) * r.sin(),
        (b[0] - a[0]) * r.sin() + (b[2] - a[2]) * r.cos(),
    );
    let t = stuff.thickness;
    let top = a[1] + t;
    let corner = |u: f64, v: f64| {
        [
            a[0] + u * r.cos() + v * r.sin(),
            top,
            a[2] - u * r.sin() + v * r.cos(),
        ]
        .map(tidy)
    };
    let mut ring = [corner(0.0, 0.0), corner(w, 0.0), corner(w, d), corner(0.0, d)];
    let (p, q) = (ring[0], ring[1]);
    let middle = corner(w / 2.0, d / 2.0);
    if (middle[0] - p[0]) * -(q[2] - p[2]) + (middle[2] - p[2]) * (q[0] - p[0]) < 0.0 {
        ring.reverse();
    }
    let mut walls = Vec::new();
    for i in 0..4 {
        let (mut from, mut to) = (ring[i], ring[(i + 1) % 4]);
        if i % 2 == 1 {
            let len = (to[0] - from[0]).hypot(to[2] - from[2]);
            if len <= 2.0 * t + 0.1 {
                continue;
            }
            let (ux, uz) = ((to[0] - from[0]) / len, (to[2] - from[2]) / len);
            (from, to) = (
                [from[0] + ux * t, top, from[2] + uz * t].map(tidy),
                [to[0] - ux * t, top, to[2] - uz * t].map(tidy),
            );
        }
        walls.extend(wall_pieces(from, to, foot_under(from, to), height, stuff));
    }
    let mut out = floor;
    let Some(roof) = roof else {
        out.extend(walls);
        return out;
    };
    let eaves = top + height;
    let roofs = roof_pieces([a[0], eaves, a[2]], [b[0], eaves, b[2]], yaw, roof, stuff);
    out.extend(
        walls
            .into_iter()
            .map(|w| raise_wall(&w, &roofs, false).unwrap_or(w)),
    );
    out.extend(roofs);
    out
}

/// A roof over a rectangle from corner `a` to the opposite `b`, square to `yaw`, as slabs: its
/// underside at a's level along the rectangle's edges, sloping up `pitch` degrees, and running on
/// `overhang` feet past them. Slopes too big for one slab are cut up, their pieces sharing an `at`.
pub fn roof_pieces(a: Vec3, b: Vec3, yaw: f64, roof: &Roof, stuff: &Stuff) -> Vec<SlabShape> {
    let r = yaw.to_radians();
    let axes = [[r.cos(), -r.sin()], [r.sin(), r.cos()]];
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let [w, d] = axes.map(|[x, z]| dx * x + dz * z);
    if w.abs() < 1.0 || d.abs() < 1.0 {
        return Vec::new();
    }
    let corner = [
        a[0] + w.min(0.0) * axes[0][0] + d.min(0.0) * axes[1][0],
        a[2] + w.min(0.0) * axes[0][1] + d.min(0.0) * axes[1][1],
    ];
    let mut first = if w.abs() >= d.abs() { 0 } else { 1 };
    if roof.style == "gable"
        && let Some(ridge) = roof.ridge
    {
        first = usize::from(ridge.min(1));
    }
    if roof.style == "shed"
        && let Some(rising) = roof.rising
    {
        first = if (rising[0] * axes[0][0] + rising[1] * axes[0][1]).abs() > 0.5 {
            1
        } else {
            0
        };
    }
    let (along, across) = if first == 0 {
        (axes[0], axes[1])
    } else {
        (axes[1], axes[0])
    };
    let (bw, bd) = if first == 0 {
        (w.abs(), d.abs())
    } else {
        (d.abs(), w.abs())
    };
    let falling = roof.style == "shed"
        && roof
            .rising
            .is_some_and(|q| q[0] * across[0] + q[1] * across[1] < 0.0);
    let world = |[x, z]: [f64; 2]| {
        [
            corner[0] + x * along[0] + z * across[0],
            corner[1] + x * along[1] + z * across[1],
        ]
    };
    let o = roof.overhang;
    let h = bd / 2.0;
    let angle = if roof.style == "flat" {
        0.0
    } else {
        roof.pitch.to_radians()
    };
    let box_ = vec![[-o, -o], [bw + o, -o], [bw + o, bd + o], [-o, bd + o]];
    type Facet = (Ring, [f64; 2], [f64; 2]);
    let facets: Vec<Facet> = match roof.style.as_str() {
        "flat" => vec![(box_, [0.0, 1.0], [0.0, 0.0])],
        "shed" => vec![(
            box_,
            if falling { [0.0, -1.0] } else { [0.0, 1.0] },
            [0.0, if falling { bd } else { 0.0 }],
        )],
        "gable" => vec![
            (
                vec![[-o, -o], [bw + o, -o], [bw + o, h], [-o, h]],
                [0.0, 1.0],
                [0.0, 0.0],
            ),
            (
                vec![[-o, h], [bw + o, h], [bw + o, bd + o], [-o, bd + o]],
                [0.0, -1.0],
                [0.0, bd],
            ),
        ],
        "hip" => vec![
            (
                vec![[-o, -o], [bw + o, -o], [bw - h, h], [h, h]],
                [0.0, 1.0],
                [0.0, 0.0],
            ),
            (
                vec![[-o, bd + o], [h, h], [bw - h, h], [bw + o, bd + o]],
                [0.0, -1.0],
                [0.0, bd],
            ),
            (vec![[-o, -o], [h, h], [-o, bd + o]], [1.0, 0.0], [0.0, 0.0]),
            (
                vec![[bw + o, -o], [bw + o, bd + o], [bw - h, h]],
                [-1.0, 0.0],
                [bw, 0.0],
            ),
        ],
        _ => return Vec::new(),
    };
    let t = stuff.thickness;
    let side = MAX_PIECE_FT.min((REACH_FT - t - 1.0) / (2.0 + angle.tan().powi(2)).sqrt());
    let mut out = Vec::new();
    for (plan, up, eave) in facets {
        let mut ring: Ring = Vec::new();
        for (i, p) in plan.iter().enumerate() {
            if i == 0 || (p[0] - plan[i - 1][0]).hypot(p[1] - plan[i - 1][1]) > 1e-6 {
                ring.push(*p);
            }
        }
        if ring.len() < 3 {
            continue;
        }
        let (ux, uz) = (
            up[0] * along[0] + up[1] * across[0],
            up[0] * along[1] + up[1] * across[1],
        );
        let turn = [tidy(ux.atan2(uz).to_degrees()), tidy(-angle.to_degrees()), 0.0];
        let height = |[x, z]: [f64; 2]| {
            a[1] + t / angle.cos() + angle.tan() * ((x - eave[0]) * up[0] + (z - eave[1]) * up[1])
        };
        let start = ring[0];
        let at = world(start);
        let top = [at[0], height(start), at[1]].map(tidy);
        let outline_of = |points: &Ring| -> Ring {
            points
                .iter()
                .map(|&p| {
                    let [x, z] = world(p);
                    let (ex, ez) = (x - at[0], z - at[1]);
                    [tidy(ex * uz - ez * ux), tidy((ex * ux + ez * uz) / angle.cos())]
                })
                .collect()
        };
        let (x0, x1, z0, z1) = bounds(&ring);
        let mut cx = x0;
        while cx < x1 - 1e-6 {
            let mut cz = z0;
            while cz < z1 - 1e-6 {
                let cell = vec![vec![
                    [cx, cz],
                    [cx + side, cz],
                    [cx + side, cz + side],
                    [cx, cz + side],
                ]];
                for p in clip(ClipType::Intersection, &[vec![ring.clone()]], &[cell]) {
                    let outline = outline_of(&p[0]);
                    if area(&outline).abs() > 0.01 {
                        out.push(SlabShape {
                            at: top,
                            turn,
                            outline,
                            thickness: t,
                            surface: stuff.surface.clone(),
                            ..SlabShape::default()
                        });
                    }
                }
                cz += side;
            }
            cx += side;
        }
    }
    out
}

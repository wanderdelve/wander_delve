//! The shapes of slabs, as the old browser editor made and checked them (`client/src/world/slabs.js`
//! and `client/src/create/slabTool.js`): level floors and polygons cut into pieces small enough to
//! be slabs, stairs, ramps, and the checks a slab must pass. Walls, roofs and hulls are structures'
//! work, so these are the platforms, decks, docks and steps structures don't make.
//!
//! A slab is `{ at, turn, outline, holes, thickness, surface, kind, steps, risers, hull }`: `at` a
//! point on its top face, `turn` [yaw, pitch, roll] degrees applied roll, pitch, yaw, `outline` its
//! top face as [u, v] points from `at` before turning, `holes` right through it. Slabs already
//! holding holes or a hull keep them, and are checked with them.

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

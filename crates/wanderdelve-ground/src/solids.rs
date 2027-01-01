//! Object solids: what stands in the way of walkers, what they stand on, and what blocks sight,
//! worked out from a built object's pieces as client/src/world/solid.js works them out, by the same
//! rules, and checked against the same cases (game-server/internal/worlds/testdata/solids.json). A
//! kind's recipe for it comes in its kinds entry (kinds.rs), as the client writes it.
//!
//! A solid is convex parts, each the planes round it, in the object's own feet at scale 1, less its
//! holes. Along a line it's stretches, each ending at a face whose normal says which way it faces.

use std::f64::consts::PI;

use serde::Deserialize;

use crate::geom::{Vec3, add3, cross3, dot3, sub3, turn_point, unit3};
use crate::slabs::slope_of_up;
use crate::things::in_ring;

const TUBE_BLOCK_FT: f64 = 1.0;
const TUBE_SIDES: usize = 8;
const SHAPE_SIDES: usize = 12;
const SOLID_EPS: f64 = 1e-9;
/// How finely a line of sight through a sight cut is looked along, in the object's feet.
const SOLID_SIGHT_STEP_FT: f64 = 0.25;

/// How high over the ground under it a low-blocking object stands in the way, and is stood on
/// (client/src/world/solid.js LOW_BLOCKING_FT).
pub const LOW_BLOCKING_FT: f64 = 6.0;

/// A piece as a solid recipe keeps it.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct SolidPiece {
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub size: Vec3,
    #[serde(default)]
    pub at: Vec3,
    #[serde(default)]
    pub turn: Vec3,
    pub taper: Option<f64>,
    #[serde(default)]
    pub cut: bool,
    #[serde(default)]
    pub tubes: Vec<String>,
    #[serde(default)]
    pub sides: usize,
    pub aspect: Option<f64>,
    /// In a repeating object, whether it's put once a segment or once past the last; None for one
    /// that stays where it is.
    #[serde(default)]
    pub repeat: Option<Repeat>,
}

/// How a repeating object's piece is put for its segments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    /// Once a segment, a step further each time.
    Each,
    /// Once, past the last segment: where it is for one, a step further for each more.
    End,
}

/// What a kind's solid is worked out from.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SolidRecipe {
    #[serde(default)]
    pub pieces: Vec<SolidPiece>,
    #[serde(default)]
    pub walk_through: bool,
    /// The kind's default blocking is low (placement_blocking).
    #[serde(default)]
    pub low_blocking: bool,
    pub blocks_sight: Option<bool>,
    #[serde(default)]
    pub sight_cuts: Vec<SightCut>,
}

impl SolidRecipe {
    /// It with `segments` segments `step` apart: each piece marked to repeat each segment put that
    /// many times, a step further each time, and each marked for the end a step further for each
    /// segment past the first. Its sight cuts stay as they are.
    pub fn repeated(&self, step: Vec3, segments: u16) -> SolidRecipe {
        let n = usize::from(segments.max(1));
        let moved = |p: &SolidPiece, k: usize| SolidPiece {
            at: add3(p.at, step.map(|v| v * k as f64)),
            ..p.clone()
        };
        let pieces = self
            .pieces
            .iter()
            .flat_map(|p| match p.repeat {
                None => vec![p.clone()],
                Some(Repeat::Each) => (0..n).map(|k| moved(p, k)).collect(),
                Some(Repeat::End) => vec![moved(p, n - 1)],
            })
            .collect();
        SolidRecipe {
            pieces,
            ..self.clone()
        }
    }
}

/// A sight cut as line of sight tests it (client/src/world/sightCut.js keeps the same rules): an
/// opening through an object's solid for sight alone, in the object's own axes at scale 1, y = 0
/// where it's seated. An outline swept both ways along `along`, or out from `from` as a cone.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct SightCut {
    pub along: Option<Vec3>,
    pub from: Option<Vec3>,
    #[serde(default)]
    pub outline: Vec<Vec3>,
}

impl SightCut {
    /// Whether a point in the object's own axes is in the cut.
    pub fn holds(&self, p: Vec3) -> bool {
        if let Some(from) = self.from {
            let corners: Vec<Vec3> = self.outline.iter().map(|o| sub3(*o, from)).collect();
            let sum = corners.iter().fold([0.0; 3], |s, c| add3(s, *c));
            let axis = unit3(sum);
            let r = sub3(p, from);
            let t = dot3(r, axis);
            if t <= 1e-9 {
                return false;
            }
            let (u, w) = across(axis);
            let ring: Vec<[f64; 2]> = corners
                .iter()
                .map(|q| {
                    let along = dot3(*q, axis).max(1e-6);
                    [dot3(*q, u) / along, dot3(*q, w) / along]
                })
                .collect();
            return in_ring(&ring, dot3(r, u) / t, dot3(r, w) / t);
        }
        let Some(along) = self.along else {
            return false;
        };
        let axis = unit3(along);
        let (u, w) = across(axis);
        let ring: Vec<[f64; 2]> = self.outline.iter().map(|q| [dot3(*q, u), dot3(*q, w)]).collect();
        in_ring(&ring, dot3(p, u), dot3(p, w))
    }
}

/// Two directions across an axis, as sightCut.js picks them.
fn across(axis: Vec3) -> (Vec3, Vec3) {
    let up = if axis[1].abs() >= 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let u = unit3(cross3(axis, up));
    (u, cross3(axis, u))
}

/// A convex shape: its planes, each [nx, ny, nz, d] with its normal of length 1 pointing out
/// (inside is where n·p <= d), its corners and the box round them. A part says whether it's in the
/// way of walking and of sight; a hole, for each plane, whether it reaches right through every part
/// it's in there.
#[derive(Debug, Clone, Default)]
pub(crate) struct Convex {
    pub(crate) planes: Vec<[f64; 4]>,
    pub(crate) vertices: Vec<Vec3>,
    bounds: [Vec3; 2],
    pub(crate) walk: bool,
    sight: bool,
    open: Vec<bool>,
}

/// A kind's solid: its parts, its holes, how far out across its parts reach from its middle, and its
/// openings for sight alone.
#[derive(Debug, Default)]
pub struct ObjectSolid {
    pub(crate) parts: Vec<Convex>,
    cuts: Vec<Convex>,
    pub reach: f64,
    /// How thin its thinnest part walked into is across, the narrowest way round, in its own feet:
    /// a move is looked along finely enough not to step through it. 0 for one with none.
    pub thinnest: f64,
    sight_cuts: Vec<SightCut>,
}

/// How thin the thinnest of `parts` walkers are stopped by is, across: the least of each one's
/// width along each of its faces' normals that leans more across than up, as a wall's or a
/// panel's does. 0 for none.
fn thinnest_of(parts: &[Convex]) -> f64 {
    parts
        .iter()
        .filter(|p| p.walk)
        .flat_map(|p| {
            p.planes.iter().filter(|n| n[1].abs() < 0.7).map(|n| {
                let along = |v: &Vec3| n[0] * v[0] + n[1] * v[1] + n[2] * v[2];
                let (lo, hi) = p
                    .vertices
                    .iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                        (lo.min(along(v)), hi.max(along(v)))
                    });
                hi - lo
            })
        })
        .filter(|w| w.is_finite())
        .fold(0.0, |least: f64, w| if least == 0.0 { w } else { least.min(w) })
}

fn scale3(a: Vec3, s: f64) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn flip3(a: Vec3) -> Vec3 {
    [-a[0], -a[1], -a[2]]
}

fn normal_of(p: [f64; 4]) -> Vec3 {
    [p[0], p[1], p[2]]
}

/// The plane through three points, facing away from `inside`.
fn solid_plane(a: Vec3, b: Vec3, c: Vec3, inside: Vec3) -> [f64; 4] {
    let n = unit3(cross3(sub3(b, a), sub3(c, a)));
    let d = dot3(n, a);
    if dot3(n, inside) > d {
        [-n[0], -n[1], -n[2], -d]
    } else {
        [n[0], n[1], n[2], d]
    }
}

fn middle3(points: &[Vec3]) -> Vec3 {
    scale3(
        points.iter().fold([0.0; 3], |s, p| add3(s, *p)),
        1.0 / points.len() as f64,
    )
}

/// A shape from its corners and its faces, each three of its corners' indices.
fn from_faces(vertices: Vec<Vec3>, faces: &[[usize; 3]]) -> Convex {
    let inside = middle3(&vertices);
    let planes = faces
        .iter()
        .map(|f| solid_plane(vertices[f[0]], vertices[f[1]], vertices[f[2]], inside))
        .collect();
    Convex {
        planes,
        vertices,
        ..Default::default()
    }
}

/// A shape from its corners and its faces' normals, each face as far out as its corners go.
fn from_normals(vertices: Vec<Vec3>, normals: &[Vec3]) -> Convex {
    let planes = normals
        .iter()
        .map(|n| {
            let d = vertices
                .iter()
                .fold(f64::NEG_INFINITY, |d, v| d.max(dot3(*n, *v)));
            [n[0], n[1], n[2], d]
        })
        .collect();
    Convex {
        planes,
        vertices,
        ..Default::default()
    }
}

/// Whether the corners, in order round, turn the same way at every one.
fn convex(corners: &[[f64; 2]]) -> bool {
    let n = corners.len();
    let turns: Vec<f64> = (0..n)
        .map(|i| crate::navmesh::turn(corners[i], corners[(i + 1) % n], corners[(i + 2) % n]))
        .collect();
    turns.iter().all(|&t| t >= 0.0) || turns.iter().all(|&t| t <= 0.0)
}

/// A prism, or a tapered one, between two rings of corners in order round; a ring of one corner is
/// a point.
fn between(bottom: &[Vec3], top: &[Vec3]) -> Convex {
    let vertices: Vec<Vec3> = bottom.iter().chain(top).copied().collect();
    let n = bottom.len();
    let mut faces = Vec::new();
    for i in 0..n {
        let j = (i + 1) % n;
        if top.len() == 1 {
            faces.push([i, j, n]);
        } else {
            faces.push([i, j, n + i]);
        }
    }
    faces.push([0, 1, 2]);
    if top.len() > 2 {
        faces.push([n, n + 1, n + 2]);
    }
    from_faces(vertices, &faces)
}

/// `sides` corners `radius` out at height y, as three.js's cylinders have them.
fn ring(sides: usize, radius: f64, y: f64) -> Vec<Vec3> {
    if radius == 0.0 {
        return vec![[0.0, y, 0.0]];
    }
    (0..sides)
        .map(|i| {
            let a = i as f64 / sides as f64 * 2.0 * PI;
            [radius * a.sin(), y, radius * a.cos()]
        })
        .collect()
}

/// An icosahedron's corners and faces, as three.js has them.
const ICOSAHEDRON_FACES: [usize; 60] = [
    0, 11, 5, 0, 5, 1, 0, 1, 7, 0, 7, 10, 0, 10, 11, 1, 5, 9, 5, 11, 4, 11, 10, 2, 10, 7, 6, 7, 1, 8, 3, 9,
    4, 3, 4, 2, 3, 2, 6, 3, 6, 8, 3, 8, 9, 4, 9, 5, 2, 4, 11, 6, 2, 10, 8, 6, 7, 9, 8, 1,
];

fn icosahedron_corners() -> [Vec3; 12] {
    let t = (1.0 + 5f64.sqrt()) / 2.0;
    [
        [-1.0, t, 0.0],
        [1.0, t, 0.0],
        [-1.0, -t, 0.0],
        [1.0, -t, 0.0],
        [0.0, -1.0, t],
        [0.0, 1.0, t],
        [0.0, -1.0, -t],
        [0.0, 1.0, -t],
        [t, 0.0, -1.0],
        [t, 0.0, 1.0],
        [-t, 0.0, -1.0],
        [-t, 0.0, 1.0],
    ]
}

/// An icosahedron as three.js has it, each face split in four, its corners on the sphere `radius`
/// round.
fn sphere_shape(radius: f64) -> Convex {
    let v = icosahedron_corners();
    let out = |p: Vec3| scale3(unit3(p), radius);
    let mut vertices = Vec::new();
    let mut tri = Vec::new();
    for f in ICOSAHEDRON_FACES.chunks(3) {
        let (a, b, c) = (out(v[f[0]]), out(v[f[1]]), out(v[f[2]]));
        let (ab, bc, ca) = (out(add3(a, b)), out(add3(b, c)), out(add3(c, a)));
        for corners in [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]] {
            let k = vertices.len();
            tri.push([k, k + 1, k + 2]);
            vertices.extend(corners);
        }
    }
    from_faces(vertices, &tri)
}

/// An icosahedron of 20 faces stretched to fill the box from -0.5 to 0.5 every way, as the
/// client draws it.
fn icosahedron_shape() -> Convex {
    let corners = icosahedron_corners();
    let (lo, hi) = extents(&corners);
    let vertices: Vec<Vec3> = corners
        .iter()
        .map(|p| std::array::from_fn(|a| (p[a] - (lo[a] + hi[a]) / 2.0) / (hi[a] - lo[a])))
        .collect();
    let faces: Vec<[usize; 3]> = ICOSAHEDRON_FACES.chunks(3).map(|f| [f[0], f[1], f[2]]).collect();
    from_faces(vertices, &faces)
}

/// A dome as the client draws it: the top half of a sphere filling the unit box, rings of 8 corners
/// on its floor and at 30° and 60° up, and a point on top.
fn dome_shape() -> Convex {
    let mut vertices = Vec::new();
    for row in 0..3 {
        let up = f64::from(row) * PI / 6.0;
        vertices.extend(ring(8, 0.5 * up.cos(), up.sin() - 0.5));
    }
    vertices.push([0.0, 0.5, 0.0]);
    let mut faces = vec![[0, 1, 2]];
    for row in 0..3 {
        for i in 0..8 {
            let (a, b) = (row * 8 + i, row * 8 + (i + 1) % 8);
            if row == 2 {
                faces.push([a, b, 24]);
            } else {
                faces.extend([[a, b, b + 8], [a, b + 8, a + 8]]);
            }
        }
    }
    from_faces(vertices, &faces)
}

/// The least and most of points along each axis.
fn extents(points: &[Vec3]) -> (Vec3, Vec3) {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for p in points {
        for a in 0..3 {
            lo[a] = lo[a].min(p[a]);
            hi[a] = hi[a].max(p[a]);
        }
    }
    (lo, hi)
}

fn dodecahedron_shape() -> Convex {
    let t = (1.0 + 5f64.sqrt()) / 2.0;
    let r = 1.0 / t;
    let mut corners = Vec::new();
    for a in [-1.0, 1.0] {
        for b in [-1.0, 1.0] {
            for c in [-1.0, 1.0] {
                corners.push([a, b, c]);
            }
        }
    }
    for a in [-1.0, 1.0] {
        for b in [-1.0, 1.0] {
            corners.extend([[0.0, a * r, b * t], [a * r, b * t, 0.0], [a * t, 0.0, b * r]]);
        }
    }
    let (lo, hi) = extents(&corners);
    let vertices: Vec<Vec3> = corners
        .iter()
        .map(|p| std::array::from_fn(|a| (p[a] - (lo[a] + hi[a]) / 2.0) / (hi[a] - lo[a])))
        .collect();
    let mut normals = Vec::new();
    for a in [-1.0, 1.0] {
        for b in [-1.0, 1.0] {
            for n in [[0.0, a * t, b], [b, 0.0, a * t], [a * t, b, 0.0]] {
                normals.push(unit3([
                    n[0] * (hi[0] - lo[0]),
                    n[1] * (hi[1] - lo[1]),
                    n[2] * (hi[2] - lo[2]),
                ]));
            }
        }
    }
    from_normals(vertices, &normals)
}

/// A type's shape filling the box from -0.5 to 0.5 every way, as the client draws it, if there's
/// one. A rounded box stands in the way as its plain box.
fn unit_shape(kind: &str, taper: Option<f64>) -> Option<Convex> {
    Some(match kind {
        "box" | "roundedBox" => {
            let mut vertices = Vec::new();
            for x in [-0.5, 0.5] {
                for y in [-0.5, 0.5] {
                    for z in [-0.5, 0.5] {
                        vertices.push([x, y, z]);
                    }
                }
            }
            from_normals(
                vertices,
                &[
                    [1.0, 0.0, 0.0],
                    [-1.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0],
                    [0.0, -1.0, 0.0],
                    [0.0, 0.0, 1.0],
                    [0.0, 0.0, -1.0],
                ],
            )
        }
        "wedge" => {
            let mut vertices = Vec::new();
            for x in [-0.5, 0.5] {
                vertices.extend([[x, -0.5, -0.5], [x, -0.5, 0.5], [x, 0.5, -0.5]]);
            }
            from_normals(
                vertices,
                &[
                    [1.0, 0.0, 0.0],
                    [-1.0, 0.0, 0.0],
                    [0.0, -1.0, 0.0],
                    [0.0, 0.0, -1.0],
                    unit3([0.0, 1.0, 1.0]),
                ],
            )
        }
        "cylinder" => between(
            &ring(SHAPE_SIDES, 0.5, -0.5),
            &ring(SHAPE_SIDES, 0.5 * taper.unwrap_or(1.0), 0.5),
        ),
        "cone" => between(&ring(SHAPE_SIDES, 0.5, -0.5), &ring(SHAPE_SIDES, 0.0, 0.5)),
        "sphere" => sphere_shape(0.5),
        "pyramid" => {
            let s = 2f64.sqrt() / 2.0;
            let base: Vec<Vec3> = ring(4, s, -0.5)
                .into_iter()
                .map(|p| [(p[0] + p[2]) * s, p[1], (p[2] - p[0]) * s])
                .collect();
            between(&base, &[[0.0, 0.5, 0.0]])
        }
        "tetrahedron" => {
            let place = |p: Vec3| [p[0] / (0.5 * 3f64.sqrt()), p[1], (p[2] - 0.125) / 0.75];
            let base: Vec<Vec3> = ring(3, 0.5, -0.5).into_iter().map(place).collect();
            between(&base, &[place([0.0, 0.5, 0.0])])
        }
        "dodecahedron" => dodecahedron_shape(),
        "icosahedron" => icosahedron_shape(),
        "dome" => dome_shape(),
        _ => return None,
    })
}

/// A shape in a piece's unit box sized, turned and moved as the piece is.
fn placed_shape(shape: &Convex, size: Vec3, at: Vec3, turn: Vec3) -> Convex {
    let s: Vec3 = std::array::from_fn(|a| size[a].max(1e-6));
    let vertices = shape
        .vertices
        .iter()
        .map(|v| add3(turn_point([v[0] * s[0], v[1] * s[1], v[2] * s[2]], turn), at))
        .collect();
    let planes = shape
        .planes
        .iter()
        .map(|p| {
            let m = turn_point([p[0] / s[0], p[1] / s[1], p[2] / s[2]], turn);
            let l = dot3(m, m).sqrt();
            [m[0] / l, m[1] / l, m[2] / l, (p[3] + dot3(m, at)) / l]
        })
        .collect();
    Convex {
        planes,
        vertices,
        ..Default::default()
    }
}

const TUBE_DIGITS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// A tube string's points, [x, y, z, radius] each, as client/src/world/tubes.js unpacks them.
fn unpack_tube_points(text: &str) -> Vec<[f64; 4]> {
    let b = text.as_bytes();
    let value = |c: u8| TUBE_DIGITS.iter().position(|&d| d == c).unwrap_or(0) as i64;
    let u12 = |i: usize| value(b[i]) << 6 | value(b[i + 1]);
    let round = |v: f64| (v * 100.0 + 0.5).floor() / 100.0;
    let mut points = Vec::new();
    let mut i = 2;
    while i + 8 <= b.len() {
        points.push([
            round((u12(i) - 2048) as f64 * 0.1),
            round((u12(i + 2) - 2048) as f64 * 0.1),
            round((u12(i + 4) - 2048) as f64 * 0.1),
            round(u12(i + 6) as f64 * 0.01),
        ]);
        i += 8;
    }
    points
}

/// A tube set's stretches thick enough to stand in the way, each a tapered prism in the object's
/// feet, as solid.js's tubeShapes.
fn tube_shapes(piece: &SolidPiece) -> Vec<Convex> {
    let sides = if piece.sides > 0 { piece.sides } else { TUBE_SIDES };
    let aspect = piece.aspect.unwrap_or(1.0);
    let reach = aspect.max(1.0);
    let mut out = Vec::new();
    for text in &piece.tubes {
        let points: Vec<[f64; 4]> = unpack_tube_points(text)
            .into_iter()
            .map(|p| {
                let q = add3(turn_point([p[0], p[1], p[2]], piece.turn), piece.at);
                [q[0], q[1], q[2], p[3]]
            })
            .collect();
        for w in points.windows(2) {
            let (a, b) = (w[0], w[1]);
            if 2.0 * a[3].max(b[3]) * reach < TUBE_BLOCK_FT {
                continue;
            }
            let along = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            if dot3(along, along).sqrt() < SOLID_EPS {
                continue;
            }
            let d = unit3(along);
            let lean = if d[1].abs() > 0.999 {
                [1.0, 0.0, 0.0]
            } else {
                [0.0, 1.0, 0.0]
            };
            let up = unit3(sub3(lean, scale3(d, dot3(lean, d))));
            let side = cross3(d, up);
            let ring_at = |c: [f64; 4]| -> Vec<Vec3> {
                let centre = [c[0], c[1], c[2]];
                if c[3] < SOLID_EPS {
                    return vec![centre];
                }
                let r = c[3] / (PI / sides as f64).cos();
                (0..sides)
                    .map(|k| {
                        let angle = (k as f64 + 0.5) / sides as f64 * 2.0 * PI;
                        add3(
                            add3(centre, scale3(up, r * angle.cos())),
                            scale3(side, r * angle.sin() * aspect),
                        )
                    })
                    .collect()
            };
            if a[3] < SOLID_EPS && b[3] < SOLID_EPS {
                continue;
            }
            if a[3] < SOLID_EPS {
                out.push(between(&ring_at(b), &ring_at(a)));
            } else {
                out.push(between(&ring_at(a), &ring_at(b)));
            }
        }
    }
    out
}

fn bounds_of(vertices: &[Vec3]) -> [Vec3; 2] {
    let (lo, hi) = extents(vertices);
    [lo, hi]
}

fn boxes_overlap(a: &[Vec3; 2], b: &[Vec3; 2]) -> bool {
    (0..3).all(|k| a[0][k] <= b[1][k] && b[0][k] <= a[1][k])
}

impl ObjectSolid {
    /// The solid a recipe gives.
    /// A footprint pushed straight up `height` feet, for an object without a solid of its own
    /// that's tilted, so it stands in the way as it leans: a circle as a 12-sided prism, a rect as a
    /// box, and each outline as a prism, or where it's concave, one for each of its triangles. None
    /// for an open footprint, which blocks nothing, or one with no shape.
    pub fn from_footprint(f: &crate::things::Footprint, height: f64) -> Option<ObjectSolid> {
        if f.open > 0.0 || height <= 0.0 {
            return None;
        }
        let prism = |corners: &[[f64; 2]]| {
            let at = |y: f64| corners.iter().map(|c| [c[0], y, c[1]]).collect::<Vec<Vec3>>();
            between(&at(0.0), &at(height))
        };
        let mut shapes = Vec::new();
        if f.circle > 0.0 {
            shapes.push(between(
                &ring(SHAPE_SIDES, f.circle, 0.0),
                &ring(SHAPE_SIDES, f.circle, height),
            ));
        } else if f.rect.len() == 2 {
            let (w, d) = (f.rect[0] / 2.0, f.rect[1] / 2.0);
            shapes.push(prism(&[[-w, -d], [w, -d], [w, d], [-w, d]]));
        } else {
            for outline in f.outlines.iter().filter(|o| o.len() >= 3) {
                if convex(outline) {
                    shapes.push(prism(outline));
                    continue;
                }
                let points = outline
                    .iter()
                    .map(|c| poly2tri_rs::Point::new(c[0], c[1]))
                    .collect();
                for tri in crate::navmesh::triangulate(points, Vec::new()).unwrap_or_default() {
                    shapes.push(prism(&tri));
                }
            }
        }
        if shapes.is_empty() {
            return None;
        }
        let mut s = ObjectSolid::default();
        for mut shape in shapes {
            shape.bounds = bounds_of(&shape.vertices);
            shape.walk = true;
            shape.sight = true;
            s.parts.push(shape);
        }
        s.thinnest = thinnest_of(&s.parts);
        s.reach = s
            .parts
            .iter()
            .flat_map(|p| &p.vertices)
            .fold(0.0, |r: f64, v| r.max(v[0].hypot(v[2])));
        Some(s)
    }

    pub fn from_recipe(recipe: &SolidRecipe) -> ObjectSolid {
        let walks = !recipe.walk_through;
        let sees = recipe.blocks_sight.unwrap_or(true);
        let mut s = ObjectSolid {
            sight_cuts: recipe.sight_cuts.clone(),
            ..Default::default()
        };
        let mut part = |mut shape: Convex, walk: bool, sight: bool| {
            if walk || sight {
                shape.bounds = bounds_of(&shape.vertices);
                shape.walk = walk;
                shape.sight = sight;
                s.parts.push(shape);
            }
        };
        let mut cuts = Vec::new();
        for piece in &recipe.pieces {
            if piece.cut {
                if let Some(shape) = unit_shape(&piece.kind, piece.taper) {
                    cuts.push(placed_shape(&shape, piece.size, piece.at, piece.turn));
                }
            } else if piece.kind == "tubes" {
                for shape in tube_shapes(piece) {
                    part(shape, walks, sees);
                }
            } else if piece.kind == "cards" {
                let shape = unit_shape("sphere", None).expect("a sphere");
                part(
                    placed_shape(&shape, piece.size, piece.at, piece.turn),
                    false,
                    sees,
                );
            } else if let Some(shape) = unit_shape(&piece.kind, piece.taper) {
                part(
                    placed_shape(&shape, piece.size, piece.at, piece.turn),
                    walks,
                    sees,
                );
            }
        }
        for cut in &mut cuts {
            cut.bounds = bounds_of(&cut.vertices);
            cut.open = cut
                .planes
                .iter()
                .map(|plane| {
                    !s.parts.iter().any(|p| {
                        if !boxes_overlap(&p.bounds, &cut.bounds) {
                            return false;
                        }
                        let most = p.vertices.iter().fold(f64::NEG_INFINITY, |m, v| {
                            m.max(plane[0] * v[0] + plane[1] * v[1] + plane[2] * v[2])
                        });
                        plane[3] < most - 1e-6
                    })
                })
                .collect();
        }
        s.cuts = cuts;
        s.thinnest = thinnest_of(&s.parts);
        s.reach = s
            .parts
            .iter()
            .flat_map(|p| &p.vertices)
            .fold(0.0, |r: f64, v| r.max(v[0].hypot(v[2])));
        s
    }

    /// How many convex parts it has.
    pub fn part_count(&self) -> usize {
        self.parts.len()
    }

    /// Whether every part's planes are numbers.
    pub fn planes_finite(&self) -> bool {
        self.parts
            .iter()
            .flat_map(|p| &p.planes)
            .flatten()
            .all(|v| v.is_finite())
    }

    /// Each part's stretches along the line p + t·d (object feet), holes taken out: with `sight` the
    /// parts in the way of sight, otherwise of walking; with `grow` each part grown that much
    /// across and each hole narrowed by it, but where it reaches right through; `across` how much
    /// of a normal lies across, for an object turned off upright (solid.js's partStretches).
    fn part_stretches(
        &self,
        p: Vec3,
        d: Vec3,
        sight: bool,
        grow: f64,
        across: &dyn Fn(Vec3) -> f64,
        ceiling: Option<[f64; 4]>,
    ) -> Vec<SolidSpan> {
        let mut inside = Vec::new();
        for (k, part) in self.parts.iter().enumerate() {
            if (sight && !part.sight) || (!sight && !part.walk) || misses_box(&part.bounds, p, d, grow) {
                continue;
            }
            let Some((from, to, at, out)) =
                clip_line(&part.planes, p, d, |i| grow * across(normal_of(part.planes[i])))
            else {
                continue;
            };
            let mut span = SolidSpan {
                part: k as i64,
                from,
                to,
                from_normal: normal_of(part.planes[at]),
                to_normal: normal_of(part.planes[out]),
                to_ceiling: false,
            };
            if !sight
                && let Some(c) = ceiling
                && !under_ceiling(&mut span, c, p, d)
            {
                continue;
            }
            inside.push(span);
        }
        if inside.is_empty() {
            return Vec::new();
        }
        let mut holes = Vec::new();
        for cut in &self.cuts {
            if misses_box(&cut.bounds, p, d, grow) {
                continue;
            }
            let widen = |i: usize| {
                let a = grow * across(normal_of(cut.planes[i]));
                if cut.open[i] { a } else { -a }
            };
            if let Some((from, to, at, out)) = clip_line(&cut.planes, p, d, widen) {
                holes.push(SolidSpan {
                    part: -1,
                    from,
                    to,
                    from_normal: normal_of(cut.planes[at]),
                    to_normal: normal_of(cut.planes[out]),
                    to_ceiling: false,
                });
            }
        }
        let cuts = joined_spans(holes);
        let mut result = Vec::new();
        for inn in inside {
            let (mut start, mut start_normal) = (inn.from, inn.from_normal);
            for h in &cuts {
                if h.to <= start || h.from >= inn.to {
                    continue;
                }
                if h.from > start + SOLID_EPS {
                    result.push(SolidSpan {
                        part: inn.part,
                        from: start,
                        to: h.from,
                        from_normal: start_normal,
                        to_normal: flip3(h.from_normal),
                        to_ceiling: false,
                    });
                }
                start = h.to;
                start_normal = flip3(h.to_normal);
            }
            if inn.to > start + SOLID_EPS {
                result.push(SolidSpan {
                    part: inn.part,
                    from: start,
                    to: inn.to,
                    from_normal: start_normal,
                    to_normal: inn.to_normal,
                    to_ceiling: inn.to_ceiling,
                });
            }
        }
        result
    }

    /// The line's stretches inside the solid, lowest t first, parts that meet joined.
    fn stretches(
        &self,
        p: Vec3,
        d: Vec3,
        sight: bool,
        grow: f64,
        across: &dyn Fn(Vec3) -> f64,
        ceiling: Option<[f64; 4]>,
    ) -> Vec<SolidSpan> {
        joined_spans(self.part_stretches(p, d, sight, grow, across, ceiling))
    }
}

/// How much of a normal lies across, square to up.
fn across_share(n: Vec3) -> f64 {
    n[0].hypot(n[2])
}

/// Where the line p + t·d runs through planes each moved out by offset(i): from, to, and the
/// entering and leaving planes' indices, if it does.
fn clip_line(
    planes: &[[f64; 4]],
    p: Vec3,
    d: Vec3,
    offset: impl Fn(usize) -> f64,
) -> Option<(f64, f64, usize, usize)> {
    let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
    let (mut at, mut out) = (usize::MAX, usize::MAX);
    for (i, n) in planes.iter().enumerate() {
        let gap = n[0] * p[0] + n[1] * p[1] + n[2] * p[2] - (n[3] + offset(i));
        let toward = n[0] * d[0] + n[1] * d[1] + n[2] * d[2];
        if toward.abs() < 1e-12 {
            if gap > 0.0 {
                return None;
            }
            continue;
        }
        let t = -gap / toward;
        if toward < 0.0 {
            if t > lo {
                lo = t;
                at = i;
            }
        } else if t < hi {
            hi = t;
            out = i;
        }
    }
    (lo < hi).then_some((lo, hi, at, out))
}

/// Whether the line p + t·d misses a box grown by `grow` every way.
fn misses_box(bounds: &[Vec3; 2], p: Vec3, d: Vec3, grow: f64) -> bool {
    let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
    for a in 0..3 {
        let (l, h) = (bounds[0][a] - grow, bounds[1][a] + grow);
        if d[a].abs() < 1e-12 {
            if p[a] < l || p[a] > h {
                return true;
            }
            continue;
        }
        let (s, t) = ((l - p[a]) / d[a], (h - p[a]) / d[a]);
        lo = lo.max(s.min(t));
        hi = hi.min(s.max(t));
    }
    lo > hi
}

/// Where a line's inside a solid, and the normals of the faces it goes in and comes out through,
/// pointing out; part is the part's index, for a part's own. to_ceiling is for one that ends at a
/// low-blocking object's ceiling, which nothing stands on.
#[derive(Debug, Clone, Copy)]
struct SolidSpan {
    part: i64,
    from: f64,
    to: f64,
    from_normal: Vec3,
    to_normal: Vec3,
    to_ceiling: bool,
}

/// Cuts a part's span along p + t·d down to what's under `plane`, a low-blocking object's ceiling in
/// its feet, and says whether any is left (solid.js underCeiling).
fn under_ceiling(s: &mut SolidSpan, plane: [f64; 4], p: Vec3, d: Vec3) -> bool {
    let n = normal_of(plane);
    let toward = dot3(n, d);
    let gap = dot3(n, p) - plane[3];
    if toward.abs() < 1e-12 {
        return gap <= 0.0;
    }
    let t = -gap / toward;
    if toward > 0.0 && t < s.to {
        s.to = t;
        s.to_normal = n;
        s.to_ceiling = true;
    } else if toward < 0.0 && t > s.from {
        s.from = t;
        s.from_normal = flip3(n);
    }
    s.to > s.from + SOLID_EPS
}

/// The ground's height at (x, z), None off the tiles.
pub type GroundAt<'a> = dyn Fn(f64, f64) -> crate::Result<Option<f64>> + 'a;

/// The height a low-blocking object standing at `bottom`, at (x, z), stands in the way up to:
/// LOW_BLOCKING_FT over the highest ground in its middle and round two rings out to `reach`, by
/// ground_at, or over its bottom where that's higher or ground_at is None (solid.js lowCeiling,
/// which looks at the same points).
pub fn low_ceiling(
    x: f64,
    z: f64,
    reach: f64,
    bottom: f64,
    ground_at: Option<&GroundAt<'_>>,
) -> crate::Result<f64> {
    let mut high = bottom;
    if let Some(ground_at) = ground_at {
        for r in [0.0, reach / 2.0, reach] {
            let n = if r == 0.0 { 1 } else { 8 };
            for k in 0..n {
                let a = k as f64 * PI / 4.0;
                if let Some(g) = ground_at(x + r * a.cos(), z + r * a.sin())? {
                    high = high.max(g);
                }
            }
        }
    }
    Ok(high + LOW_BLOCKING_FT)
}

/// Stretches sorted, joined where they meet or overlap.
fn joined_spans(mut list: Vec<SolidSpan>) -> Vec<SolidSpan> {
    list.sort_by(|a, b| a.from.total_cmp(&b.from));
    let mut out: Vec<SolidSpan> = Vec::new();
    for s in list {
        if let Some(last) = out.last_mut()
            && s.from <= last.to + SOLID_EPS
        {
            if s.to > last.to {
                last.to = s.to;
                last.to_normal = s.to_normal;
                last.to_ceiling = s.to_ceiling;
            }
            continue;
        }
        out.push(s);
    }
    out
}

/// Where an object's solid stands: at (x, z), its bottom at y, at scale, turned (radians) by spin
/// about its own up, then tilt about its own x, leaning its front (+z) down for more than 0, then
/// pitch about its own z, as the old editor's objects took it, then yaw about the world's up.
#[derive(Debug, Clone, Copy, Default)]
pub struct SolidPlacement {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub pitch: f64,
    pub tilt: f64,
    pub spin: f64,
    pub scale: f64,
    /// Nothing of it is in a walker's way or stood on. Sight goes by all of it.
    pub through: bool,
    /// The height over which nothing is (a low-blocking object's, low_ceiling).
    pub ceiling: Option<f64>,
}

/// Point `p`, in an object's feet, turned as the object is: by `spin` about its own up, then `tilt`
/// about its own x, leaning its front (+z) over, then `yaw` about the world's up (radians each), as
/// its solid and its drawing turn it.
pub fn turned(p: Vec3, yaw: f64, tilt: f64, spin: f64) -> Vec3 {
    let m = turn_of(&SolidPlacement {
        yaw,
        tilt,
        spin,
        ..Default::default()
    });
    m.map(|row| row[0] * p[0] + row[1] * p[1] + row[2] * p[2])
}

/// A placement's turn, as rows: spin about up, tilt about x, pitch about z, then yaw about up.
fn turn_of(at: &SolidPlacement) -> [Vec3; 3] {
    let about_up = |a: f64| {
        let (c, s) = (a.cos(), a.sin());
        [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
    };
    let (ct, st) = (at.tilt.cos(), at.tilt.sin());
    let tilt = [[1.0, 0.0, 0.0], [0.0, ct, -st], [0.0, st, ct]];
    let (cp, sp) = (at.pitch.cos(), at.pitch.sin());
    let pitch = [[cp, -sp, 0.0], [sp, cp, 0.0], [0.0, 0.0, 1.0]];
    let times = |a: [Vec3; 3], b: [Vec3; 3]| {
        [0, 1, 2].map(|i| [0, 1, 2].map(|j| a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j]))
    };
    times(about_up(at.yaw), times(pitch, times(tilt, about_up(at.spin))))
}

/// An upright cylinder, a walker's body, in continent feet.
#[derive(Debug, Clone, Copy, Default)]
pub struct SolidBody {
    pub x: f64,
    pub z: f64,
    pub radius: f64,
    pub ground: f64,
    pub top: f64,
}

/// A solid standing in the world, as solid.js's placedSolid.
pub struct PlacedSolid<'a> {
    solid: &'a ObjectSolid,
    pub(crate) at: SolidPlacement,
    /// Its turn: a way in its feet as the world has it, by rows.
    turn: [Vec3; 3],
    up: Vec3,
    /// Turned other than about the world's up, so its faces' steepness isn't as built.
    tipped: bool,
    /// The ceiling as a plane in its feet.
    ceiling: Option<[f64; 4]>,
}

impl<'a> PlacedSolid<'a> {
    pub fn new(solid: &'a ObjectSolid, mut at: SolidPlacement) -> PlacedSolid<'a> {
        if at.scale == 0.0 {
            at.scale = 1.0;
        }
        let mut ps = PlacedSolid {
            solid,
            at,
            turn: turn_of(&at),
            up: [0.0; 3],
            tipped: at.pitch != 0.0 || at.tilt != 0.0,
            ceiling: None,
        };
        ps.up = ps.inward([0.0, 1.0, 0.0]);
        // The plane at the ceiling's height, in its feet: facing the world's up, turned in.
        let up = ps.turn[1];
        ps.ceiling = at.ceiling.map(|c| [up[0], up[1], up[2], (c - at.y) / at.scale]);
        ps
    }

    /// A way into the object's feet: unturned, then shrunk by its scale.
    fn inward(&self, v: Vec3) -> Vec3 {
        let m = &self.turn;
        let s = self.at.scale;
        [0, 1, 2].map(|k| (m[0][k] * v[0] + m[1][k] * v[1] + m[2][k] * v[2]) / s)
    }

    fn local(&self, p: Vec3) -> Vec3 {
        self.inward([p[0] - self.at.x, p[1] - self.at.y, p[2] - self.at.z])
    }

    /// A normal in the object's feet turned as it stands.
    pub(crate) fn outward(&self, n: Vec3) -> Vec3 {
        self.turn.map(|row| row[0] * n[0] + row[1] * n[1] + row[2] * n[2])
    }

    fn across(&self, n: Vec3) -> f64 {
        if self.tipped {
            across_share(self.outward(n))
        } else {
            across_share(n)
        }
    }

    /// The heights you could stand at along the upright line through (x, z), lowest first.
    pub fn footholds(&self, x: f64, z: f64, steepest: f64) -> Vec<f64> {
        self.foothold_slopes(x, z, steepest).0
    }

    /// footholds, and how steep each one's face is, rise over run.
    pub fn foothold_slopes(&self, x: f64, z: f64, steepest: f64) -> (Vec<f64>, Vec<f64>) {
        let least = 1.0 / 1f64.hypot(steepest);
        let (mut tops, mut slopes) = (Vec::new(), Vec::new());
        if self.at.through {
            return (tops, slopes);
        }
        let across = |n: Vec3| self.across(n);
        for s in self.solid.stretches(
            self.local([x, 0.0, z]),
            self.up,
            false,
            0.0,
            &across,
            self.ceiling,
        ) {
            let up = self.outward(s.to_normal)[1];
            if !s.to_ceiling && up >= least - 1e-9 {
                tops.push(s.to);
                slopes.push(slope_of_up(up));
            }
        }
        (tops, slopes)
    }

    /// The parts in the way of a body, by index.
    pub(crate) fn hits(&self, b: SolidBody) -> Vec<i64> {
        if self.at.through {
            return Vec::new();
        }
        let across = |n: Vec3| self.across(n);
        let mut out: Vec<i64> = self
            .solid
            .part_stretches(
                self.local([b.x, 0.0, b.z]),
                self.up,
                false,
                b.radius / self.at.scale,
                &across,
                self.ceiling,
            )
            .into_iter()
            .filter(|s| s.from < b.top && s.to > b.ground)
            .map(|s| s.part)
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The parts a body runs into moving from `from` to `to`: those it's in at `to` and wasn't at
    /// `from`.
    pub fn moves_into(&self, from: SolidBody, to: SolidBody) -> Vec<i64> {
        let already = self.hits(from);
        self.hits(to)
            .into_iter()
            .filter(|k| !already.contains(k))
            .collect()
    }

    /// Which way is away from the parts `only` (or all a body's in) for it, as a unit [x, z], if
    /// there's one (solid.js's awayFrom).
    pub fn away_from(&self, b: SolidBody, only: Option<&[i64]>) -> Option<[f64; 2]> {
        let p = self.local([b.x, (b.ground + b.top) / 2.0, b.z]);
        let grow = b.radius / self.at.scale;
        let keys = match only {
            Some(only) => {
                let mut k = only.to_vec();
                k.sort_unstable();
                k
            }
            None => self.hits(b),
        };
        let (mut wx, mut wz) = (0.0, 0.0);
        for k in keys {
            let part = &self.solid.parts[k as usize];
            let hole = self.solid.cuts.iter().find(|cut| {
                boxes_overlap(&cut.bounds, &part.bounds)
                    && cut.planes.iter().enumerate().all(|(j, n)| {
                        let widen = if cut.open[j] {
                            grow * self.across(normal_of(*n))
                        } else {
                            0.0
                        };
                        n[0] * p[0] + n[1] * p[1] + n[2] * p[2] <= n[3] + widen
                    })
            });
            let planes = hole.map_or(&part.planes, |h| &h.planes);
            let mut best: Option<(f64, Vec3)> = None;
            for (i, n) in planes.iter().enumerate() {
                let w = match hole {
                    Some(_) => self.outward(flip3(normal_of(*n))),
                    None => self.outward(normal_of(*n)),
                };
                if across_share(w) < 0.1 || hole.is_some_and(|h| h.open[i]) {
                    continue;
                }
                let mut gap = n[0] * p[0] + n[1] * p[1] + n[2] * p[2] - n[3];
                if hole.is_some() {
                    gap = -gap;
                }
                let better = match best {
                    None => true,
                    Some((g, _)) => (hole.is_some() && gap < g) || (hole.is_none() && gap > g),
                };
                if better {
                    best = Some((gap, w));
                }
            }
            if let Some((_, w)) = best {
                let l = across_share(w);
                wx += w[0] / l;
                wz += w[2] / l;
            }
        }
        let l = wx.hypot(wz);
        (l > 1e-9).then(|| [wx / l, wz / l])
    }

    /// Whether the straight line from a to b runs through the solid's sight parts, less its sight
    /// cuts, between its ends: a stretch either end's in doesn't block.
    pub fn blocks_sight(&self, a: Vec3, b: Vec3) -> bool {
        let p = self.local(a);
        let d = sub3(self.local(b), p);
        let length = dot3(d, d).sqrt();
        let across = |n: Vec3| self.across(n);
        for s in self.solid.stretches(p, d, true, 0.0, &across, None) {
            if s.from <= 1e-6 || s.to >= 1.0 - 1e-6 {
                continue;
            }
            if self.solid.sight_cuts.is_empty() {
                return true;
            }
            let steps = ((s.to - s.from) * length / SOLID_SIGHT_STEP_FT).ceil().max(1.0) as usize;
            for k in 0..=steps {
                let q = add3(p, scale3(d, s.from + (s.to - s.from) * k as f64 / steps as f64));
                if !self.solid.sight_cuts.iter().any(|c| c.holds(q)) {
                    return true;
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn a_footprint_pushed_up_keeps_its_shape_notches_and_all() {
        use crate::things::Footprint;
        // An L: 10 ft square less its north-east quarter.
        let l = Footprint {
            outlines: vec![vec![
                [-5.0, -5.0],
                [5.0, -5.0],
                [5.0, 0.0],
                [0.0, 0.0],
                [0.0, 5.0],
                [-5.0, 5.0],
            ]],
            ..Footprint::default()
        };
        let solid = ObjectSolid::from_footprint(&l, 3.0).unwrap();
        assert!(solid.parts.len() >= 2, "cut into triangles");
        let placed = PlacedSolid::new(
            &solid,
            SolidPlacement {
                scale: 1.0,
                ..Default::default()
            },
        );
        let top = |x, z| placed.footholds(x, z, 1.0);
        assert_eq!(top(-2.5, 2.5), vec![3.0]);
        assert_eq!(top(2.5, -2.5), vec![3.0]);
        assert!(top(2.5, 2.5).is_empty(), "the notch stays open");

        let circle = Footprint {
            circle: 2.0,
            ..Footprint::default()
        };
        let solid = ObjectSolid::from_footprint(&circle, 4.0).unwrap();
        assert!((solid.reach - 2.0).abs() < 1e-9);
        let rect = Footprint {
            rect: vec![6.0, 2.0],
            ..Footprint::default()
        };
        let solid = ObjectSolid::from_footprint(&rect, 4.0).unwrap();
        assert!((solid.reach - 3f64.hypot(1.0)).abs() < 1e-9);
        let open = Footprint {
            open: 3.0,
            circle: 3.0,
            ..Footprint::default()
        };
        assert!(
            ObjectSolid::from_footprint(&open, 4.0).is_none(),
            "an open one blocks nothing"
        );
        assert!(ObjectSolid::from_footprint(&Footprint::default(), 4.0).is_none());
    }

    #[derive(Deserialize)]
    struct Body {
        step: f64,
        eyes: f64,
    }

    #[derive(Deserialize)]
    struct Place {
        at: [f64; 2],
        #[serde(default)]
        y: f64,
        #[serde(default)]
        yaw: f64,
        #[serde(default)]
        pitch: f64,
        #[serde(default)]
        scale: f64,
        ceiling: Option<f64>,
        walks: Option<bool>,
    }

    #[derive(Deserialize)]
    struct Foothold {
        at: [f64; 2],
        want: Vec<f64>,
    }

    #[derive(Deserialize)]
    struct Move {
        from: Vec3,
        to: [f64; 2],
        radius: f64,
        want: bool,
    }

    #[derive(Deserialize)]
    struct Sight {
        from: Vec3,
        to: Vec3,
        want: bool,
    }

    #[derive(Deserialize)]
    struct Case {
        object: String,
        placement: Place,
        #[serde(default)]
        footholds: Vec<Foothold>,
        #[serde(default)]
        moves: Vec<Move>,
        #[serde(default)]
        sight: Vec<Sight>,
    }

    #[derive(Deserialize)]
    struct File {
        body: Body,
        steepest: f64,
        objects: HashMap<String, SolidRecipe>,
        cases: Vec<Case>,
    }

    fn cases() -> File {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/solids.json");
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    /// The cases client/src/world/solid.test.js runs too.
    #[test]
    fn solid_cases() {
        let file = cases();
        let body = |at: Vec3, radius: f64| SolidBody {
            x: at[0],
            z: at[2],
            radius,
            ground: at[1] + file.body.step,
            top: at[1] + file.body.eyes,
        };
        for (n, c) in file.cases.iter().enumerate() {
            let p = &c.placement;
            let solid = ObjectSolid::from_recipe(&file.objects[&c.object]);
            let placed = PlacedSolid::new(
                &solid,
                SolidPlacement {
                    x: p.at[0],
                    y: p.y,
                    z: p.at[1],
                    yaw: p.yaw,
                    pitch: p.pitch,
                    scale: p.scale,
                    ceiling: p.ceiling,
                    through: p.walks == Some(false),
                    ..Default::default()
                },
            );
            let name = format!("case {n}: {}", c.object);
            for f in &c.footholds {
                let got: Vec<f64> = placed
                    .footholds(f.at[0], f.at[1], file.steepest)
                    .iter()
                    .map(|y| (y * 1000.0).round() / 1000.0)
                    .collect();
                assert_eq!(got, f.want, "{name}: footholds at {:?}", f.at);
            }
            for m in &c.moves {
                let got = !placed
                    .moves_into(
                        body(m.from, m.radius),
                        body([m.to[0], m.from[1], m.to[1]], m.radius),
                    )
                    .is_empty();
                assert_eq!(got, m.want, "{name}: move from {:?} to {:?}", m.from, m.to);
            }
            for s in &c.sight {
                assert_eq!(
                    placed.blocks_sight(s.from, s.to),
                    s.want,
                    "{name}: sight from {:?} to {:?}",
                    s.from,
                    s.to
                );
            }
        }
    }

    /// An icosahedron fills its unit box with its 20 faces.
    #[test]
    fn an_icosahedron_fills_its_unit_box() {
        let shape = unit_shape("icosahedron", None).unwrap();
        assert_eq!(shape.planes.len(), 20);
        let (lo, hi) = extents(&shape.vertices);
        assert!((0..3).all(|a| (lo[a] + 0.5).abs() < 1e-9 && (hi[a] - 0.5).abs() < 1e-9));
        assert!(shape.planes.iter().all(|p| p[3] > 0.0), "every face faces out");
    }

    /// A rounded box stands in the way as its plain box.
    #[test]
    fn a_rounded_box_stands_in_the_way_as_its_box() {
        let (rounded, plain) = (
            unit_shape("roundedBox", None).unwrap(),
            unit_shape("box", None).unwrap(),
        );
        assert_eq!(rounded.planes, plain.planes);
    }

    /// A dome fills its unit box, flat underneath.
    #[test]
    fn a_dome_fills_its_unit_box_flat_underneath() {
        let shape = unit_shape("dome", None).unwrap();
        let (lo, hi) = extents(&shape.vertices);
        assert!((0..3).all(|a| (lo[a] + 0.5).abs() < 1e-9 && (hi[a] - 0.5).abs() < 1e-9));
        assert!(shape.planes.iter().any(|p| p[1] < -0.99), "a floor facing down");
        assert!(
            shape
                .planes
                .iter()
                .all(|p| p[1] > -0.99 || (p[3] - 0.5).abs() < 1e-9)
        );
    }

    /// A body slides along what stops it, as the client's does.
    #[test]
    fn solid_away_from() {
        let file = cases();
        let solid = ObjectSolid::from_recipe(&file.objects["doorway"]);
        let wall = PlacedSolid::new(
            &solid,
            SolidPlacement {
                scale: 1.0,
                ..Default::default()
            },
        );
        let way = |x: f64, z: f64| {
            wall.away_from(
                SolidBody {
                    x,
                    z,
                    radius: 1.0,
                    ground: 1.5,
                    top: 5.5,
                },
                None,
            )
            .map(|w| [(w[0] * 1000.0).round() / 1000.0, (w[1] * 1000.0).round() / 1000.0])
        };
        assert_eq!(way(3.0, -1.2), Some([0.0, -1.0]));
        assert_eq!(way(0.8, 0.0), Some([-1.0, 0.0]));
        assert_eq!(way(0.0, -5.0), None);
    }

    /// A low-blocking object's ceiling is LOW_BLOCKING_FT over the highest ground under it, or its
    /// bottom.
    #[test]
    fn low_ceiling_is_over_the_highest_ground() {
        let slope = |x: f64, _z: f64| Ok(Some(x / 2.0));
        let none = |_x: f64, _z: f64| Ok(None);
        let cases: [(f64, Option<&GroundAt>, f64); 4] = [
            (0.0, Some(&slope), 2.0 + LOW_BLOCKING_FT),
            (10.0, Some(&slope), 10.0 + LOW_BLOCKING_FT),
            (-3.0, None, -3.0 + LOW_BLOCKING_FT),
            (0.0, Some(&none), LOW_BLOCKING_FT),
        ];
        for (bottom, ground, want) in cases {
            assert!(
                (low_ceiling(0.0, 0.0, 4.0, bottom, ground).unwrap() - want).abs() < 1e-9,
                "bottom {bottom}"
            );
        }
    }
}

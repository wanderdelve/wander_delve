//! Joins: pieces that join two cave networks, or a network and a building's cellar, so you can walk
//! from one into the other. A piece is a solid block with a way through it, in a look of its own. It
//! isn't meant to match the rock either side: each network's rock stops at the block's faces, which
//! cover where it's cut. Inside the block the only air is the way through.
//!
//! Its ends are upright, its sides are too, and its floor runs straight from one end's to the
//! other's, so the block is the space between six planes.

use serde::{Deserialize, Serialize};

use crate::caves::{BakeSpan, NetSpan};

/// The kind of record a join is kept as.
pub const KIND: &str = "cave-joins";
/// How far the block reaches past its way through: to each side, and over and under it.
pub const SIDE_FT: f64 = 3.0;
pub const OVER_FT: f64 = 2.0;
/// How far apart a way's rings are, at most.
const RING_FT: f64 = 6.0;
/// How far a timbered way's posts and beams stand out from its boards, and how thick they are.
const POST_FT: f64 = 0.5;
/// How near two heights are to be one.
const SAME_FT: f64 = 1e-6;

/// What an end opens into.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Into {
    /// A cave network, by its name.
    Net(String),
    /// A placed structure, by its placement's id: the end stands against the outside of a doorway.
    Structure(String),
}

/// One end of a join: what it opens into, and the middle of its floor, in continent feet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct End {
    #[serde(flatten)]
    pub into: Into,
    pub at: [f64; 3],
}

/// The shape of the way through, and what it's made of where it names no theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    /// A split in the rock, narrowing upward.
    Crack,
    /// A round-topped arch of dressed stone.
    Arch,
    /// A square way lined with boards, between posts.
    Timbered,
}

/// A join, as its record has it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Join {
    pub id: String,
    pub ends: [End; 2],
    /// How wide and tall its way through is, feet.
    pub width: f64,
    pub height: f64,
    pub style: Style,
    /// The cave theme it's drawn in, or its style's own look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
}

impl Join {
    /// The networks it opens into.
    pub fn nets(&self) -> impl Iterator<Item = &str> {
        self.ends.iter().filter_map(|e| match &e.into {
            Into::Net(net) => Some(net.as_str()),
            Into::Structure(_) => None,
        })
    }

    /// The network at distance `along` through it, the nearer end's, or the other's where that end
    /// is a building's.
    fn net_at(&self, share: f64) -> &str {
        let near = usize::from(share >= 0.5);
        [near, 1 - near]
            .into_iter()
            .find_map(|n| match &self.ends[n].into {
                Into::Net(net) => Some(net.as_str()),
                Into::Structure(_) => None,
            })
            .unwrap_or_default()
    }

    /// The name its mesh is drawn under, which no network can have.
    pub fn drawn_name(&self) -> String {
        format!("join:{}", self.id)
    }
}

/// A join as the ground has it: where its block is, and its faces.
#[derive(Debug, Clone)]
pub struct Piece {
    pub join: Join,
    from: [f64; 3],
    /// The way through it, across the ground, a unit long, and how long it is.
    way: [f64; 2],
    length: f64,
    /// The faces of its way through, wound to face the air, then the block's outside: three corners
    /// each, continent feet.
    inner: Vec<[[f64; 3]; 3]>,
    outer: Vec<[[f64; 3]; 3]>,
}

impl Piece {
    /// Join `join`'s piece, or None where its ends are in one place.
    pub fn of(join: Join) -> Option<Piece> {
        let [a, b] = [join.ends[0].at, join.ends[1].at];
        let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
        let length = dx.hypot(dz);
        if !length.is_finite() || length < 1.0 || join.width <= 0.0 || join.height <= 0.0 {
            return None;
        }
        let mut piece = Piece {
            from: a,
            way: [dx / length, dz / length],
            length,
            inner: Vec::new(),
            outer: Vec::new(),
            join,
        };
        piece.build();
        Some(piece)
    }

    /// How far along it (x, z) is, and how far to its side.
    fn frame(&self, x: f64, z: f64) -> (f64, f64) {
        let (dx, dz) = (x - self.from[0], z - self.from[2]);
        (
            dx * self.way[0] + dz * self.way[1],
            dx * self.way[1] - dz * self.way[0],
        )
    }

    /// Its floor's height `along` it.
    fn floor(&self, along: f64) -> f64 {
        self.from[1] + self.rise() * along
    }

    fn rise(&self) -> f64 {
        (self.join.ends[1].at[1] - self.from[1]) / self.length
    }

    /// How steep its floor is, rise over run.
    pub fn slope(&self) -> f64 {
        self.rise().abs()
    }

    /// The point `along` it, `side` to its side and `up` over its floor.
    fn point(&self, along: f64, side: f64, up: f64) -> [f64; 3] {
        [
            self.from[0] + self.way[0] * along + self.way[1] * side,
            self.floor(along) + up,
            self.from[2] + self.way[1] * along - self.way[0] * side,
        ]
    }

    /// The box round its block, x0, y0, z0, x1, y1, z1.
    pub fn bounds(&self) -> [f64; 6] {
        let mut b = [
            f64::INFINITY,
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        let side = self.join.width / 2.0 + SIDE_FT;
        for along in [0.0, self.length] {
            for s in [-side, side] {
                for up in [-OVER_FT, self.join.height + OVER_FT] {
                    let p = self.point(along, s, up);
                    for k in 0..3 {
                        b[k] = b[k].min(p[k]);
                        b[k + 3] = b[k + 3].max(p[k]);
                    }
                }
            }
        }
        b
    }

    /// The bottom and top of its block over (x, z), or None off it.
    pub fn block_at(&self, x: f64, z: f64) -> Option<[f64; 2]> {
        let (along, side) = self.frame(x, z);
        if !(0.0..=self.length).contains(&along) || side.abs() > self.join.width / 2.0 + SIDE_FT {
            return None;
        }
        let floor = self.floor(along);
        Some([floor - OVER_FT, floor + self.join.height + OVER_FT])
    }

    /// The air of its way through over (x, z), and the network that's in, or None where there's none.
    pub fn air_at(&self, x: f64, z: f64) -> Option<NetSpan> {
        self.block_at(x, z)?;
        let (along, _) = self.frame(x, z);
        let (mut floor, mut ceiling) = (None::<f64>, None::<f64>);
        for t in &self.inner {
            let Some((y, up)) = over(t, x, z) else { continue };
            if up > 0.0 {
                floor = Some(floor.map_or(y, |f| f.max(y)));
            } else {
                ceiling = Some(ceiling.map_or(y, |c| c.min(y)));
            }
        }
        let (floor, ceiling) = (floor?, ceiling?);
        (ceiling > floor).then(|| NetSpan {
            net: self.join.net_at(along / self.length).to_string(),
            span: BakeSpan { floor, ceiling },
        })
    }

    /// Its faces as a mesh, each by itself, wound to face the air: three numbers a corner, and three
    /// corners a triangle.
    pub fn mesh(&self) -> (Vec<f64>, Vec<u32>) {
        let corners: Vec<f64> = self
            .inner
            .iter()
            .chain(&self.outer)
            .flatten()
            .flatten()
            .copied()
            .collect();
        let count = (corners.len() / 3) as u32;
        (corners, (0..count).collect())
    }

    /// The outline of its way through at ring `n` of `rings`, from the foot of one side round over
    /// the top to the foot of the other: how far to the side and over the floor each point is.
    fn outline(&self, n: usize, rings: usize, inset: f64) -> Vec<[f64; 2]> {
        let (half, h) = (self.join.width / 2.0, self.join.height);
        match self.join.style {
            Style::Timbered => {
                let (half, h) = (half - inset, h - inset);
                vec![[-half, 0.0], [-half, h], [half, h], [half, 0.0]]
            }
            Style::Arch => {
                // A half circle, or a flatter curve where the way's wider than it's tall.
                let spring = (h - half).max(h * 0.5);
                let mut out = vec![[-half, 0.0]];
                out.extend((0..=8).map(|k| {
                    let (s, c) = (std::f64::consts::PI * f64::from(k) / 8.0).sin_cos();
                    [-half * c, spring + (h - spring) * s]
                }));
                out.push([half, 0.0]);
                out
            }
            Style::Crack => {
                // Its ends keep their shape; between them each point wanders a little.
                let wander = |k: usize| {
                    let held = n == 0 || n + 1 == rings;
                    match held {
                        true => 0.0,
                        false => ((n * 7 + k * 5) % 11) as f64 / 10.0 - 0.5,
                    }
                };
                [
                    [-1.0, 0.0],
                    [-0.86, 0.4],
                    [-0.6, 0.75],
                    [-0.16, 1.0],
                    [0.2, 0.95],
                    [0.66, 0.72],
                    [0.9, 0.35],
                    [1.0, 0.0],
                ]
                .into_iter()
                .enumerate()
                .map(|(k, [side, up])| {
                    let side = side * half + if up > 0.0 { wander(k) * half * 0.16 } else { 0.0 };
                    [side, up * h]
                })
                .collect()
            }
        }
    }

    /// Where its rings are along it, and how far in from its way's sides each is.
    fn rings(&self) -> Vec<(f64, f64)> {
        let runs = (self.length / RING_FT).ceil().max(1.0);
        let at = |n: f64| self.length * n / runs;
        if self.join.style != Style::Timbered {
            return (0..=runs as usize).map(|n| (at(n as f64), 0.0)).collect();
        }
        // A post at each end and between, its near and far faces, with boards between posts.
        let mut out = Vec::new();
        for n in 0..=runs as usize {
            let middle = at(n as f64).clamp(POST_FT, self.length - POST_FT);
            let (near, far) = (middle - POST_FT, middle + POST_FT);
            if n > 0 {
                out.push((near, 0.0));
            }
            out.push((near, POST_FT));
            out.push((far, POST_FT));
            if n < runs as usize {
                out.push((far, 0.0));
            }
        }
        out
    }

    fn build(&mut self) {
        let rings = self.rings();
        let outlines: Vec<Vec<[f64; 2]>> = rings
            .iter()
            .enumerate()
            .map(|(n, &(_, inset))| self.outline(n, rings.len(), inset))
            .collect();
        let (mut inner, mut outer) = (Vec::new(), Vec::new());
        // A flat four-sided face, its corners clockwise as seen from the air it faces.
        let quad = |out: &mut Vec<[[f64; 3]; 3]>, [a, b, c, d]: [[f64; 3]; 4]| {
            for t in [[a, c, b], [a, d, c]] {
                if area(&t) > 1e-9 {
                    out.push(t);
                }
            }
        };
        for (pair, shapes) in rings.windows(2).zip(outlines.windows(2)) {
            let (near, far) = (pair[0].0, pair[1].0);
            for k in 1..shapes[0].len() {
                let [a, b] = [shapes[0][k - 1], shapes[0][k]].map(|p| self.point(near, p[0], p[1]));
                let [c, d] = [shapes[1][k], shapes[1][k - 1]].map(|p| self.point(far, p[0], p[1]));
                quad(&mut inner, [a, d, c, b]);
            }
        }
        // One floor, as wide as it's ever going to be, so nothing on it catches a foot.
        let half = self.join.width / 2.0;
        let corner = |along: f64, side: f64, up: f64| self.point(along, side, up);
        let l = self.length;
        quad(
            &mut inner,
            [
                corner(0.0, -half, 0.0),
                corner(0.0, half, 0.0),
                corner(l, half, 0.0),
                corner(l, -half, 0.0),
            ],
        );
        // The block's ends, round the way through, and its sides, top and bottom.
        let (side, low, high) = (half + SIDE_FT, -OVER_FT, self.join.height + OVER_FT);
        let last = outlines.len() - 1;
        for (along, shape, flip) in [(0.0, &outlines[0], false), (l, &outlines[last], true)] {
            let mut push = |q: [[f64; 2]; 4]| {
                let mut q = q.map(|p| corner(along, p[0], p[1]));
                if flip {
                    q.reverse();
                }
                quad(&mut outer, q);
            };
            for k in 1..shape.len() {
                let (a, b) = (shape[k - 1], shape[k]);
                // From each stretch of the outline out to the block's edge, over it or to its side.
                if b[0] - a[0] > 1e-9 {
                    push([a, b, [b[0], high], [a[0], high]]);
                }
            }
            let (first, end) = (shape[0][0], shape[shape.len() - 1][0]);
            push([[-side, low], [first, low], [first, high], [-side, high]]);
            push([[end, low], [side, low], [side, high], [end, high]]);
            push([[first, low], [end, low], [end, 0.0], [first, 0.0]]);
        }
        let at = |along: f64, s: f64, up: f64| corner(along, s, up);
        quad(
            &mut outer,
            [
                at(0.0, -side, high),
                at(0.0, side, high),
                at(l, side, high),
                at(l, -side, high),
            ],
        );
        quad(
            &mut outer,
            [
                at(0.0, -side, low),
                at(l, -side, low),
                at(l, side, low),
                at(0.0, side, low),
            ],
        );
        quad(
            &mut outer,
            [
                at(0.0, -side, low),
                at(0.0, -side, high),
                at(l, -side, high),
                at(l, -side, low),
            ],
        );
        quad(
            &mut outer,
            [
                at(0.0, side, low),
                at(l, side, low),
                at(l, side, high),
                at(0.0, side, high),
            ],
        );
        (self.inner, self.outer) = (inner, outer);
    }

    /// The block's six faces, as planes: a point is in it where every one is 0 or less.
    fn planes(&self) -> [[f64; 4]; 6] {
        let ([ax, az], f, rise) = (self.way, self.from, self.rise());
        let side = self.join.width / 2.0 + SIDE_FT;
        let along = [ax, 0.0, az, -(ax * f[0] + az * f[2])];
        let across = [az, 0.0, -ax, -(az * f[0] - ax * f[2])];
        // How far over the floor.
        let up = [-rise * along[0], 1.0, -rise * along[2], -rise * along[3] - f[1]];
        let less = |p: [f64; 4], by: f64| [p[0], p[1], p[2], p[3] - by];
        let turned = |p: [f64; 4]| p.map(|v| -v);
        [
            turned(along),
            less(along, self.length),
            less(across, side),
            less(turned(across), side),
            less(up, self.join.height + OVER_FT),
            less(turned(up), OVER_FT),
        ]
    }

    /// A mesh, three numbers a corner and three corners a triangle, with what of it is in the block
    /// cut away; None where none of it is.
    pub fn cut(&self, positions: &[f64], indices: &[u32]) -> Option<(Vec<f64>, Vec<u32>)> {
        let (b, planes) = (self.bounds(), self.planes());
        let (mut corners, mut triangles) = (positions.to_vec(), Vec::with_capacity(indices.len()));
        let mut changed = false;
        for t in indices.as_chunks::<3>().0 {
            let tri = t.map(|i| {
                let v = i as usize * 3;
                [positions[v], positions[v + 1], positions[v + 2]]
            });
            let clear = (0..3).any(|k| {
                tri.iter().all(|p| p[k] < b[k] + SAME_FT) || tri.iter().all(|p| p[k] > b[k + 3] - SAME_FT)
            });
            if clear {
                triangles.extend(t);
                continue;
            }
            let (mut inside, mut kept) = (tri.to_vec(), Vec::new());
            for plane in &planes {
                let (out, within) = split(&inside, *plane);
                kept.push(out);
                inside = within;
                if inside.len() < 3 {
                    break;
                }
            }
            if inside.len() < 3 {
                triangles.extend(t);
                continue;
            }
            changed = true;
            for poly in kept.iter().filter(|p| p.len() >= 3) {
                for k in 2..poly.len() {
                    let part = [poly[0], poly[k - 1], poly[k]];
                    if area(&part) <= 1e-9 {
                        continue;
                    }
                    let first = (corners.len() / 3) as u32;
                    corners.extend(part.iter().flatten());
                    triangles.extend([first, first + 1, first + 2]);
                }
            }
        }
        changed.then_some((corners, triangles))
    }
}

/// Polygon `poly`'s parts over and under `plane`.
fn split(poly: &[[f64; 3]], plane: [f64; 4]) -> (Vec<[f64; 3]>, Vec<[f64; 3]>) {
    let off = |p: &[f64; 3]| {
        let d = plane[0] * p[0] + plane[1] * p[1] + plane[2] * p[2] + plane[3];
        if d.abs() < SAME_FT { 0.0 } else { d }
    };
    let (mut over, mut under) = (Vec::new(), Vec::new());
    let mut crossed = false;
    for (k, p) in poly.iter().enumerate() {
        let q = &poly[(k + 1) % poly.len()];
        let (a, b) = (off(p), off(q));
        crossed |= a > 0.0;
        if a >= 0.0 {
            over.push(*p);
        }
        if a <= 0.0 {
            under.push(*p);
        }
        if a * b < 0.0 {
            let t = a / (a - b);
            let at = std::array::from_fn(|k| p[k] + (q[k] - p[k]) * t);
            over.push(at);
            under.push(at);
        }
    }
    if !crossed {
        over.clear();
    }
    if poly.iter().all(|p| off(p) >= 0.0) {
        under.clear();
    }
    (over, under)
}

fn cross(t: &[[f64; 3]; 3]) -> [f64; 3] {
    let [u, w] = [1, 2].map(|n| [0, 1, 2].map(|k| t[n][k] - t[0][k]));
    [
        u[1] * w[2] - u[2] * w[1],
        u[2] * w[0] - u[0] * w[2],
        u[0] * w[1] - u[1] * w[0],
    ]
}

fn area(t: &[[f64; 3]; 3]) -> f64 {
    let n = cross(t);
    n[0].hypot(n[1]).hypot(n[2]) / 2.0
}

/// Triangle `t`'s height over (x, z), and how much it faces up; None where it isn't over it.
fn over(t: &[[f64; 3]; 3], x: f64, z: f64) -> Option<(f64, f64)> {
    let n = cross(t);
    let size = n[0].hypot(n[1]).hypot(n[2]);
    if n[1].abs() <= 1e-6 * size {
        return None;
    }
    let turn = |a: [f64; 3], b: [f64; 3]| (b[0] - a[0]) * (z - a[2]) - (b[2] - a[2]) * (x - a[0]);
    let sides = [turn(t[0], t[1]), turn(t[1], t[2]), turn(t[2], t[0])];
    let near = 1e-7;
    if sides.iter().any(|s| *s < -near) && sides.iter().any(|s| *s > near) {
        return None;
    }
    let y = t[0][1] - (n[0] * (x - t[0][0]) + n[2] * (z - t[0][2])) / n[1];
    Some((y, n[1] / size))
}

/// The networks' air `spans` over (x, z), with the pieces' blocks filled in it and the air of their
/// ways through opened, and the heights of the blocks' tops that can be stood on there.
pub fn joined(
    spans: Vec<NetSpan>,
    pieces: &[std::sync::Arc<Piece>],
    x: f64,
    z: f64,
) -> (Vec<NetSpan>, Vec<f64>) {
    let (mut spans, mut tops) = (spans, Vec::new());
    for piece in pieces {
        let Some([low, high]) = piece.block_at(x, z) else {
            continue;
        };
        let mut left = Vec::with_capacity(spans.len() + 1);
        for s in spans {
            let BakeSpan { floor, ceiling } = s.span;
            if ceiling <= low || floor >= high {
                left.push(s);
                continue;
            }
            if floor < low {
                let span = BakeSpan { floor, ceiling: low };
                left.push(NetSpan {
                    net: s.net.clone(),
                    span,
                });
            }
            if ceiling > high {
                tops.push(high);
                let span = BakeSpan { floor: high, ceiling };
                left.push(NetSpan { net: s.net, span });
            }
        }
        left.extend(piece.air_at(x, z));
        spans = left;
    }
    (spans, tops)
}

#[cfg(test)]
#[path = "joins_tests.rs"]
mod tests;

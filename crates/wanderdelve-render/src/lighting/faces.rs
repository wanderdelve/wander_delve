//! The faces of slabs that take light, in the numbering the old client's `lighting/records.js`
//! gives them (slabFaces): 0 a slab's top, 1 its underside, 2 and on each ring of its sides, its
//! outline's then its holes', and -1 a whole flight of stairs, as one spot over its middle. Each
//! is a grid of spots about CELL_FT apart, set a little off the face.

use wanderdelve_ground::{CELL_FT, Slab};

/// A spot sits this far off its face.
const OFF_FT: f64 = 0.08;

/// A face that takes light: its id, and its grid of spots, nu by nv.
#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    pub id: i32,
    pub nu: usize,
    pub nv: usize,
    shape: Shape,
}

#[derive(Debug, Clone, PartialEq)]
enum Shape {
    /// A flat face: spot (i, j) is at o + u (u0 + du i) + v (v0 + dv j), set `off` along `n`,
    /// facing n times `sign`.
    Flat {
        o: [f64; 3],
        u: [f64; 3],
        v: [f64; 3],
        n: [f64; 3],
        u0: f64,
        du: f64,
        v0: f64,
        dv: f64,
        off: f64,
        sign: f64,
    },
    /// A ring of sides: spot i is du i round the ring's edges, and j dv down the slab's
    /// thickness, along `down`.
    Ring {
        edges: Vec<([f64; 3], [f64; 3])>,
        lengths: Vec<f64>,
        outs: Vec<[f64; 3]>,
        du: f64,
        dv: f64,
        down: [f64; 3],
    },
    /// One spot, over a flight of stairs.
    Spot([f64; 3]),
}

impl Face {
    /// Where spot (i, j) is.
    pub fn at(&self, i: usize, j: usize) -> [f64; 3] {
        match &self.shape {
            Shape::Flat {
                o,
                u,
                v,
                n,
                u0,
                du,
                v0,
                dv,
                off,
                ..
            } => {
                let (pu, pv) = (u0 + du * i as f64, v0 + dv * j as f64);
                std::array::from_fn(|k| o[k] + u[k] * pu + v[k] * pv + n[k] * off)
            }
            Shape::Ring {
                edges,
                lengths,
                outs,
                du,
                dv,
                down,
            } => {
                let (e, t) = edge_at(lengths, du * i as f64);
                let (p, q) = edges[e];
                std::array::from_fn(|k| {
                    p[k] + (q[k] - p[k]) * t + outs[e][k] * OFF_FT + down[k] * dv * j as f64
                })
            }
            Shape::Spot(p) => *p,
        }
    }

    /// Where a corner at (u, v) across the face, as slab meshes have them (slabs/mesh.rs), is on
    /// its grid of spots, from (0, 0) to (nu - 1, nv - 1): on a top or underside, its place across
    /// the slab's outline; on a ring of sides, how far round the ring and how far down, negative.
    pub fn spot_of(&self, u: f64, v: f64) -> [f64; 2] {
        let (i, j) = match &self.shape {
            Shape::Flat { u0, du, v0, dv, .. } => ((u - u0) / du, (v - v0) / dv),
            Shape::Ring { du, dv, .. } => (u / du, -v / dv),
            Shape::Spot(_) => (0.0, 0.0),
        };
        let fix = |x: f64| if x.is_finite() { x } else { 0.0 };
        [
            fix(i).clamp(0.0, (self.nu - 1) as f64),
            fix(j).clamp(0.0, (self.nv - 1) as f64),
        ]
    }

    /// Which way spot (i, _) faces.
    pub fn normal(&self, i: usize) -> [f64; 3] {
        match &self.shape {
            Shape::Flat { n, sign, .. } => n.map(|v| v * sign),
            Shape::Ring {
                lengths, outs, du, ..
            } => outs[edge_at(lengths, du * i as f64).0],
            Shape::Spot(_) => [0.0, 1.0, 0.0],
        }
    }
}

impl Face {
    /// A flat face numbered `id`, through `o`, with unit axes `u` and `v` along it and `n` out of
    /// it, from u0 to u1 along u and v0 to v1 along v: a placed structure's.
    pub fn flat(
        id: i32,
        o: [f64; 3],
        u: [f64; 3],
        v: [f64; 3],
        n: [f64; 3],
        [u0, u1, v0, v1]: [f64; 4],
    ) -> Face {
        let (w, h) = ((u1 - u0).max(0.0), (v1 - v0).max(0.0));
        let (nu, nv) = (cells_of(w), cells_of(h));
        Face {
            id,
            nu,
            nv,
            shape: Shape::Flat {
                o,
                u,
                v,
                n,
                u0,
                du: w / (nu - 1) as f64,
                v0,
                dv: h / (nv - 1) as f64,
                off: OFF_FT,
                sign: 1.0,
            },
        }
    }

    /// A sphere round it, its middle and radius.
    pub fn sphere(&self) -> ([f64; 3], f64) {
        let (a, b) = (self.at(0, 0), self.at(self.nu - 1, self.nv - 1));
        let (c, d) = (self.at(self.nu - 1, 0), self.at(0, self.nv - 1));
        let points = [a, b, c, d];
        let middle: [f64; 3] = std::array::from_fn(|k| points.iter().map(|p| p[k]).sum::<f64>() / 4.0);
        let r = points.iter().map(|p| length(sub(*p, middle))).fold(0.0, f64::max);
        (middle, r + 0.5)
    }
}

/// Which edge of a ring `s` feet round it is on, and how far along it, 0 to 1.
fn edge_at(lengths: &[f64], mut s: f64) -> (usize, f64) {
    let mut e = 0;
    while e < lengths.len() - 1 && s > lengths[e] {
        s -= lengths[e];
        e += 1;
    }
    let l = if lengths[e] == 0.0 { 1.0 } else { lengths[e] };
    (e, (s / l).min(1.0))
}

/// How many spots `feet` across holds, CELL_FT apart or a little less, both ends among them.
fn cells_of(feet: f64) -> usize {
    (feet / CELL_FT).ceil().max(1.0) as usize + 1
}

pub(crate) fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|k| a[k] - b[k])
}

pub(crate) fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn length(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

/// A slab's faces.
pub fn slab_faces(slab: &Slab) -> Vec<Face> {
    let o = slab.face(&[[0.0, 0.0]])[0];
    let n = slab.up();
    if slab.kind.as_deref() == Some("stairs") {
        let count = slab.outline.len() as f64;
        let cu = slab.outline.iter().map(|p| p[0]).sum::<f64>() / count;
        let cv = slab.outline.iter().map(|p| p[1]).sum::<f64>() / count;
        let c = slab.face(&[[cu, cv]])[0];
        return vec![Face {
            id: -1,
            nu: 1,
            nv: 1,
            shape: Shape::Spot(std::array::from_fn(|k| c[k] + n[k] * 1.5)),
        }];
    }
    let u = sub(slab.face(&[[1.0, 0.0]])[0], o);
    let v = sub(slab.face(&[[0.0, 1.0]])[0], o);
    let us = slab.outline.iter().map(|p| p[0]);
    let vs = slab.outline.iter().map(|p| p[1]);
    let (u0, u1) = (
        us.clone().fold(f64::INFINITY, f64::min),
        us.fold(f64::NEG_INFINITY, f64::max),
    );
    let (v0, v1) = (
        vs.clone().fold(f64::INFINITY, f64::min),
        vs.fold(f64::NEG_INFINITY, f64::max),
    );
    let (w, h) = (u1 - u0, v1 - v0);
    let (nu, nv) = (cells_of(w), cells_of(h));
    let (du, dv) = (w / (nu - 1) as f64, h / (nv - 1) as f64);
    let flat = |id, depth: f64, sign: f64| Face {
        id,
        nu,
        nv,
        shape: Shape::Flat {
            o,
            u,
            v,
            n,
            u0,
            du,
            v0,
            dv,
            off: sign * OFF_FT - depth,
            sign,
        },
    };
    let mut faces = vec![flat(0, 0.0, 1.0), flat(1, slab.thickness, -1.0)];
    for (k, ring) in std::iter::once(&slab.outline).chain(&slab.holes).enumerate() {
        faces.push(side_ring(slab, ring, k, n));
    }
    faces
}

fn side_ring(slab: &Slab, ring: &[[f64; 2]], k: usize, n: [f64; 3]) -> Face {
    let points = slab.face(ring);
    let edges: Vec<([f64; 3], [f64; 3])> = (0..points.len())
        .map(|i| (points[i], points[(i + 1) % points.len()]))
        .collect();
    let lengths: Vec<f64> = edges.iter().map(|(p, q)| length(sub(*q, *p))).collect();
    let total: f64 = lengths.iter().sum();
    let mut turning = [0.0; 3];
    for (p, q) in &edges {
        let c = cross(*p, *q);
        for a in 0..3 {
            turning[a] += c[a];
        }
    }
    let sign = (if dot(turning, n) >= 0.0 { 1.0 } else { -1.0 }) * if k > 0 { -1.0 } else { 1.0 };
    let outs = edges
        .iter()
        .map(|(p, q)| {
            let c = cross(sub(*q, *p), n);
            let l = length(c);
            let l = if l == 0.0 { 1.0 } else { l };
            c.map(|v| v * sign / l)
        })
        .collect();
    let (nu, nv) = (cells_of(total), cells_of(slab.thickness));
    Face {
        id: 2 + k as i32,
        nu,
        nv,
        shape: Shape::Ring {
            edges,
            lengths,
            outs,
            du: total / (nu - 1) as f64,
            dv: slab.thickness / (nv - 1) as f64,
            down: n.map(|v| -v),
        },
    }
}

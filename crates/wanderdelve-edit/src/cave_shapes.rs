//! The shapes caves are carved with, after the old editor's `caves.js` and `cavernShapes.js`.
use crate::{
    cave_air::{Air, snap},
    cave_ops::Point,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Shape {
    /// Half its sides, about its middle.
    Box([f64; 3]),
    /// Half an ellipsoid of these radii standing on a floor through its middle, which rises
    /// `pitch` ft for each foot it goes the way it faces.
    Dome { radii: [f64; 3], pitch: f64 },
    /// Of this radius, about its middle.
    Sphere(f64),
    /// Upright, about its middle.
    Cylinder { radius: f64, half: f64 },
}

/// A shape where it's put, facing `yaw` radians, from +z toward +x.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Piece {
    pub shape: Shape,
    pub at: Point,
    pub yaw: f64,
}

impl Piece {
    pub(crate) fn new(shape: Shape, at: Point) -> Piece {
        Piece { shape, at, yaw: 0. }
    }

    /// The heights it covers over (x, z).
    pub(crate) fn reach(&self, x: f64, z: f64) -> Option<(f64, f64)> {
        let [cx, cy, cz] = self.at;
        let (dx, dz) = (x - cx, z - cz);
        let (s, c) = self.yaw.sin_cos();
        let (u, v) = (dx * c - dz * s, dx * s + dz * c);
        match self.shape {
            Shape::Cylinder { radius, half } => {
                (dx * dx + dz * dz < radius * radius).then_some((cy - half, cy + half))
            }
            Shape::Sphere(r) => {
                let h = r * r - dx * dx - dz * dz;
                (h > 0.).then(|| (cy - h.sqrt(), cy + h.sqrt()))
            }
            Shape::Dome {
                radii: [rx, ry, rz],
                pitch,
            } => {
                let d = (u / rx).powi(2) + (v / rz).powi(2);
                let floor = cy + v * pitch;
                (d < 1.).then(|| (floor, floor + ry * (1. - d).sqrt()))
            }
            Shape::Box([hx, hy, hz]) => (u.abs() <= hx && v.abs() <= hz).then_some((cy - hy, cy + hy)),
        }
    }

    /// The columns it may touch along an axis its middle is at `c` on, by number.
    fn cells(&self, c: f64) -> std::ops::RangeInclusive<i32> {
        let r = match self.shape {
            Shape::Sphere(radius) | Shape::Cylinder { radius, .. } => radius,
            Shape::Dome { radii, .. } => radii[0].max(radii[2]),
            Shape::Box([hx, _, hz]) => hx.hypot(hz),
        };
        ((c - r) / 4.).floor() as i32..=((c + r) / 4.).floor() as i32
    }

    /// The columns whose middles it's over, by corner, and the voxel levels it's from and to there.
    pub(crate) fn covers(&self) -> Vec<((i32, i32), i32, i32)> {
        let mut out = vec![];
        for j in self.cells(self.at[2]) {
            for i in self.cells(self.at[0]) {
                let (x, z) = (i * 4, j * 4);
                if let Some((low, high)) = self.reach(f64::from(x + 2), f64::from(z + 2)) {
                    out.push(((x, z), snap(low), snap(high)));
                }
            }
        }
        out
    }

    /// The columns it cuts, by corner, and how much of each. Filling covers every column it touches,
    /// up through the ground where it comes within a foot of it. Opening covers those whose middles
    /// it's over, and leaves 4 ft of rock under the ground.
    pub(crate) fn cuts(
        &self,
        ground: impl Fn(f64, f64) -> Option<f64>,
        fill: bool,
    ) -> Vec<((i32, i32), Air)> {
        let [cx, _, cz] = self.at;
        let mut out = vec![];
        for j in self.cells(cz) {
            for i in self.cells(cx) {
                let (x, z) = (f64::from(i * 4), f64::from(j * 4));
                let hit = if fill {
                    self.reach(cx.clamp(x, x + 4.), cz.clamp(z, z + 4.))
                } else {
                    self.reach(x + 2., z + 2.)
                };
                let Some((low, high)) = hit else { continue };
                let Some(ground) = ground(x + 2., z + 2.) else {
                    continue;
                };
                let top = match fill {
                    true if high > ground - 1. => ground + 8.,
                    true => high,
                    false => high.min(ground - 4.),
                };
                let (lo, hi) = (snap(low), snap(top));
                if hi > lo {
                    out.push(((i * 4, j * 4), Air { lo, hi, open: false }));
                }
            }
        }
        out
    }
}

/// A ramp's air, 14 ft high and `across` ft either side of `points`, [u, v], climbing evenly from
/// `y0` to `y1` along them, in pieces.
pub(crate) fn ledge(points: &[[f64; 2]], y0: f64, y1: f64, across: f64) -> Vec<Piece> {
    const STEP: f64 = 12.;
    let mut along = vec![0.];
    for p in points.windows(2) {
        along.push(along[along.len() - 1] + (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]));
    }
    let length = along[along.len() - 1];
    let pieces = (length / STEP).ceil().max(1.);
    let spot = |s: f64| {
        let k = (1..points.len() - 1)
            .find(|&k| along[k] >= s)
            .unwrap_or(points.len() - 1);
        let t = (s - along[k - 1]) / (along[k] - along[k - 1]).max(1e-9);
        [0, 1].map(|i| points[k - 1][i] + (points[k][i] - points[k - 1][i]) * t)
    };
    let height = |s: f64| y0 + (y1 - y0) * s / length;
    (0..pieces as usize)
        .map(|n| {
            let [s0, s1] = [n, n + 1].map(|n| n as f64 / pieces * length);
            let (p, q) = (spot(s0), spot(s1));
            let run = (q[0] - p[0]).hypot(q[1] - p[1]).max(1e-9);
            Piece {
                shape: Shape::Dome {
                    radii: [across, 14., run / 2. + STEP / 2.],
                    pitch: (height(s1) - height(s0)) / run,
                },
                at: [
                    (p[0] + q[0]) / 2.,
                    (height(s0) + height(s1)) / 2.,
                    (p[1] + q[1]) / 2.,
                ],
                yaw: (q[0] - p[0]).atan2(q[1] - p[1]),
            }
        })
        .collect()
}

/// Where something laid out in its own feet goes: u across it, y up and v the way it faces, mirrored
/// across, turned by `yaw` degrees and put at `at`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Place {
    pub at: Point,
    pub yaw: f64,
    pub mirror: bool,
}

impl Place {
    /// Where its own [u, v] is in the Land, [x, z].
    pub(crate) fn flat(&self, [u, v]: [f64; 2]) -> [f64; 2] {
        let (s, c) = self.yaw.to_radians().sin_cos();
        let u = if self.mirror { -u } else { u };
        [self.at[0] + u * c + v * s, self.at[2] - u * s + v * c]
    }

    /// Where [x, z] in the Land is in its own feet, [u, v].
    pub(crate) fn back(&self, [x, z]: [f64; 2]) -> [f64; 2] {
        let (s, c) = self.yaw.to_radians().sin_cos();
        let (dx, dz) = (x - self.at[0], z - self.at[2]);
        let u = dx * c - dz * s;
        [if self.mirror { -u } else { u }, dx * s + dz * c]
    }

    pub(crate) fn put(&self, p: Piece) -> Piece {
        let [x, z] = self.flat([p.at[0], p.at[2]]);
        let turn = if self.mirror { -p.yaw } else { p.yaw };
        Piece {
            at: [x, self.at[1] + p.at[1], z],
            yaw: turn + self.yaw.to_radians(),
            ..p
        }
    }
}

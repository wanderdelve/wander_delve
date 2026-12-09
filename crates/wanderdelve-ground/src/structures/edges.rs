//! The edges a plan's outlines and walls are drawn with, straight or arcs, and the rings of them an
//! outline is.

use std::f64::consts::PI;

use super::STRUCTURE_EPS;

/// An edge of an outline or a wall's line: straight, or an arc round centre.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct PlanEdge {
    pub(super) from: [f64; 2],
    pub(super) to: [f64; 2],
    pub(super) arc: bool,
    pub(super) length: f64,
    pub(super) centre: [f64; 2],
    pub(super) radius: f64,
    pub(super) start: f64,
    /// Radians, x-z angles growing for a bulge to the left.
    pub(super) sweep: f64,
}

impl PlanEdge {
    pub(super) fn new(from: [f64; 2], to: [f64; 2], arc_deg: f64) -> PlanEdge {
        let chord = (to[0] - from[0]).hypot(to[1] - from[1]);
        let mut e = PlanEdge {
            from,
            to,
            length: chord,
            ..Default::default()
        };
        if arc_deg == 0.0 {
            return e;
        }
        let sweep = arc_deg * PI / 180.0;
        let radius = chord / (2.0 * (sweep.abs() / 2.0).sin());
        let (lx, lz) = ((to[1] - from[1]) / chord, -(to[0] - from[0]) / chord);
        let side = if sweep < 0.0 { -1.0 } else { 1.0 };
        let off = radius * (sweep.abs() / 2.0).cos() * -side;
        let centre = [
            (from[0] + to[0]) / 2.0 + lx * off,
            (from[1] + to[1]) / 2.0 + lz * off,
        ];
        e.arc = true;
        e.centre = centre;
        e.radius = radius;
        e.sweep = sweep;
        e.start = (from[1] - centre[1]).atan2(from[0] - centre[0]);
        e.length = radius * sweep.abs();
        e
    }

    /// How far round an arc's sweep a point's angle is, as a share of it.
    fn share_around(&self, x: f64, z: f64) -> f64 {
        let mut turn = (z - self.centre[1]).atan2(x - self.centre[0]) - self.start;
        let way = if self.sweep < 0.0 { -1.0 } else { 1.0 };
        turn = ((turn * way) % (2.0 * PI) + 2.0 * PI) % (2.0 * PI);
        turn / self.sweep.abs()
    }

    /// How far a point is from the edge, and how far along it the nearest point is.
    pub(super) fn near(&self, x: f64, z: f64) -> (f64, f64) {
        if !self.arc {
            let (dx, dz) = (self.to[0] - self.from[0], self.to[1] - self.from[1]);
            let mut t = 0.0;
            if self.length > STRUCTURE_EPS {
                t =
                    0f64.max(1f64.min(
                        ((x - self.from[0]) * dx + (z - self.from[1]) * dz) / (self.length * self.length),
                    ));
            }
            return (
                (x - self.from[0] - dx * t).hypot(z - self.from[1] - dz * t),
                t * self.length,
            );
        }
        let share = self.share_around(x, z);
        if share <= 1.0 {
            return (
                ((x - self.centre[0]).hypot(z - self.centre[1]) - self.radius).abs(),
                share * self.length,
            );
        }
        let (a, b) = (
            (x - self.from[0]).hypot(z - self.from[1]),
            (x - self.to[0]).hypot(z - self.to[1]),
        );
        if a <= b { (a, 0.0) } else { (b, self.length) }
    }

    /// The point t of the way along the edge.
    pub(super) fn point_at(&self, t: f64) -> [f64; 2] {
        if !self.arc {
            return [
                self.from[0] + (self.to[0] - self.from[0]) * t,
                self.from[1] + (self.to[1] - self.from[1]) * t,
            ];
        }
        let a = self.start + self.sweep * t;
        [
            self.centre[0] + self.radius * a.cos(),
            self.centre[1] + self.radius * a.sin(),
        ]
    }
}

/// The edges of an outline, each corner [x, z] or [x, z, arc] to the next.
#[derive(Debug, Clone, Default)]
pub(super) struct PlanRing(pub(super) Vec<PlanEdge>);

impl PlanRing {
    pub(super) fn new(outline: &[Vec<f64>]) -> PlanRing {
        let mut r = Vec::with_capacity(outline.len());
        for (n, c) in outline.iter().enumerate() {
            let next = &outline[(n + 1) % outline.len()];
            let arc = if c.len() == 3 { c[2] } else { 0.0 };
            r.push(PlanEdge::new([c[0], c[1]], [next[0], next[1]], arc));
        }
        PlanRing(r)
    }

    /// Whether a point is inside the ring: how many times a ray toward +x crosses its edges.
    pub(super) fn inside(&self, x: f64, z: f64) -> bool {
        let mut into = false;
        for e in &self.0 {
            if !e.arc {
                let (ax, az, bx, bz) = (e.from[0], e.from[1], e.to[0], e.to[1]);
                if (az > z) != (bz > z) && x < ax + (z - az) * (bx - ax) / (bz - az) {
                    into = !into;
                }
                continue;
            }
            let dz = z - e.centre[1];
            if dz.abs() >= e.radius {
                continue;
            }
            let dx = (e.radius * e.radius - dz * dz).sqrt();
            for cx in [e.centre[0] - dx, e.centre[0] + dx] {
                if cx <= x {
                    continue;
                }
                let share = e.share_around(cx, z);
                if share > STRUCTURE_EPS && share < 1.0 - STRUCTURE_EPS {
                    into = !into;
                }
            }
        }
        into
    }

    /// How far a point is from the ring's nearest edge.
    pub(super) fn gap(&self, x: f64, z: f64) -> f64 {
        let mut best = f64::INFINITY;
        for e in &self.0 {
            best = best.min(e.near(x, z).0);
        }
        best
    }
}

//! Structures where their placements stand them, asked in continent feet.

use std::sync::Arc;

use serde::Deserialize;

use super::plan::null_default;
use super::{PreparedStructure, Through, radians};
use crate::things::Thing;

/// Where a structure stands, as a placed file's structures list holds it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Placement {
    pub id: String,
    pub structure: String,
    pub at: [f64; 3],
    pub turn: f64,
    #[serde(deserialize_with = "null_default")]
    pub tiles: Vec<[i64; 2]>,
}

/// A prepared structure where a placement stands it, asked in continent feet.
#[derive(Debug, Clone)]
pub struct PlacedStructure {
    prepared: Arc<PreparedStructure>,
    /// Its placement's.
    pub id: String,
    at: [f64; 3],
    c: f64,
    s: f64,
}

/// A stretch of a doorway: its right and left ends, the way out, and the height of its floor.
type Stretch = ([f64; 2], [f64; 2], [f64; 2], f64);

/// A doorway out of a placed structure: the middle of its floor at the structure's edge, in continent
/// feet, the way out, a unit long, and how wide it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Doorway {
    pub at: [f64; 3],
    pub out: [f64; 2],
    pub width: f64,
}

/// Stands a prepared structure where a placement says.
pub fn place(p: Arc<PreparedStructure>, at: [f64; 3], turn_deg: f64) -> PlacedStructure {
    let r = radians(turn_deg);
    PlacedStructure {
        prepared: p,
        id: String::new(),
        at,
        c: r.cos(),
        s: r.sin(),
    }
}

impl PlacedStructure {
    /// Its floors' objects, turned and moved with it.
    pub fn objects(&self) -> impl Iterator<Item = Thing> {
        let turn = self.s.atan2(self.c);
        self.prepared.objects().iter().map(move |o| Thing {
            x: self.at[0] + o.x * self.c - o.z * self.s,
            z: self.at[2] + o.x * self.s + o.z * self.c,
            y: self.at[1] + o.y,
            yaw: o.yaw - turn,
            ..o.clone()
        })
    }

    /// The tiles it reaches, [tx, tz], by its box and a foot past it: what a placed file kept as
    /// its tiles. None for a structure with nothing in it.
    pub fn tiles(&self) -> Vec<[i64; 2]> {
        let b = self.prepared.box_;
        if !(b[0].is_finite() && b[3].is_finite()) {
            return Vec::new();
        }
        let (mut x0, mut z0, mut x1, mut z1) =
            (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for (x, z) in [(b[0], b[2]), (b[3], b[2]), (b[0], b[5]), (b[3], b[5])] {
            let (wx, wz) = self.world(x, z);
            (x0, z0, x1, z1) = (x0.min(wx), z0.min(wz), x1.max(wx), z1.max(wz));
        }
        let tile = |v: f64| (v / crate::plate::TILE_FT).floor() as i64;
        let mut out = Vec::new();
        for tz in tile(z0 - 1.0)..=tile(z1 + 1.0) {
            for tx in tile(x0 - 1.0)..=tile(x1 + 1.0) {
                out.push([tx, tz]);
            }
        }
        out
    }

    /// The structure it stands, in its own feet.
    pub fn prepared(&self) -> &Arc<PreparedStructure> {
        &self.prepared
    }

    /// Its doorways out, each once however many pieces of floor it's off.
    pub fn doorways(&self) -> Vec<Doorway> {
        let m = self.prepared.mesh();
        let same = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) < 0.05;
        let mut all: Vec<Stretch> = Vec::new();
        for d in &m.doors {
            let mid = [0, 1].map(|k| (d.right[k] + d.left[k]) / 2.0);
            let floor = m.pieces[d.piece as usize].floor.at(mid[0], mid[1]);
            let (mut right, mut left) = (d.right, d.left);
            while let Some(k) = all.iter().position(|o| {
                same(o.2, d.out) && (o.3 - floor).abs() < 0.1 && (same(o.0, left) || same(o.1, right))
            }) {
                let o = all.swap_remove(k);
                (right, left) = if same(o.0, left) {
                    (right, o.1)
                } else {
                    (o.0, left)
                };
            }
            all.push((right, left, d.out, floor));
        }
        all.into_iter()
            .map(|(right, left, out, floor)| {
                let (x, z) = self.world((right[0] + left[0]) / 2.0, (right[1] + left[1]) / 2.0);
                Doorway {
                    at: [x, floor + self.at[1], z],
                    out: [
                        out[0] * self.c - out[1] * self.s,
                        out[0] * self.s + out[1] * self.c,
                    ],
                    width: (right[0] - left[0]).hypot(right[1] - left[1]),
                }
            })
            .collect()
    }

    /// Where it stands, in continent feet.
    pub fn at(&self) -> [f64; 3] {
        self.at
    }

    /// Its own (x, z) for continent (x, z).
    pub fn local(&self, x: f64, z: f64) -> (f64, f64) {
        let (dx, dz) = (x - self.at[0], z - self.at[2]);
        (dx * self.c + dz * self.s, -dx * self.s + dz * self.c)
    }

    /// Continent (x, z) for (x, z) in its own feet.
    pub fn world(&self, x: f64, z: f64) -> (f64, f64) {
        (
            self.at[0] + x * self.c - z * self.s,
            self.at[2] + x * self.s + z * self.c,
        )
    }

    /// A continent point in its own feet.
    pub fn local3(&self, p: [f64; 3]) -> [f64; 3] {
        let (x, z) = self.local(p[0], p[2]);
        [x, p[1] - self.at[1], z]
    }

    /// The heights in continent feet you could stand on at continent (x, z).
    pub fn footholds(&self, x: f64, z: f64, steepest: f64) -> Vec<f64> {
        self.foothold_slopes(x, z, steepest).0
    }

    /// footholds, and how steep each one's face is, rise over run.
    pub fn foothold_slopes(&self, x: f64, z: f64, steepest: f64) -> (Vec<f64>, Vec<f64>) {
        let (lx, lz) = self.local(x, z);
        let (mut tops, slopes) = self.prepared.foothold_slopes(lx, lz, steepest);
        for t in &mut tops {
            *t += self.at[1];
        }
        (tops, slopes)
    }

    /// The lowest face of its hull, if it's a ship, over continent (x, z), in continent feet: over
    /// it the water's kept out.
    pub fn hull_floor(&self, x: f64, z: f64) -> Option<f64> {
        let (lx, lz) = self.local(x, z);
        self.prepared.hull_floor(lx, lz).map(|y| y + self.at[1])
    }

    /// Whether it runs into an upright cylinder at continent (x, z).
    pub fn hits_trunk(&self, x: f64, z: f64, radius: f64, ground: f64, top: f64) -> bool {
        let (lx, lz) = self.local(x, z);
        self.prepared
            .hits_trunk(lx, lz, radius, ground - self.at[1], top - self.at[1])
    }

    /// Whether it's buried under the ground, which is at `ground` over its anchor (buried).
    pub fn buried(&self, ground: Option<f64>) -> bool {
        super::buried(self.prepared.ground_floor(), self.at[1], ground)
    }

    /// Whether continent (x, z) is inside its footprint.
    pub fn in_footprint(&self, x: f64, z: f64) -> bool {
        let (lx, lz) = self.local(x, z);
        self.prepared.in_footprint(lx, lz)
    }

    /// Whether the line from continent a to b goes into it.
    pub fn enters(&self, a: [f64; 3], b: [f64; 3], through: Through) -> bool {
        self.prepared.enters(self.local3(a), self.local3(b), through)
    }

    /// A sphere round all of it, its middle in continent feet and its radius; None for a structure
    /// with nothing in it.
    pub fn sphere(&self) -> Option<([f64; 3], f64)> {
        let b = self.prepared.box_;
        if !(b[0].is_finite() && b[3].is_finite()) {
            return None;
        }
        let (x, z) = self.world((b[0] + b[3]) / 2.0, (b[2] + b[5]) / 2.0);
        let middle = [x, self.at[1] + (b[1] + b[4]) / 2.0, z];
        Some((middle, (b[3] - b[0]).hypot(b[4] - b[1]).hypot(b[5] - b[2]) / 2.0))
    }

    /// Whether continent point pt is inside one of its solids. `through` is what's going through it.
    pub fn solid_at(&self, pt: [f64; 3], through: Through) -> bool {
        self.prepared.solid_at(self.local3(pt), through)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_and_world_undo_each_other() {
        let p = place(
            Arc::new(super::super::prepare(&Default::default())),
            [100.0, 10.0, 50.0],
            90.0,
        );
        let (x, z) = p.local(100.0, 58.0);
        assert!((x - 8.0).abs() < 1e-9 && z.abs() < 1e-9, "{x}, {z}");
        let (wx, wz) = p.world(x, z);
        assert!((wx - 100.0).abs() < 1e-9 && (wz - 58.0).abs() < 1e-9);
    }

    #[test]
    fn a_sphere_holds_all_of_a_placed_structure() {
        let empty = place(
            Arc::new(super::super::prepare(&Default::default())),
            [0.0; 3],
            0.0,
        );
        assert_eq!(empty.sphere(), None);
        let structure: super::super::Structure = serde_json::from_value(serde_json::json!({
            "floors": [{"id": "f", "y": 0, "height": 10, "areas": [[[0, 0], [20, 0], [20, 16], [0, 16]]],
                "walls": [{"from": [0, 0], "to": [20, 0]}]}]
        }))
        .unwrap();
        let p = place(
            Arc::new(super::super::prepare(&structure)),
            [100.0, 10.0, 50.0],
            90.0,
        );
        let (c, r) = p.sphere().unwrap();
        // Turned 90°, its 20 by 16 ft runs 16 ft west and 20 ft south of where it's placed.
        for corner in [[100.0, 10.0, 50.0], [84.0, 10.0, 70.0], [84.0, 19.9, 50.0]] {
            let d = (0..3).map(|k| (corner[k] - c[k]).powi(2)).sum::<f64>().sqrt();
            assert!(d <= r, "{corner:?} is {d} from {c:?}, past {r}");
        }
        assert!(r < 20.0, "{r}");
    }
}

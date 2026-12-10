//! Structures where their placements stand them, asked in continent feet.

use std::sync::Arc;

use serde::Deserialize;

use super::plan::null_default;
use super::{PreparedStructure, radians};
use crate::{Error, Result};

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

/// Reads the structures a placed file places.
pub fn read_placed_structures(data: &[u8]) -> Result<Vec<Placement>> {
    #[derive(Deserialize)]
    struct File {
        #[serde(default, deserialize_with = "null_default")]
        structures: Vec<Placement>,
    }
    let file: File = serde_json::from_slice(data).map_err(|e| Error::new(e.to_string()))?;
    Ok(file.structures)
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

    /// Whether it runs into an upright cylinder at continent (x, z).
    pub fn hits_trunk(&self, x: f64, z: f64, radius: f64, ground: f64, top: f64) -> bool {
        let (lx, lz) = self.local(x, z);
        self.prepared
            .hits_trunk(lx, lz, radius, ground - self.at[1], top - self.at[1])
    }

    /// Whether continent (x, z) is inside its footprint.
    pub fn in_footprint(&self, x: f64, z: f64) -> bool {
        let (lx, lz) = self.local(x, z);
        self.prepared.in_footprint(lx, lz)
    }

    /// Whether the line from continent a to b goes into it.
    pub fn enters(&self, a: [f64; 3], b: [f64; 3], sight: bool) -> bool {
        self.prepared.enters(self.local3(a), self.local3(b), sight)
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

    /// Whether continent point pt is inside one of its solids. sight lets glass through.
    pub fn solid_at(&self, pt: [f64; 3], sight: bool) -> bool {
        self.prepared.solid_at(self.local3(pt), sight)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_placed_files_structures() {
        let placed = read_placed_structures(
            br#"{"version":2,"objects":[],"slabs":[],"structures":[{"id":"strc0001","structure":"stru0001","at":[4088,10,100],"turn":90,"tiles":[[7,0],[8,0]]}]}"#,
        )
        .unwrap();
        assert_eq!(
            placed,
            vec![Placement {
                id: "strc0001".into(),
                structure: "stru0001".into(),
                at: [4088.0, 10.0, 100.0],
                turn: 90.0,
                tiles: vec![[7, 0], [8, 0]],
            }]
        );
        assert!(read_placed_structures(br#"{"version":2}"#).unwrap().is_empty());
        assert!(read_placed_structures(b"{").is_err());
    }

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

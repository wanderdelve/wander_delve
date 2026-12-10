//! The structures placed on a continent, as the ground has them: each read from structures/<id>.json
//! once, prepared for walking on, and placed where its plates' placed files say.

use std::collections::HashSet;
use std::sync::Arc;

use wanderdelve_world::source::Source;

use super::{PlacedStructure, Placement, PreparedStructure, Structure, StructureLooks, place, prepare};
use crate::things::Thing;
use crate::{Ground, PLATE_FT, Result, TILE_FT};

impl Ground {
    /// The structure with the id, prepared for walking on, read the first time it's asked for, or
    /// None for one the world hasn't got or can't read.
    pub(crate) fn structure(&self, id: &str) -> Result<Option<Arc<PreparedStructure>>> {
        self.structures.get(&id.to_string(), || {
            // Its navmesh is built the first time a search asks for it (PreparedStructure::mesh).
            Ok(self.plan(id)?.map(|s| Arc::new(prepare(&s))))
        })
    }

    /// The plan of the structure with the id, read from structures/<id>.json the first time it's
    /// asked for, or None for one the world hasn't got or can't read.
    pub(crate) fn plan(&self, id: &str) -> Result<Option<Arc<Structure>>> {
        self.plans.get(&id.to_string(), || {
            let Ok(Some(data)) = self.source.named(&format!("structures/{id}.json")) else {
                return Ok(None);
            };
            let Ok(mut s) = serde_json::from_value::<Structure>(data) else {
                return Ok(None);
            };
            if let Source::Package(world) = &*self.source {
                let looks = *self
                    .looks
                    .get_or_init(|| StructureLooks::of(&world.set, &world.slug));
                s.looks = Some(looks);
                if let Some(hull) = &mut s.hull {
                    hull.found = looks.hulls.get(&hull.shape).cloned();
                }
            }
            Ok(Some(Arc::new(s)))
        })
    }

    /// The objects structure placement pl brings into the world whose middles are in plate
    /// (px, pz), turned and moved with it, as placed objects.
    pub(crate) fn placed_objects(&self, pl: &Placement, px: i64, pz: i64) -> Result<Vec<Thing>> {
        let Some(prepared) = self.structure(&pl.structure)? else {
            return Ok(Vec::new());
        };
        let turn = pl.turn * std::f64::consts::PI / 180.0;
        let (c, s) = (turn.cos(), turn.sin());
        let mut out = Vec::new();
        for o in prepared.objects() {
            let mut t = o.clone();
            t.x = pl.at[0] + o.x * c - o.z * s;
            t.z = pl.at[2] + o.x * s + o.z * c;
            if (t.x / PLATE_FT).floor() as i64 != px || (t.z / PLATE_FT).floor() as i64 != pz {
                continue;
            }
            t.y = pl.at[1] + o.y;
            t.yaw = o.yaw - turn;
            out.push(t);
        }
        Ok(out)
    }

    /// The structures placed on the tiles within `by` of (x, z), each once.
    pub(crate) fn structures_near(&self, x: f64, z: f64, by: f64) -> Result<Vec<PlacedStructure>> {
        let tile = |v: f64| (v / TILE_FT).floor() as i64;
        let (tx0, tx1, tz0, tz1) = (tile(x - by), tile(x + by), tile(z - by), tile(z + by));
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for p in self.plates_near(x, z, by)? {
            for pl in &p.structures {
                if seen.contains(&pl.id) {
                    continue;
                }
                if !pl
                    .tiles
                    .iter()
                    .any(|t| t[0] >= tx0 && t[0] <= tx1 && t[1] >= tz0 && t[1] <= tz1)
                {
                    continue;
                }
                seen.insert(pl.id.clone());
                if let Some(prepared) = self.structure(&pl.structure)? {
                    let mut ps = place(prepared, pl.at, pl.turn);
                    ps.id = pl.id.clone();
                    out.push(ps);
                }
            }
        }
        Ok(out)
    }
}

//! Placing structures by hand, as the old browser editor's build tools did
//! (`client/src/model/placedOps.js`): placing one, moving and turning some together, upgrading
//! those on an older version of their structure, and taking them away, each a change to the Land's
//! placed-structures records in the stroke. Two structures may not overlap by the ground their
//! floors cover (wanderdelve_ground::structure_overlap), unless both say they may.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use wanderdelve_ground::{
    OVERLAP_SQFT, Structure, StructureCover, StructureLooks, hull_keel, place, prepare, structure_cover,
    structure_overlap,
};
use wanderdelve_source::placements::Placement;
use wanderdelve_source::records::Records;

use crate::Editing;

/// The Land records placed structures are.
pub const KIND: &str = "placed-structures";
/// The grid a structure's anchor stands on, ft, as the window snaps it.
pub const GRID_FT: f64 = 4.0;
/// How far apart the points looked at round an object for poking into a structure are, ft.
const STEP_FT: f64 = 0.5;
/// How far apart the levels looked at up an object are, ft.
const LEVEL_FT: f64 = 1.0;
/// How far in from an object's edges, top and foot the points looked at are, ft.
const INSET_FT: f64 = 0.25;

/// Where a structure stands, as a placed-structures record holds it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StructurePlacement {
    pub id: String,
    /// The structure: the package's own by id, or another package's, `<package>:<id>`.
    pub structure: String,
    /// Its anchor, its main entrance, [x, y, z] ft.
    pub at: [f64; 3],
    /// Degrees.
    pub turn: f64,
    /// The template it was placed from, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
}

/// A record with an id of its own.
pub(crate) trait Identified {
    fn id(&self) -> &str;
}

impl Identified for StructurePlacement {
    fn id(&self) -> &str {
        &self.id
    }
}

impl Identified for Map<String, Value> {
    fn id(&self) -> &str {
        self.get("id").and_then(Value::as_str).unwrap_or_default()
    }
}

/// The structures' plans placed structures name, read as they're asked for.
#[derive(Default)]
pub struct Plans {
    plans: BTreeMap<String, Option<Arc<Structure>>>,
    /// Other packages' records, by slug, read as they're asked for.
    pub(crate) others: BTreeMap<String, Records>,
    /// The professions that gather from nodes, read as they're asked for.
    pub(crate) professions: Option<Arc<Vec<crate::gathering::NodeProfession>>>,
}

/// `v` to a millionth of a foot, as the old editor kept moved anchors.
fn fine(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

/// `v` on the structure grid.
pub fn on_grid(v: f64) -> f64 {
    (v / GRID_FT).round() * GRID_FT
}

impl Editing {
    /// The structures standing in the Land, by id.
    pub fn structures(&self) -> Vec<StructurePlacement> {
        self.package.lands[&self.land]
            .records
            .of(KIND)
            .filter_map(|(_, r)| serde_json::from_value(Value::Object(r.clone())).ok())
            .collect()
    }

    /// The structure standing with id `id`, if any.
    pub fn structure_placement(&self, id: &str) -> Option<StructurePlacement> {
        let r = self.package.lands[&self.land].records.get(KIND, id)?;
        serde_json::from_value(Value::Object(r.clone())).ok()
    }

    /// The plan of structure `id`, as the package names it: its own by a bare id, another's by
    /// `<package>:<id>`, that one's read among the packages the biomes were read with.
    pub fn plan(&mut self, id: &str) -> Result<Arc<Structure>, String> {
        if let Some(found) = self.plans.plans.get(id) {
            return found.clone().ok_or_else(|| format!("there's no structure {id}"));
        }
        let slug = self.slug().to_string();
        let (from, own) = wanderdelve_source::names::split(&slug, id);
        let (from, own) = (from.to_string(), own.to_string());
        let set = self.surface.as_ref().and_then(|s| s.set.as_ref());
        let record = if from == slug {
            self.package.records.get("structures", &own).cloned()
        } else {
            let Some(member) = set.and_then(|set| set.get(&from)) else {
                return Err(format!(
                    "{id} is in package {from}, which isn't among the packages read"
                ));
            };
            if !self.plans.others.contains_key(&from) {
                let records = Records::read(&member.folder, "records").map_err(|e| format!("{from}: {e}"))?;
                self.plans.others.insert(from.clone(), records);
            }
            self.plans.others[&from].get("structures", &own).cloned()
        };
        let looks = set.map(|set| StructureLooks::of(set, &slug));
        let plan = record
            .and_then(|r| serde_json::from_value::<Structure>(Value::Object(r)).ok())
            .map(|mut s| {
                if from != slug {
                    // Another package names its own looks bare.
                    if let Some(h) = &mut s.hull
                        && !h.shape.contains(':')
                    {
                        h.shape = wanderdelve_source::names::qualify(&from, &h.shape);
                    }
                    for o in s.floors.iter_mut().flat_map(|f| &mut f.objects) {
                        o.kind = wanderdelve_source::names::qualify(&from, &o.kind);
                    }
                    if !s.revision_of.is_empty() {
                        s.revision_of = wanderdelve_source::names::qualify(&from, &s.revision_of);
                    }
                }
                s.wear(looks);
                Arc::new(s)
            });
        self.plans.plans.insert(id.to_string(), plan.clone());
        plan.ok_or_else(|| format!("there's no structure {id}"))
    }

    /// The height structure `s`'s anchor stands at over (x, z): the ground there, or a ship's
    /// waterline on the water over it, or else its keel on the ground. None off the ground.
    pub fn structure_ground(&self, s: &Structure, x: f64, z: f64) -> Option<f64> {
        let ground = self.terrain.height_at(x, z)?;
        let Some(hull) = s.hull.as_ref().filter(|_| s.kind == "ship") else {
            return Some(quarter(ground));
        };
        Some(quarter(match self.terrain.water_at(x, z) {
            Some(water) if water > ground => water,
            _ => ground - hull_keel(hull),
        }))
    }

    /// Places structure `structure` with its anchor at `at`, [x, z] on the ground there (or a
    /// ship on the water) or [x, y, z], turned `turn` degrees. Refused where it would overlap
    /// another. Gives it as placed.
    pub fn place_structure(
        &mut self,
        structure: &str,
        at: &[f64],
        turn: f64,
    ) -> Result<StructurePlacement, String> {
        let plan = self.plan(structure)?;
        let (x, z) = match at {
            [x, z] | [x, _, z] => (*x, *z),
            _ => return Err("at is [x, z] or [x, y, z]".to_string()),
        };
        if !turn.is_finite() || !x.is_finite() || !z.is_finite() {
            return Err("at and turn are numbers".to_string());
        }
        let y = match at {
            [_, y, _] => *y,
            _ => self
                .structure_ground(&plan, x, z)
                .ok_or_else(|| format!("there's no ground at {x},{z} to stand {structure} on"))?,
        };
        let mut taken: BTreeSet<String> = self.structures().into_iter().map(|p| p.id).collect();
        let p = StructurePlacement {
            id: new_id(structure, [x, y, z], &mut taken),
            structure: structure.to_string(),
            at: [x, y, z],
            turn: turn.rem_euclid(360.0),
            template: None,
        };
        self.stand(vec![p.clone()], &[])?;
        Ok(p)
    }

    /// Moves the structures with ids `ids` by `by`, [dx, dz] or [dx, dy, dz], turning them `turn`
    /// degrees together about `about`, [x, z], or the middle of their anchors. Refused where one
    /// would overlap another. Gives them as moved.
    pub fn move_structures(
        &mut self,
        ids: &[String],
        by: &[f64],
        turn: f64,
        about: Option<[f64; 2]>,
    ) -> Result<Vec<StructurePlacement>, String> {
        let picked = self.picked_structures(ids)?;
        let [dx, dy, dz] = match by {
            [dx, dz] => [*dx, 0.0, *dz],
            [dx, dy, dz] => [*dx, *dy, *dz],
            _ => return Err("by is [dx, dz] or [dx, dy, dz]".to_string()),
        };
        let n = picked.len() as f64;
        let [cx, cz] = about.unwrap_or([
            picked.iter().map(|p| p.at[0]).sum::<f64>() / n,
            picked.iter().map(|p| p.at[2]).sum::<f64>() / n,
        ]);
        let (c, s) = (turn.to_radians().cos(), turn.to_radians().sin());
        let moved: Vec<StructurePlacement> = picked
            .into_iter()
            .map(|mut p| {
                // As the ground turns a structure's own points: x cos - z sin, x sin + z cos.
                let (ox, oz) = (p.at[0] - cx, p.at[2] - cz);
                p.at = [
                    fine(cx + ox * c - oz * s + dx),
                    fine(p.at[1] + dy),
                    fine(cz + ox * s + oz * c + dz),
                ];
                p.turn = fine((p.turn + turn).rem_euclid(360.0));
                p
            })
            .collect();
        self.stand(moved.clone(), &[])?;
        Ok(moved)
    }

    /// Puts the structures with ids `ids` on the latest version of their structures, each where it
    /// stood by its version's shift. Those already on the latest stay. Refused where one would
    /// then overlap another. Gives those it upgraded.
    pub fn upgrade_structures(&mut self, ids: &[String]) -> Result<Vec<StructurePlacement>, String> {
        let mut out = Vec::new();
        for mut p in self.picked_structures(ids)? {
            let plan = self.plan(&p.structure)?;
            if plan.revision_of.is_empty() {
                continue;
            }
            let latest = own_name(self.slug(), &plan.revision_of);
            self.plan(&latest)?;
            let shift = plan.shift.unwrap_or([0.0; 3]);
            p.at = crate::template_parts::upgraded_place(p.at, p.turn, shift);
            p.structure = latest;
            out.push(p);
        }
        self.stand(out.clone(), &[])?;
        Ok(out)
    }

    /// Takes away the structures with ids `ids`.
    pub fn remove_structures(&mut self, ids: &[String]) -> Result<(), String> {
        let gone = self.picked_structures(ids)?;
        self.stand(Vec::new(), &gone)
    }

    /// The structures whose floors cover (x, z), the latest placed first.
    pub fn structures_at(&mut self, x: f64, z: f64) -> Vec<StructurePlacement> {
        let mut out = Vec::new();
        for p in self.structures() {
            if self.cover_of(&p).is_some_and(|c| c.contains(x, z)) {
                out.push(p);
            }
        }
        out.reverse();
        out
    }

    /// The structures whose anchors are within `radius` ft of (x, z), nearest first.
    pub fn structures_near(&self, at: [f64; 2], radius: f64) -> Vec<StructurePlacement> {
        let mut near: Vec<(f64, StructurePlacement)> = self
            .structures()
            .into_iter()
            .map(|p| ((p.at[0] - at[0]).hypot(p.at[2] - at[1]), p))
            .filter(|(d, _)| *d <= radius)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.id.cmp(&b.1.id)));
        near.into_iter().map(|(_, p)| p).collect()
    }

    /// The objects placed poking into structure placement `p`'s walls, floors or roofs, as the
    /// old editor drew red: each looked at round its footprint's reach, less INSET_FT, every
    /// STEP_FT round and LEVEL_FT up. Objects the packages haven't got are left out.
    pub fn objects_inside(&mut self, p: &StructurePlacement) -> Result<Vec<Placement>, String> {
        let plan = self.plan(&p.structure)?;
        let placed = place(Arc::new(prepare(&plan)), p.at, p.turn);
        let Some((_, far)) = placed.sphere() else {
            return Ok(Vec::new());
        };
        let Ok(objects) = self.objects() else {
            return Ok(Vec::new());
        };
        let slug = self.slug().to_string();
        let mut out = Vec::new();
        for o in self.objects_near([p.at[0], p.at[2]], far + 32.0) {
            let (s, id) = wanderdelve_source::names::split(&slug, &o.kind);
            let kind = format!("{s}:{id}");
            let Some(reach) = objects.reach(&kind, o.scale) else {
                continue;
            };
            let height = objects.height(&kind) * o.scale;
            let Some(foot) = o
                .y()
                .or_else(|| self.terrain.height_at(o.x(), o.z()).map(|g| g + o.lift))
            else {
                continue;
            };
            if height <= 0.0 {
                continue;
            }
            let inset = INSET_FT.min(height / 2.0);
            let r = reach - INSET_FT;
            let spots: Vec<[f64; 2]> = if r <= 0.0 {
                vec![[o.x(), o.z()]]
            } else {
                let n = 4.max((std::f64::consts::TAU * r / STEP_FT).ceil() as usize);
                (0..n)
                    .map(|k| {
                        let a = std::f64::consts::TAU * k as f64 / n as f64;
                        [o.x() + r * a.cos(), o.z() + r * a.sin()]
                    })
                    .collect()
            };
            let levels = 1.max(((height - inset * 2.0) / LEVEL_FT).ceil() as usize);
            let pokes = (0..=levels).any(|l| {
                let y = foot + inset + (height - inset * 2.0) * l as f64 / levels as f64;
                spots.iter().any(|&[x, z]| placed.solid_at([x, y, z], false))
            });
            if pokes {
                out.push(o);
            }
        }
        Ok(out)
    }

    /// The ground structure placement `p` covers, None for one whose structure can't be read or
    /// has no floors.
    pub(crate) fn cover_of(&mut self, p: &StructurePlacement) -> Option<StructureCover> {
        let plan = self.plan(&p.structure).ok()?;
        structure_cover(&plan, p.at, p.turn)
    }

    /// The structures with ids `ids`, as they stand; refused for one that isn't there or for none.
    fn picked_structures(&self, ids: &[String]) -> Result<Vec<StructurePlacement>, String> {
        if ids.is_empty() {
            return Err("pick a structure".to_string());
        }
        ids.iter()
            .map(|id| {
                self.structure_placement(id)
                    .ok_or_else(|| format!("there's no structure placed with id {id}"))
            })
            .collect()
    }

    /// Stands `now` in the Land, in place of any with their ids, and takes `gone` away, in the
    /// stroke: refused, changing nothing, where one of `now` would overlap another standing.
    fn stand(&mut self, now: Vec<StructurePlacement>, gone: &[StructurePlacement]) -> Result<(), String> {
        self.clash(&now, gone)?;
        self.put_rows(KIND, &now, gone)
    }

    /// Why structures `now` can't stand, in place of any with their ids, with `gone` taken away:
    /// one would overlap another standing, or one of the others, or its structure can't be read.
    /// The editor asks it of a ghost before it's placed.
    pub fn clash(&mut self, now: &[StructurePlacement], gone: &[StructurePlacement]) -> Result<(), String> {
        let leaving: BTreeSet<&str> = now.iter().chain(gone).map(|p| p.id.as_str()).collect();
        let standing: Vec<StructurePlacement> = self
            .structures()
            .into_iter()
            .filter(|p| !leaving.contains(p.id.as_str()))
            .collect();
        let mut covers = Vec::new();
        for p in now {
            self.plan(&p.structure)?;
            covers.push(self.cover_of(p));
        }
        for (n, a) in now.iter().enumerate() {
            let Some(ca) = &covers[n] else { continue };
            for (b, cb) in standing
                .iter()
                .map(|b| (b, self.cover_of(b)))
                .chain(now[n + 1..].iter().zip(covers[n + 1..].iter().cloned()))
            {
                if let Some(cb) = cb
                    && structure_overlap(ca, &cb) > OVERLAP_SQFT
                {
                    return Err(format!(
                        "{} ({}) would overlap {} ({})",
                        a.id, a.structure, b.id, b.structure
                    ));
                }
            }
        }
        Ok(())
    }

    /// Sets the Land's records of kind `kind` to `now`, in place of any with their ids, and takes
    /// `gone` away, in the stroke, showing the structures as they then stand.
    pub(crate) fn put_rows<T: Serialize + Identified>(
        &mut self,
        kind: &str,
        now: &[T],
        gone: &[T],
    ) -> Result<(), String> {
        let rows: Vec<(String, Option<Map<String, Value>>)> = gone
            .iter()
            .map(|p| (p.id().to_string(), None))
            .chain(now.iter().map(|p| {
                let Ok(Value::Object(r)) = serde_json::to_value(p) else {
                    unreachable!("a record is an object")
                };
                (p.id().to_string(), Some(r))
            }))
            .collect();
        let stroke = self.stroke.get_or_insert_with(Default::default);
        let records = &mut self
            .package
            .lands
            .get_mut(&self.land)
            .expect("the Land being edited")
            .records;
        for (id, row) in rows {
            stroke
                .set_row(records, kind, &id, row)
                .map_err(|e| e.to_string())?;
        }
        self.rows_changed = true;
        self.show_structures();
        self.show_slabs();
        self.show_roads();
        Ok(())
    }

    /// Sets the Land's record `id` of kind `kind` to `row`, or takes it away, in the stroke. For
    /// records nothing draws from.
    pub(crate) fn put_row(
        &mut self,
        kind: &str,
        id: &str,
        row: Option<Map<String, Value>>,
    ) -> Result<(), String> {
        let land = self.package.lands.get_mut(&self.land);
        let records = &mut land.expect("the Land being edited").records;
        self.stroke
            .get_or_insert_with(Default::default)
            .set_row(records, kind, id, row)
            .map_err(|e| e.to_string())?;
        self.rows_changed = true;
        Ok(())
    }

    /// Hands the structures placed, with their plans, to whatever draws the ground, which draws
    /// those that changed again. One whose structure can't be read is left out.
    pub fn show_structures(&mut self) {
        let mut out = Vec::new();
        for p in self.structures() {
            let Ok(plan) = self.plan(&p.structure) else {
                continue;
            };
            let tiles = place(Arc::new(prepare(&plan)), p.at, p.turn).tiles();
            let drawn = wanderdelve_ground::Placement {
                id: p.id,
                structure: p.structure,
                at: p.at,
                turn: p.turn,
                tiles,
            };
            out.push((drawn, plan));
        }
        self.terrain.set_structures(out);
    }
}

/// `v` in quarter feet.
fn quarter(v: f64) -> f64 {
    (v * 4.0).round() / 4.0
}

/// Structure `id` as package `slug` names it: bare for its own.
fn own_name(slug: &str, id: &str) -> String {
    match id.split_once(':') {
        Some((s, own)) if s == slug => own.to_string(),
        _ => id.to_string(),
    }
}

/// A new id for a structure placed at `at`, eight letters and digits from where it stands so it's
/// the same each time, none of those `taken`, which it joins.
pub(crate) fn new_id(structure: &str, at: [f64; 3], taken: &mut BTreeSet<String>) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in format!("{structure}{at:?}").bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    loop {
        let mut v = h;
        let id: String = (0..8)
            .map(|_| {
                let d = DIGITS[(v % 36) as usize] as char;
                v /= 36;
                d
            })
            .collect();
        if taken.insert(id.clone()) {
            return id;
        }
        h = h.wrapping_mul(0x0100_0000_01b3).wrapping_add(1);
    }
}

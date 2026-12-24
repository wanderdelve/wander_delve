//! Templates: groups of slabs, objects and structures saved together to place again, as the old
//! browser editor had them (`client/src/world/templates.js`, and `placeTemplate` in
//! `client/src/model/placedOps.js`). A package keeps each as an asset, `assets/templates/<id>.json`
//! naming its `<id>.structure.json`. Everything in one is in feet from its anchor, a corner of the
//! 8 ft cell grid at the height it stands on. Stamping one copies its slabs and objects in and
//! places its structures by reference, all or none. Copying and pasting a selection go the same
//! way, through a template that's never saved.

use std::collections::BTreeSet;
use wanderdelve_ground::convex_hull;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use wanderdelve_ground::Slab;
use wanderdelve_source::assets::Asset;
use wanderdelve_source::placements::Placement;

use crate::Editing;
use crate::building::{StructurePlacement, new_id};
use crate::outlines::bounds;

/// The asset kind templates are.
pub const KIND: &str = "templates";
/// The Land records slabs are.
pub const SLABS: &str = "slabs";
/// The grid a template's anchor keeps to, ft.
pub use wanderdelve_ground::CELL_FT;
/// How many slabs, objects and structures a template holds at most.
pub const MOST_PARTS: usize = 1024;
/// How far from its anchor a template reaches, in cells.
pub const REACH_CELLS: i64 = 128;
/// How many of a template's cells are read for the height it stands at.
const MOST_CELLS: usize = 400;

/// A template, as its file holds it.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Template {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    /// Slabs as a Land holds them, without ids, their `at` from the anchor.
    #[serde(default)]
    pub slabs: Vec<Map<String, Value>>,
    #[serde(default)]
    pub objects: Vec<TemplateObject>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub structures: Vec<TemplateStructure>,
    /// The ground under it, when saved with it: [i, j, height], cell (i, j) from the anchor, its
    /// height up from the anchor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground: Option<Vec<(i64, i64, f64)>>,
}

/// An object in a template.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct TemplateObject {
    /// Its kind: another package's, `<package>:<id>`, or by bare id the package's own.
    #[serde(rename = "type")]
    pub kind: String,
    /// [x, z] ft from the anchor.
    pub at: [f64; 2],
    /// Feet up from the anchor; without it, it stands on the ground.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
    /// Radians it's turned about the vertical.
    #[serde(default)]
    pub yaw: f64,
    /// Radians it leans forward about its own side-to-side axis, after its spin, before its yaw.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub tilt: f64,
    /// Radians about its own upright axis, as built.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub spin: f64,
    #[serde(default = "one")]
    pub scale: f64,
    /// How many segments of a repeating kind it has.
    #[serde(default = "one_segment", skip_serializing_if = "is_one_segment")]
    pub segments: u16,
    /// For a ladder, where it puts you at each end, in place of its kind's spots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spots: Option<wanderdelve_source::placements::Spots>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colors: Option<Vec<Option<String>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texts: Option<Map<String, Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<Map<String, Value>>,
}

fn one() -> f64 {
    1.0
}

fn one_segment() -> u16 {
    1
}

fn is_one_segment(v: &u16) -> bool {
    *v == 1
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// Radians as a placement's degrees, to a ten-thousandth.
fn degrees(radians: f64) -> f64 {
    (radians.to_degrees() * 1e4).round() / 1e4
}

/// A structure a template places.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct TemplateStructure {
    pub structure: String,
    /// [x, y, z] ft from the anchor, where the structure's anchor stands.
    pub at: [f64; 3],
    /// Degrees.
    #[serde(default)]
    pub turn: f64,
}

/// A template a package has, for the library.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct TemplateEntry {
    /// As the package being edited names it: its own bare, another's `<package>:<id>`.
    pub id: String,
    pub name: String,
    pub tags: Vec<String>,
    pub collection: Option<String>,
    /// The package it's in.
    pub package: String,
}

/// What stamping a template placed.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Stamped {
    /// Its anchor, [x, y, z] ft.
    pub at: [f64; 3],
    pub objects: Vec<Placement>,
    pub structures: Vec<StructurePlacement>,
    pub slabs: Vec<Map<String, Value>>,
}

/// `v` to a hundredth of a foot.
fn round(v: f64) -> f64 {
    (v * 100.0).round() / 100.0 + 0.0
}

impl Template {
    /// What's wrong with it, if anything.
    pub fn problem(&self) -> Option<String> {
        let parts = self.slabs.len() + self.objects.len() + self.structures.len();
        let reach = REACH_CELLS as f64 * CELL_FT;
        let far = |x: f64, z: f64| x.abs() > reach || z.abs() > reach;
        if self.name.trim().is_empty() {
            Some("a template needs a name".into())
        } else if parts == 0 {
            Some("a template needs slabs, objects or structures".into())
        } else if parts > MOST_PARTS {
            Some(format!("{parts} parts is more than a template's {MOST_PARTS}"))
        } else if self.objects.iter().any(|o| far(o.at[0], o.at[1]))
            || self.structures.iter().any(|s| far(s.at[0], s.at[2]))
            || self.slabs.iter().any(|s| far(num(s, 0), num(s, 2)))
        {
            Some(format!("a template reaches at most {reach} ft from its anchor"))
        } else {
            None
        }
    }

    /// Its parts' points across the ground, [x, z] from the anchor, turned `turn` and moved to
    /// `at`: the objects' places, the structures' anchors and the slabs' top corners.
    pub fn points(&self, at: [f64; 3], turn: f64) -> Vec<[f64; 2]> {
        let there = turner(at, turn);
        let mut out: Vec<[f64; 2]> = self.objects.iter().map(|o| there(o.at)).collect();
        out.extend(self.structures.iter().map(|s| there([s.at[0], s.at[2]])));
        for slab in self.slabs.iter().filter_map(|s| placed_slab(s, at, turn)) {
            let Ok(read) = Slab::read(Value::Object(slab)) else {
                continue;
            };
            out.extend(read.face(&read.outline).into_iter().map(|p| [p[0], p[2]]));
        }
        for &(i, j, _) in self.ground.iter().flatten() {
            for (a, b) in [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)] {
                out.push(there([a as f64 * CELL_FT, b as f64 * CELL_FT]));
            }
        }
        out
    }
}

/// Number `k` of slab `s`'s `at`, or 0.
fn num(s: &Map<String, Value>, k: usize) -> f64 {
    s.get("at")
        .and_then(|a| a.get(k))
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
}

/// Where a point [u, v] from a template's anchor lands with the anchor at `at`, turned `turn`
/// degrees as a slab's yaw turns.
fn turner(at: [f64; 3], turn: f64) -> impl Fn([f64; 2]) -> [f64; 2] {
    let (c, s) = (turn.to_radians().cos(), turn.to_radians().sin());
    move |[u, v]| [at[0] + u * c + v * s, at[2] - u * s + v * c]
}

/// Template slab `s` placed with the anchor at `at`, turned `turn`, without an id; None for one
/// without a place and turn.
fn placed_slab(s: &Map<String, Value>, at: [f64; 3], turn: f64) -> Option<Map<String, Value>> {
    let a = s.get("at")?.as_array()?;
    let t = s.get("turn")?.as_array()?;
    let (ax, ay, az) = (a.first()?.as_f64()?, a.get(1)?.as_f64()?, a.get(2)?.as_f64()?);
    let [x, z] = turner(at, turn)([ax, az]);
    let mut out = s.clone();
    for gone in crate::slabs::DROPPED {
        out.remove(gone);
    }
    out.insert(
        "at".into(),
        serde_json::json!([round(x), round(ay + at[1]), round(z)]),
    );
    let t0 = t.first()?.as_f64()?;
    out.insert(
        "turn".into(),
        serde_json::json!([round(t0 + turn), t.get(1)?.clone(), t.get(2)?.clone()]),
    );
    Some(out)
}

/// The 8 ft cells [ci, cj] a convex polygon overlaps by more than touching. One of one or two
/// points overlaps the cells it's on.
pub fn hull_cells(hull: &[[f64; 2]]) -> Vec<(i64, i64)> {
    if hull.is_empty() {
        return Vec::new();
    }
    let [x0, z0, x1, z1] = bounds(hull);
    let (i0, i1) = ((x0 / CELL_FT).floor() as i64, (x1 / CELL_FT).ceil() as i64);
    let (j0, j1) = ((z0 / CELL_FT).floor() as i64, (z1 / CELL_FT).ceil() as i64);
    let flat = hull.len() < 3;
    let mut out = Vec::new();
    for cj in j0..j1.max(j0 + 1) {
        for ci in i0..i1.max(i0 + 1) {
            let corners = [(ci, cj), (ci + 1, cj), (ci + 1, cj + 1), (ci, cj + 1)]
                .map(|(i, j)| [i as f64 * CELL_FT, j as f64 * CELL_FT]);
            let on = if flat {
                hull.iter().all(|&[x, z]| {
                    x >= corners[0][0] && x <= corners[2][0] && z >= corners[0][1] && z <= corners[2][1]
                })
            } else {
                overlaps(hull, &corners)
            };
            if on {
                out.push((ci, cj));
            }
        }
    }
    out
}

/// Whether two convex polygons overlap by more than touching.
fn overlaps(a: &[[f64; 2]], b: &[[f64; 2]]) -> bool {
    for poly in [a, b] {
        for n in 0..poly.len() {
            let (p, q) = (poly[n], poly[(n + 1) % poly.len()]);
            let axis = [q[1] - p[1], p[0] - q[0]];
            let span = |list: &[[f64; 2]]| {
                list.iter()
                    .map(|&[x, z]| x * axis[0] + z * axis[1])
                    .fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
            };
            let ((alo, ahi), (blo, bhi)) = (span(a), span(b));
            if ahi <= blo + 1e-9 || bhi <= alo + 1e-9 {
                return false;
            }
        }
    }
    true
}

impl Editing {
    /// The templates the package and those it's read among have, by package, then collection and
    /// name.
    pub fn templates(&self) -> Result<Vec<TemplateEntry>, String> {
        let slug = self.slug().to_string();
        let entry = |package: &str, id: &str, meta: &Map<String, Value>| TemplateEntry {
            id: if package == slug {
                id.to_string()
            } else {
                format!("{package}:{id}")
            },
            name: meta.get("name").and_then(Value::as_str).unwrap_or(id).to_string(),
            tags: meta
                .get("tags")
                .and_then(Value::as_array)
                .map(|t| t.iter().filter_map(|t| t.as_str().map(str::to_string)).collect())
                .unwrap_or_default(),
            collection: meta.get("collection").and_then(Value::as_str).map(str::to_string),
            package: package.to_string(),
        };
        let mut out: Vec<TemplateEntry> = self
            .package
            .assets
            .of(KIND)
            .map(|(id, a)| entry(&slug, id, &a.meta))
            .collect();
        let set = self.surface.as_ref().and_then(|s| s.set.as_ref());
        for member in set.into_iter().flat_map(|s| s.members()) {
            if member.slug() == slug {
                continue;
            }
            let listed = wanderdelve_source::assets::list(&member.folder, KIND).map_err(|e| e.to_string())?;
            out.extend(listed.iter().map(|l| entry(member.slug(), &l.id, &l.meta)));
        }
        out.sort_by(|a, b| {
            (&a.package, &a.collection, &a.name, &a.id).cmp(&(&b.package, &b.collection, &b.name, &b.id))
        });
        Ok(out)
    }

    /// Template `id`, as the package names it, with what another package's names bare named as
    /// `<package>:<id>`.
    pub fn template(&self, id: &str) -> Result<Template, String> {
        let slug = self.slug().to_string();
        let (from, own) = wanderdelve_source::names::split(&slug, id);
        let bytes = if from == slug {
            self.package.assets.get(KIND, own).map(|a| a.bytes.clone())
        } else {
            let set = self.surface.as_ref().and_then(|s| s.set.as_ref());
            let member = set
                .and_then(|s| s.get(from))
                .ok_or_else(|| format!("{id} is in package {from}, which isn't among the packages read"))?;
            wanderdelve_source::assets::read_one(&member.folder, KIND, own)
                .map_err(|e| e.to_string())?
                .map(|a| a.bytes)
        };
        let bytes = bytes.ok_or_else(|| format!("there's no template {id}"))?;
        let mut t: Template = serde_json::from_slice(&bytes).map_err(|e| format!("template {id}: {e}"))?;
        t.id = id.to_string();
        if from != slug {
            let qualify = |n: &mut String| *n = wanderdelve_source::names::qualify(from, n);
            t.objects.iter_mut().for_each(|o| qualify(&mut o.kind));
            t.structures.iter_mut().for_each(|s| qualify(&mut s.structure));
        }
        Ok(t)
    }

    /// The height template `t`'s anchor stands at on the ground at (x, z), turned `turn`: where
    /// it holds a ship, as that ship stands, so a furnished ship floats or sits on its keel; else
    /// the ground's mean under it. None off the ground.
    pub fn template_ground(&mut self, t: &Template, x: f64, z: f64, turn: f64) -> Option<f64> {
        let there = turner([x, 0.0, z], turn);
        for s in &t.structures {
            let Ok(plan) = self.plan(&s.structure) else {
                continue;
            };
            if plan.kind == "ship" && plan.hull.is_some() {
                let [sx, sz] = there([s.at[0], s.at[2]]);
                return self.structure_ground(&plan, sx, sz).map(|y| y - s.at[1]);
            }
        }
        let cells = hull_cells(&convex_hull(&t.points([x, 0.0, z], turn)));
        self.mean_ground(&cells).or_else(|| self.terrain.height_at(x, z))
    }

    /// The ground's mean height over the middles of `cells`, every one or, of many, some spread
    /// through them; None where none are on the ground.
    fn mean_ground(&self, cells: &[(i64, i64)]) -> Option<f64> {
        let every = cells.len().div_ceil(MOST_CELLS).max(1);
        let heights: Vec<f64> = cells
            .iter()
            .step_by(every)
            .filter_map(|&(i, j)| {
                self.terrain
                    .height_at((i as f64 + 0.5) * CELL_FT, (j as f64 + 0.5) * CELL_FT)
            })
            .collect();
        (!heights.is_empty()).then(|| heights.iter().sum::<f64>() / heights.len() as f64)
    }

    /// Stamps template `id` with its anchor at `at`, [x, z] on the ground's mean under it (or a
    /// ship's on the water) or [x, y, z], turned `turn` degrees: its slabs and objects copied in,
    /// its structures placed, all or none.
    pub fn stamp_template(&mut self, id: &str, at: &[f64], turn: f64) -> Result<Stamped, String> {
        let t = self.template(id)?;
        self.stamp(&t, at, turn)
    }

    /// Stamps template `t` as stamp_template does: one saved, or a selection copied to paste.
    pub fn stamp(&mut self, t: &Template, at: &[f64], turn: f64) -> Result<Stamped, String> {
        let laid = self.preview(t, at, turn)?;
        self.clash(&laid.structures, &[])?;
        for p in &laid.objects {
            if p.y().is_none() && self.terrain.height_at(p.x(), p.z()).is_none() {
                return Err(format!(
                    "there's no ground at {},{} to stand {} on",
                    p.x(),
                    p.z(),
                    p.kind
                ));
            }
        }
        let Stamped {
            at: anchor,
            objects,
            structures,
            slabs,
        } = laid;
        let objects = if objects.is_empty() {
            Vec::new()
        } else {
            self.place_objects(objects)?
        };
        self.put_rows(SLABS, &slabs, &[])?;
        self.put_rows(crate::building::KIND, &structures, &[])?;
        Ok(Stamped {
            at: anchor,
            objects,
            structures,
            slabs,
        })
    }

    /// Where template `t`'s slabs, objects and structures would go stamped as `stamp` does, for a
    /// ghost, changing nothing. It doesn't ask whether they'd overlap what's there.
    pub fn preview(&mut self, t: &Template, at: &[f64], turn: f64) -> Result<Stamped, String> {
        if let Some(problem) = t.problem() {
            return Err(problem);
        }
        let (x, z) = match at {
            [x, z] | [x, _, z] => (*x, *z),
            _ => return Err("at is [x, z] or [x, y, z]".into()),
        };
        let y = match at {
            [_, y, _] => *y,
            _ => self
                .template_ground(t, x, z, turn)
                .ok_or_else(|| format!("there's no ground at {x},{z} to stand {} on", t.name))?,
        };
        let anchor = [x, y, z];
        let there = turner(anchor, turn);
        let from = (!t.id.is_empty()).then(|| t.id.clone());
        let indoors = self.dungeon().is_some();
        // Its structures turn x toward z, the other way from its objects and slabs.
        let mut taken: BTreeSet<String> = self.structures().into_iter().map(|p| p.id).collect();
        let structures: Vec<StructurePlacement> = t
            .structures
            .iter()
            .map(|s| {
                let [sx, sz] = there([s.at[0], s.at[2]]);
                let at = [round(sx), round(s.at[1] + y), round(sz)];
                StructurePlacement {
                    id: new_id(&s.structure, at, &mut taken),
                    structure: s.structure.clone(),
                    at,
                    turn: round((s.turn - turn).rem_euclid(360.0)),
                    template: from.clone(),
                }
            })
            .collect();
        let objects: Vec<Placement> = t
            .objects
            .iter()
            .map(|o| {
                let [ox, oz] = there(o.at);
                let mut p = Placement::new(&o.kind, round(ox), round(oz));
                // A dungeon has no ground for those on it, so they go at the anchor's height.
                if let Some(up) = o.y.or(indoors.then_some(0.0)) {
                    p.at = vec![p.x(), round(up + y), p.z()];
                }
                p.turn = (o.yaw + turn.to_radians()).to_degrees();
                p.tilt = degrees(o.tilt);
                p.spin = degrees(o.spin).rem_euclid(360.0);
                p.scale = o.scale;
                p.segments = o.segments.max(1);
                p.spots = o.spots;
                let mut settings = Map::new();
                if let Some(c) = &o.colors {
                    settings.insert("colors".into(), serde_json::to_value(c).expect("colors"));
                }
                if let Some(texts) = &o.texts {
                    settings.insert("texts".into(), Value::Object(texts.clone()));
                }
                if let Some(light) = &o.light {
                    settings.insert("light".into(), Value::Object(light.clone()));
                }
                if let Some(id) = &from {
                    settings.insert("template".into(), Value::String(id.clone()));
                }
                p.settings = (!settings.is_empty()).then_some(settings);
                p
            })
            .collect();
        let mut slab_ids: BTreeSet<String> = self.package.lands[&self.land]
            .records
            .of(SLABS)
            .map(|(id, _)| id.to_string())
            .collect();
        let mut slabs = Vec::new();
        for (n, s) in t.slabs.iter().enumerate() {
            let mut slab =
                placed_slab(s, anchor, turn).ok_or_else(|| format!("slab {n} has no at and turn"))?;
            Slab::read(Value::Object(slab.clone())).map_err(|e| format!("slab {n}: {e}"))?;
            let at = [num(&slab, 0), num(&slab, 1), num(&slab, 2)];
            slab.insert("id".into(), Value::String(new_id("slab", at, &mut slab_ids)));
            if let Some(id) = &from {
                slab.insert("template".into(), Value::String(id.clone()));
            }
            slabs.push(slab);
        }
        Ok(Stamped {
            at: anchor,
            objects,
            structures,
            slabs,
        })
    }

    /// A template of what's picked, named `name`: `objects` as they stand, and the structures and
    /// slabs with ids `structures` and `slabs`. Its anchor is the cell corner nearest their middle,
    /// at the ground's mean height over the cells under them; `with_ground` keeps those cells'
    /// heights. Saves nothing: save_template saves one, and pasting stamps one.
    pub fn capture_template(
        &mut self,
        name: &str,
        objects: &[Placement],
        structures: &[String],
        slabs: &[String],
        with_ground: bool,
    ) -> Result<Template, String> {
        let structures: Vec<StructurePlacement> = structures
            .iter()
            .map(|id| {
                self.structure_placement(id)
                    .ok_or_else(|| format!("there's no structure placed with id {id}"))
            })
            .collect::<Result<_, _>>()?;
        let records = &self.package.lands[&self.land].records;
        let slabs: Vec<Map<String, Value>> = slabs
            .iter()
            .map(|id| {
                records
                    .get(SLABS, id)
                    .cloned()
                    .ok_or_else(|| format!("there's no slab with id {id}"))
            })
            .collect::<Result<_, _>>()?;
        let mut points: Vec<[f64; 2]> = objects.iter().map(|p| [p.x(), p.z()]).collect();
        points.extend(structures.iter().map(|s| [s.at[0], s.at[2]]));
        for s in &slabs {
            if let Ok(read) = Slab::read(Value::Object(s.clone())) {
                points.extend(read.face(&read.outline).into_iter().map(|p| [p[0], p[2]]));
            }
        }
        if points.is_empty() {
            return Err("pick something to make a template of".into());
        }
        let [x0, z0, x1, z1] = bounds(&points);
        let (ai, aj) = (
            ((x0 + x1) / 2.0 / CELL_FT).round() as i64,
            ((z0 + z1) / 2.0 / CELL_FT).round() as i64,
        );
        let cells = hull_cells(&convex_hull(&points));
        let (ax, az) = (ai as f64 * CELL_FT, aj as f64 * CELL_FT);
        let base = self
            .mean_ground(&cells)
            .or_else(|| self.terrain.height_at(ax, az))
            .unwrap_or(0.0);
        let base = (base * 1e4).round() / 1e4;
        let (known, slug) = (self.objects().unwrap_or_default(), self.slug().to_string());
        let mut out_objects = Vec::new();
        for p in objects {
            // One on the ground with no lift goes on the ground wherever it's stamped.
            let stand = known.stand(&self.terrain, &slug, p);
            let kept = stand.filter(|_| p.y().is_some() || p.lift != 0.0);
            let y = kept.map(|s| round(s.foot - base));
            let setting = |key: &str| p.settings.as_ref().and_then(|s| s.get(key)).cloned();
            out_objects.push(TemplateObject {
                kind: p.kind.clone(),
                at: [round(p.x() - ax), round(p.z() - az)],
                y,
                yaw: p.turn.to_radians(),
                tilt: p.tilt.to_radians(),
                spin: p.spin.to_radians(),
                scale: p.scale,
                segments: p.segments,
                spots: p.spots,
                colors: setting("colors").and_then(|c| serde_json::from_value(c).ok()),
                texts: setting("texts").and_then(|t| t.as_object().cloned()),
                light: setting("light").and_then(|l| l.as_object().cloned()),
            });
        }
        let out_slabs = slabs
            .into_iter()
            .map(|mut s| {
                s.remove("id");
                s.remove("template");
                let at = [num(&s, 0) - ax, num(&s, 1) - base, num(&s, 2) - az];
                s.insert("at".into(), serde_json::json!(at.map(round)));
                s
            })
            .collect();
        let ground = with_ground.then(|| {
            cells
                .iter()
                .filter_map(|&(ci, cj)| {
                    let h = self
                        .terrain
                        .height_at((ci as f64 + 0.5) * CELL_FT, (cj as f64 + 0.5) * CELL_FT)?;
                    Some((ci - ai, cj - aj, round(h - base)))
                })
                .collect()
        });
        let t = Template {
            name: name.trim().to_string(),
            objects: out_objects,
            structures: structures
                .iter()
                .map(|s| TemplateStructure {
                    structure: s.structure.clone(),
                    at: [round(s.at[0] - ax), round(s.at[1] - base), round(s.at[2] - az)],
                    turn: s.turn,
                })
                .collect(),
            slabs: out_slabs,
            ground,
            ..Template::default()
        };
        match t.problem() {
            Some(problem) => Err(problem),
            None => Ok(t),
        }
    }

    /// Saves template `t` among the package's own, with a new id or, with `replacing`, in place of
    /// that one of its own; written to the package's folder at once, outside undo. Gives its id.
    pub fn save_template(&mut self, mut t: Template, replacing: Option<&str>) -> Result<String, String> {
        if let Some(problem) = t.problem() {
            return Err(problem);
        }
        let id = match replacing {
            Some(id) if self.package.assets.get(KIND, id).is_some() => id.to_string(),
            Some(id) => return Err(format!("the package has no template {id} of its own to replace")),
            None => {
                let mut taken: BTreeSet<String> = self
                    .package
                    .assets
                    .of(KIND)
                    .map(|(id, _)| id.to_string())
                    .collect();
                new_id(&t.name, [0.0; 3], &mut taken)
            }
        };
        t.id = id.clone();
        let mut meta = Map::new();
        meta.insert("name".into(), Value::String(t.name.clone()));
        if !t.tags.is_empty() {
            meta.insert("tags".into(), serde_json::to_value(&t.tags).expect("tags"));
        }
        if let Some(c) = &t.collection {
            meta.insert("collection".into(), Value::String(c.clone()));
        }
        let mut bytes = serde_json::to_vec_pretty(&t).map_err(|e| e.to_string())?;
        bytes.push(b'\n');
        let asset = Asset {
            meta,
            file: format!("{id}.structure.json"),
            bytes,
            written: None,
        };
        self.package
            .assets
            .insert(KIND, &id, asset)
            .map_err(|e| e.to_string())?;
        let folder = wanderdelve_source::files::Folder::open(&self.folder).map_err(|e| e.to_string())?;
        self.package.assets.write(&folder).map_err(|e| e.to_string())?;
        Ok(id)
    }
}

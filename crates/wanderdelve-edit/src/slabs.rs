//! Slabs by hand, as the old browser editor's slab tool made them (`client/src/create/slabTool.js`):
//! drawing floors, polygons, ramps and stairs from slab_shapes, moving, changing and taking slabs
//! away, each a change to the Land's slabs records in the stroke. Walls, roofs, holes and hulls
//! are structures' work. Slabs that can't be made are refused, saying why, and nothing changes.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use wanderdelve_ground::Slab;

use crate::Editing;
use crate::building::{Identified, new_id};
use crate::slab_shapes::{
    SlabShape, Stuff, polygon_pieces, ramp_slab, rectangle_pieces, stair_slab, turn_point,
};
use crate::templates::SLABS;

/// What slabs no longer have, which the editor leaves out of any it changes: walls' doorways and
/// boats' hulls are structures' now.
pub const DROPPED: [&str; 2] = ["holes", "hull"];

impl Identified for SlabShape {
    fn id(&self) -> &str {
        self.rest.get("id").and_then(Value::as_str).unwrap_or_default()
    }
}

/// Something to draw in slabs, with points in continent feet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "lowercase")]
pub enum Draw {
    /// A level floor from corner `a` to the opposite `b`, its sides square to `yaw`, its top a
    /// thickness over a's level, cut into pieces as it needs.
    Floor { a: [f64; 3], b: [f64; 3], yaw: f64 },
    /// A level floor over `points`, [x, z] in order round it, its top at `top`.
    Polygon { points: Vec<[f64; 2]>, top: f64 },
    /// A ramp: its bottom edge a to b, its top edge c to d.
    Ramp {
        a: [f64; 3],
        b: [f64; 3],
        c: [f64; 3],
        d: [f64; 3],
    },
    /// A flight of stairs, its bottom edge a to b, rising `rise` over `run` to its right.
    Stairs {
        a: [f64; 3],
        b: [f64; 3],
        run: f64,
        rise: f64,
        #[serde(default)]
        steps: Option<u32>,
        /// The risers' surface, null for none, or missing for the treads'.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        risers: Option<Value>,
    },
}

/// A change to slabs: any of these, each left as it is where it's None.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SlabChange {
    #[serde(default)]
    pub thickness: Option<f64>,
    #[serde(default)]
    pub surface: Option<Value>,
    /// Its whole turn, [yaw, pitch, roll].
    #[serde(default)]
    pub turn: Option<[f64; 3]>,
}

/// A slab's first problem, as "would ..." for a message.
fn would(problem: &str) -> String {
    let p = problem
        .replacen("has ", "have ", 1)
        .replacen("needs ", "need ", 1)
        .replacen("reaches ", "reach ", 1)
        .replacen("is ", "be ", 1);
    format!("would {p}")
}

/// Why slab `s` can't be, as the game reads slabs too, or None.
fn problem(s: &SlabShape) -> Option<String> {
    if let Some(p) = s.problems().into_iter().next() {
        return Some(would(&p));
    }
    let value = serde_json::to_value(s).expect("a slab is JSON");
    Slab::read(value).err().map(|e| format!("can't be read: {e}"))
}

impl Editing {
    /// The Land's slabs, each with its id.
    pub fn slabs(&self) -> Vec<SlabShape> {
        self.package.lands[&self.land]
            .records
            .of(SLABS)
            .filter_map(|(id, r)| {
                let mut s: SlabShape = serde_json::from_value(Value::Object(r.clone())).ok()?;
                s.rest.insert("id".into(), Value::String(id.to_string()));
                for gone in DROPPED {
                    s.rest.remove(gone);
                }
                Some(s)
            })
            .collect()
    }

    /// The slab with id `id`.
    pub fn slab(&self, id: &str) -> Option<SlabShape> {
        self.slabs().into_iter().find(|s| s.id() == id)
    }

    /// The slabs over or under (x, z), highest first.
    pub fn slabs_at(&self, x: f64, z: f64) -> Vec<SlabShape> {
        let mut hit: Vec<(f64, SlabShape)> = self
            .slabs()
            .into_iter()
            .filter_map(|s| s.span_at(x, z).map(|[_, top]| (top, s)))
            .collect();
        hit.sort_by(|a, b| b.0.total_cmp(&a.0));
        hit.into_iter().map(|(_, s)| s).collect()
    }

    /// The slabs with a corner within `radius` ft of (x, z) across the ground, nearest first.
    pub fn slabs_near(&self, at: [f64; 2], radius: f64) -> Vec<SlabShape> {
        let mut near: Vec<(f64, SlabShape)> = self
            .slabs()
            .into_iter()
            .map(|s| {
                let d = s
                    .top()
                    .iter()
                    .map(|p| (p[0] - at[0]).hypot(p[2] - at[1]))
                    .fold(f64::MAX, f64::min);
                (d, s)
            })
            .filter(|(d, _)| *d <= radius)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.into_iter().map(|(_, s)| s).collect()
    }

    /// The slabs `draw` makes of `stuff`, changing nothing. Some may have problems, for showing
    /// red.
    pub fn draw_pieces(&self, draw: &Draw, stuff: &Stuff) -> Vec<SlabShape> {
        let one = |s: Option<SlabShape>| s.into_iter().collect::<Vec<_>>();
        match draw {
            Draw::Floor { a, b, yaw } => rectangle_pieces(*a, *b, *yaw, stuff),
            Draw::Polygon { points, top } => polygon_pieces(points, *top, stuff),
            Draw::Ramp { a, b, c, d } => one(ramp_slab(*a, *b, *c, *d, stuff)),
            Draw::Stairs {
                a,
                b,
                run,
                rise,
                steps,
                risers,
            } => one(stair_slab(*a, *b, *run, *rise, stuff, risers.clone(), *steps)),
        }
    }

    /// Draws `draw` in slabs of `stuff`, in the stroke. Refused, changing nothing, where one
    /// would be no good. Gives the slabs added.
    pub fn draw_slabs(&mut self, draw: &Draw, stuff: &Stuff) -> Result<Vec<SlabShape>, String> {
        let pieces = self.draw_pieces(draw, stuff);
        if pieces.is_empty() {
            return Err("that makes no slab: its corners are too close together or in a line".into());
        }
        self.add_slabs(pieces)
    }

    /// Adds `slabs`, each given a new id, in the stroke. Refused, changing nothing, where one
    /// would be no good. Gives them as added.
    pub fn add_slabs(&mut self, slabs: Vec<SlabShape>) -> Result<Vec<SlabShape>, String> {
        for (n, s) in slabs.iter().enumerate() {
            if let Some(p) = problem(s) {
                return Err(format!("slab {} {p}", n + 1));
            }
        }
        let mut taken: BTreeSet<String> = self.slabs().iter().map(|s| s.id().to_string()).collect();
        let added: Vec<SlabShape> = slabs
            .into_iter()
            .map(|mut s| {
                s.rest
                    .insert("id".into(), Value::String(new_id("slab", s.at, &mut taken)));
                s
            })
            .collect();
        self.put_rows(SLABS, &added, &[])?;
        Ok(added)
    }

    /// The slabs with ids `ids`, in that order.
    fn picked_slabs(&self, ids: &[String]) -> Result<Vec<SlabShape>, String> {
        let all = self.slabs();
        ids.iter()
            .map(|id| {
                all.iter()
                    .find(|s| s.id() == id)
                    .cloned()
                    .ok_or_else(|| format!("there's no slab {id}"))
            })
            .collect()
    }

    /// Puts `now` in place of the slabs with their ids and takes `gone` away, in the stroke,
    /// refused where one of `now` would be no good.
    fn put_slabs(&mut self, now: &[SlabShape], gone: &[SlabShape]) -> Result<(), String> {
        for s in now {
            if let Some(p) = problem(s) {
                return Err(format!("slab {} {p}", s.id()));
            }
        }
        self.put_rows(SLABS, now, gone)
    }

    /// Moves the slabs with ids `ids` by `by`, [dx, dy, dz], turning them `turn` degrees together
    /// about the middle of their `at`s. Gives them as moved.
    pub fn move_slabs(&mut self, ids: &[String], by: [f64; 3], turn: f64) -> Result<Vec<SlabShape>, String> {
        let picked = self.picked_slabs(ids)?;
        let n = picked.len().max(1) as f64;
        let (cx, cz) = (
            picked.iter().map(|s| s.at[0]).sum::<f64>() / n,
            picked.iter().map(|s| s.at[2]).sum::<f64>() / n,
        );
        let tidy = |v: f64| (v * 100.0).round() / 100.0 + 0.0;
        let moved: Vec<SlabShape> = picked
            .into_iter()
            .map(|mut s| {
                // As a slab's yaw turns its own points.
                let [ox, _, oz] = turn_point([s.at[0] - cx, 0.0, s.at[2] - cz], [turn, 0.0, 0.0]);
                s.at = [
                    tidy(cx + ox + by[0]),
                    tidy(s.at[1] + by[1]),
                    tidy(cz + oz + by[2]),
                ];
                s.turn[0] = tidy((s.turn[0] + turn + 180.0).rem_euclid(360.0) - 180.0);
                s
            })
            .collect();
        self.put_slabs(&moved, &[])?;
        Ok(moved)
    }

    /// Changes the slabs with ids `ids` as `change` says. Gives them as changed.
    pub fn change_slabs(&mut self, ids: &[String], change: &SlabChange) -> Result<Vec<SlabShape>, String> {
        let changed: Vec<SlabShape> = self
            .picked_slabs(ids)?
            .into_iter()
            .map(|mut s| {
                if let Some(t) = change.thickness {
                    s.thickness = t;
                }
                if let Some(surface) = &change.surface {
                    s.surface = surface.clone();
                }
                if let Some(turn) = change.turn {
                    s.turn = turn;
                }
                s
            })
            .collect();
        self.put_slabs(&changed, &[])?;
        Ok(changed)
    }

    /// Takes away the slabs with ids `ids`.
    pub fn remove_slabs(&mut self, ids: &[String]) -> Result<(), String> {
        let gone = self.picked_slabs(ids)?;
        self.put_slabs(&[], &gone)
    }

    /// Hands the slabs to whatever draws the ground, which draws those that changed again. One
    /// the game can't read is left out.
    pub fn show_slabs(&mut self) {
        let slabs = self
            .slabs()
            .into_iter()
            .filter_map(|s| Slab::read(serde_json::to_value(s).ok()?).ok())
            .collect();
        self.terrain.set_slabs(slabs);
    }
}

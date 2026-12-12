//! Slabs by hand, as the old browser editor's slab tool made them (`client/src/create/slabTool.js`):
//! drawing floors, walls, rooms, roofs and the rest from slab_shapes, cutting doorways and windows,
//! raising walls to roofs, moving, changing and taking slabs away, each a change to the Land's slabs
//! records in the stroke. A new floor fits inside the walls it runs into, and floors a new wall runs
//! into fit round it. Slabs that can't be made are refused, saying why, and nothing changes.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use wanderdelve_ground::Slab;

use crate::Editing;
use crate::building::{Identified, new_id};
use crate::slab_shapes::{
    REACH_FT, Roof, SlabShape, Stuff, face_slab, fit_floor, floor_slab, polygon_pieces, raise_wall,
    ramp_slab, rectangle_pieces, roof_pieces, room_pieces, stair_slab, triangle_slab, turn_point,
    wall_pieces,
};
use crate::templates::SLABS;

/// How far apart two slabs' home corners can be for one to reach the other.
const NEAR_FT: f64 = 2.0 * REACH_FT;
/// How far apart the points a wall's foot is looked for along are, ft.
const FOOT_STEP_FT: f64 = 2.0;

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
    /// A wall from `from` to `to`, `height` over from's level, its foot on the lowest ground under it.
    Wall {
        from: [f64; 3],
        to: [f64; 3],
        height: f64,
    },
    /// A floor with a wall round each edge, and a roof over it if there's one.
    Room {
        a: [f64; 3],
        b: [f64; 3],
        yaw: f64,
        height: f64,
        #[serde(default)]
        roof: Option<Roof>,
    },
    /// A roof over the rectangle from `a` to `b`, its eaves at a's level.
    Roof {
        a: [f64; 3],
        b: [f64; 3],
        yaw: f64,
        roof: Roof,
    },
    /// A slab through three corners, facing up, or toward `toward` when it stands upright.
    Triangle {
        a: [f64; 3],
        b: [f64; 3],
        c: [f64; 3],
        #[serde(default = "upward")]
        toward: [f64; 3],
    },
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
    /// A slab standing up along its first two corners through the rest, as a gable end.
    Face { corners: Vec<[f64; 3]> },
}

fn upward() -> [f64; 3] {
    [0.0, 1.0, 0.0]
}

/// A change to slabs: any of these, each left as it is where it's None.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SlabChange {
    #[serde(default)]
    pub thickness: Option<f64>,
    #[serde(default)]
    pub surface: Option<Value>,
    /// Whether it keeps the water out over it.
    #[serde(default)]
    pub hull: Option<bool>,
    /// Its whole turn, [yaw, pitch, roll].
    #[serde(default)]
    pub turn: Option<[f64; 3]>,
}

/// Walls raised to roofs, and why the others couldn't be.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Raised {
    pub raised: Vec<SlabShape>,
    /// [id, why] for each wall left as it was.
    pub problems: Vec<[String; 2]>,
}

/// Whether a slab stands upright.
fn upright(s: &SlabShape) -> bool {
    s.up()[1].abs() < 0.05
}

fn highest(points: &[[f64; 3]]) -> f64 {
    points.iter().map(|p| p[1]).fold(f64::MIN, f64::max)
}

fn lowest(points: &[[f64; 3]]) -> f64 {
    points.iter().map(|p| p[1]).fold(f64::MAX, f64::min)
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

    /// The lowest ground under a line, to a quarter foot down, and no higher than its start.
    pub fn foot_under(&self, from: [f64; 3], to: [f64; 3]) -> f64 {
        let (dx, dz) = (to[0] - from[0], to[2] - from[2]);
        let length = dx.hypot(dz);
        let mut foot = from[1];
        let mut s = 0.0;
        while s <= length {
            let t = if length > 0.0 { s / length } else { 0.0 };
            if let Some(h) = self.terrain.height_at(from[0] + dx * t, from[2] + dz * t) {
                foot = foot.min(h);
            }
            s += FOOT_STEP_FT;
        }
        (foot * 4.0).floor() / 4.0
    }

    /// The slabs `draw` makes of `stuff`, changing nothing: what drawing it would add before
    /// floors fit to walls. Some may have problems, for showing red.
    pub fn draw_pieces(&self, draw: &Draw, stuff: &Stuff) -> Vec<SlabShape> {
        let one = |s: Option<SlabShape>| s.into_iter().collect::<Vec<_>>();
        match draw {
            Draw::Floor { a, b, yaw } => rectangle_pieces(*a, *b, *yaw, stuff),
            Draw::Polygon { points, top } => polygon_pieces(points, *top, stuff),
            Draw::Wall { from, to, height } => {
                wall_pieces(*from, *to, self.foot_under(*from, *to), *height, stuff)
            }
            Draw::Room {
                a,
                b,
                yaw,
                height,
                roof,
            } => room_pieces(
                *a,
                *b,
                *yaw,
                *height,
                stuff,
                &|p, q| self.foot_under(p, q),
                roof.as_ref(),
            ),
            Draw::Roof { a, b, yaw, roof } => roof_pieces(*a, *b, *yaw, roof, stuff),
            Draw::Triangle { a, b, c, toward } => one(triangle_slab(*a, *b, *c, stuff, *toward)),
            Draw::Ramp { a, b, c, d } => one(ramp_slab(*a, *b, *c, *d, stuff)),
            Draw::Stairs {
                a,
                b,
                run,
                rise,
                steps,
                risers,
            } => one(stair_slab(*a, *b, *run, *rise, stuff, risers.clone(), *steps)),
            Draw::Face { corners } => one(face_slab(corners, stuff).or_else(|| floor_slab(corners, stuff))),
        }
    }

    /// Draws `draw` in slabs of `stuff`, hulls keeping the water out over them where `hull`
    /// says, all in the stroke. Floors fit inside the walls they run into, and the walls under a
    /// new roof rise to it. Refused, changing nothing, where one would be no good. Gives the
    /// slabs added, as they ended up.
    pub fn draw_slabs(&mut self, draw: &Draw, stuff: &Stuff, hull: bool) -> Result<Vec<SlabShape>, String> {
        let mut pieces = self.draw_pieces(draw, stuff);
        if pieces.is_empty() {
            return Err("that makes no slab: its corners are too close together or in a line".into());
        }
        if hull {
            for p in &mut pieces {
                p.rest.insert("hull".into(), Value::Bool(true));
            }
        }
        let added = self.add_slabs(pieces)?;
        if matches!(draw, Draw::Roof { .. }) {
            self.raise_under(&added)?;
        }
        Ok(added)
    }

    /// Adds `slabs`, each given a new id, in the stroke: floors among them fit inside the walls
    /// they run into, and floors standing fit round walls among them. Refused, changing nothing,
    /// where one would be no good. Gives the slabs added, a fitted floor's pieces in its place.
    pub fn add_slabs(&mut self, slabs: Vec<SlabShape>) -> Result<Vec<SlabShape>, String> {
        for (n, s) in slabs.iter().enumerate() {
            if let Some(p) = problem(s) {
                return Err(format!("slab {} {p}", n + 1));
            }
        }
        let mut taken: BTreeSet<String> = self.slabs().iter().map(|s| s.id().to_string()).collect();
        let fresh: Vec<SlabShape> = slabs
            .into_iter()
            .map(|mut s| {
                s.rest
                    .insert("id".into(), Value::String(new_id("slab", s.at, &mut taken)));
                s
            })
            .collect();
        let standing = self.slabs();
        let mut gone = Vec::new();
        let mut now = Vec::new();
        // Old floors near a new wall fit round it.
        for floor in &standing {
            let walls: Vec<SlabShape> = fresh.iter().filter(|w| near(w, floor)).cloned().collect();
            if walls.is_empty() {
                continue;
            }
            if let Some(pieces) = fit_floor(floor, &walls) {
                gone.push(floor.clone());
                now.extend(pieces.into_iter().enumerate().map(|(k, mut p)| {
                    if k > 0 {
                        p.rest
                            .insert("id".into(), Value::String(new_id("slab", p.at, &mut taken)));
                    }
                    p
                }));
            }
        }
        // New floors fit inside the walls near them, old or new.
        let mut added = Vec::new();
        for (n, floor) in fresh.iter().enumerate() {
            let walls: Vec<SlabShape> = standing
                .iter()
                .chain(fresh.iter().enumerate().filter(|(k, _)| *k != n).map(|(_, s)| s))
                .filter(|w| near(w, floor))
                .cloned()
                .collect();
            match fit_floor(floor, &walls) {
                Some(pieces) => added.extend(pieces.into_iter().enumerate().map(|(k, mut p)| {
                    if k > 0 {
                        p.rest
                            .insert("id".into(), Value::String(new_id("slab", p.at, &mut taken)));
                    }
                    p
                })),
                None => added.push(floor.clone()),
            }
        }
        now.extend(added.iter().cloned());
        self.put_rows(SLABS, &now, &gone)?;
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
                match change.hull {
                    Some(true) => {
                        s.rest.insert("hull".into(), Value::Bool(true));
                    }
                    Some(false) => {
                        s.rest.remove("hull");
                    }
                    None => {}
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

    /// Cuts `hole`, [u, v] points across its top face, out of slab `id`: a hole inside it, a notch
    /// where it reaches its edge, or pieces where it goes right across. Gives what's left, the
    /// first piece keeping its id.
    pub fn cut_slab(&mut self, id: &str, hole: &[[f64; 2]]) -> Result<Vec<SlabShape>, String> {
        let [slab] = self
            .picked_slabs(&[id.to_string()])?
            .try_into()
            .expect("one slab");
        let pieces = slab.cut(&[hole.to_vec()]);
        if pieces.is_empty() {
            return Err("that cut would leave nothing of it".into());
        }
        if let Some(p) = pieces.iter().find_map(problem) {
            return Err(format!(
                "that cut would leave a slab that {}",
                p.trim_start_matches("would ")
            ));
        }
        let mut taken: BTreeSet<String> = self.slabs().iter().map(|s| s.id().to_string()).collect();
        let pieces: Vec<SlabShape> = pieces
            .into_iter()
            .enumerate()
            .map(|(k, mut p)| {
                if k > 0 {
                    p.rest
                        .insert("id".into(), Value::String(new_id("slab", p.at, &mut taken)));
                }
                p
            })
            .collect();
        self.put_slabs(&pieces, &[])?;
        Ok(pieces)
    }

    /// Takes every hole out of the slabs with ids `ids`.
    pub fn clear_holes(&mut self, ids: &[String]) -> Result<Vec<SlabShape>, String> {
        let cleared: Vec<SlabShape> = self
            .picked_slabs(ids)?
            .into_iter()
            .map(|mut s| {
                s.holes = None;
                s
            })
            .collect();
        self.put_slabs(&cleared, &[])?;
        Ok(cleared)
    }

    /// Raises or cuts down each wall among the slabs with ids `ids` to meet the roofs among them:
    /// those whose highest corner is over a wall's lowest top. A wall that can't be stays as it
    /// was, saying why. Too few roofs or walls is refused.
    pub fn raise_walls(&mut self, ids: &[String]) -> Result<Raised, String> {
        let picked = self.picked_slabs(ids)?;
        let (walls, roofs): (Vec<SlabShape>, Vec<SlabShape>) = picked.into_iter().partition(upright);
        let lowest_top = walls.iter().map(|w| lowest(&w.top())).fold(f64::MAX, f64::min);
        let roofs: Vec<SlabShape> = roofs
            .into_iter()
            .filter(|r| highest(&r.top()) > lowest_top)
            .collect();
        if walls.is_empty() || roofs.is_empty() {
            return Err("pick walls and a roof over them to raise them to".into());
        }
        let mut out = Raised::default();
        for wall in walls {
            match raise_wall(&wall, &roofs, false) {
                Ok(raised) => out.raised.push(raised),
                Err(why) => out.problems.push([wall.id().to_string(), why]),
            }
        }
        self.put_slabs(&out.raised, &[])?;
        Ok(out)
    }

    /// Raises the walls near new roofs `roofs` to meet them: those reaching their lowest edge.
    fn raise_under(&mut self, roofs: &[SlabShape]) -> Result<(), String> {
        let eaves = roofs.iter().map(|r| lowest(&r.bottom())).fold(f64::MAX, f64::min);
        let raised: Vec<SlabShape> = self
            .slabs()
            .into_iter()
            .filter(|w| upright(w) && highest(&w.top()) >= eaves - 0.5 && roofs.iter().any(|r| near(w, r)))
            .filter_map(|w| raise_wall(&w, roofs, false).ok())
            .collect();
        self.put_slabs(&raised, &[])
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

/// Whether two slabs are near enough that one might reach the other.
fn near(a: &SlabShape, b: &SlabShape) -> bool {
    let (p, q) = (a.home(), b.home());
    (p[0] - q[0]).hypot(p[2] - q[2]) <= NEAR_FT
}

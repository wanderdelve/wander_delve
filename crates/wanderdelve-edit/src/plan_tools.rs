//! What drawing on a floor's plan finds and makes: the wall, opening, room or piece at a point, and
//! openings placed, slid and widened along a wall. Rules as the old browser editor's
//! `structureEditor.js` has them.

use crate::json::list;
use crate::plan_decor::{light_at, object_at};
use crate::plan_moves::{floor, parts_of};
use crate::plan_shapes::{outlines, pieces_at};
use crate::plan_walls::{Point, Wall, number};
use serde_json::{Value, json};
use wanderdelve_ground::outline_points;
use wanderdelve_render::structures::walls::in_polygon;

/// The kinds of opening and what each is called, with its width, sill and height at first, feet.
pub const OPENINGS: [(&str, &str, [f64; 3]); 5] = [
    ("doorway", "Door", [6., 0., 9.]),
    ("window", "Window", [4., 4., 6.]),
    ("archway", "Arch", [10., 0., 12.]),
    ("slit", "Slit", [1., 4., 5.]),
    ("gap", "Gap", [4., 0., 9.]),
];

fn num(v: &Value, key: &str) -> f64 {
    v[key].as_f64().unwrap_or(0.)
}

fn half(v: f64) -> f64 {
    (v * 2.).round() / 2.
}

/// A new opening of `kind` on wall `w`, dragged from `a` to `b` ft along it, or of its kind's width
/// round `a` for a click, on the half foot. None where it won't fit beside the openings onto floor
/// `onto` there, the wall's own being `keeper`.
pub fn new_opening(w: &Value, kind: &str, a: f64, b: f64, keeper: &Value, onto: &Value) -> Option<Value> {
    let length = Wall::read(w).ok()?.edge().length;
    let (_, _, [wide, sill, height]) = OPENINGS.into_iter().find(|o| o.0 == kind)?;
    let (from, to) = (a.min(b), a.max(b));
    let (along, width) = if to - from < 1. {
        if wide > length {
            return None;
        }
        let at = (a - wide / 2.).min(length - wide).max(0.);
        (half(at).min(length - wide), wide)
    } else {
        let at = half(from.max(0.));
        (at, half(to.min(length) - at).min(length - at))
    };
    let onto_it = |o: &&Value| o.get("floor").unwrap_or(keeper) == onto;
    let clash = list(w, "openings")
        .iter()
        .filter(onto_it)
        .any(|o| along < num(o, "along") + num(o, "width") && num(o, "along") < along + width);
    if clash || width < 0.5 {
        return None;
    }
    let mut out =
        json!({"kind": kind, "along": number(along), "width": number(width), "height": number(height)});
    if sill > 0. {
        out["sill"] = number(sill);
    }
    if kind == "window" {
        out["glass"] = json!(true);
    }
    if keeper != onto {
        out["floor"] = onto.clone();
    }
    Some(out)
}

/// Adds an opening to a wall, in its place along it. Gives where it is in the list.
pub fn add_opening(w: &mut Value, opening: Value) -> usize {
    if !w["openings"].is_array() {
        w["openings"] = json!([]);
    }
    let along = num(&opening, "along");
    let Some(all) = w["openings"].as_array_mut() else {
        return 0;
    };
    let n = all.iter().take_while(|o| num(o, "along") <= along).count();
    all.insert(n, opening);
    n
}

/// How an opening's dragged.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Slide {
    /// By its middle, from how far along its wall it's held.
    From(f64),
    Near,
    Far,
}

/// Opening `n` of wall `w` dragged to `at` ft along it, kept on its wall and clear of those either
/// side of it onto its floor.
pub fn slid_opening(w: &Value, n: usize, how: Slide, at: f64) -> Option<Value> {
    let length = Wall::read(w).ok()?.edge().length;
    let all = list(w, "openings");
    let o = all.get(n)?;
    let (along, width) = (num(o, "along"), num(o, "width"));
    let others = || {
        all.iter()
            .enumerate()
            .filter(move |(k, x)| *k != n && x.get("floor") == o.get("floor"))
            .map(|(_, x)| (num(x, "along"), num(x, "along") + num(x, "width")))
    };
    let lo = others()
        .filter(|(_, end)| *end <= along + 1e-6)
        .fold(0., |m: f64, (_, end)| m.max(end));
    let hi = others()
        .filter(|(start, _)| *start >= along + width - 1e-6)
        .fold(length, |m: f64, (start, _)| m.min(start));
    let (along, width) = match how {
        Slide::From(grab) => (half(along + at - grab).min(hi - width).max(lo), width),
        Slide::Near => {
            let a = half(at).min(along + width - 0.5).max(lo);
            (a, along + width - a)
        }
        Slide::Far => (along, half(at).max(along + 0.5).min(hi) - along),
    };
    let mut out = o.clone();
    out["along"] = number(along);
    out["width"] = number(width);
    Some(out)
}

/// A wall of a plan, by the floor that keeps it and its place there.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct WallAt {
    pub floor: usize,
    pub wall: usize,
}

impl WallAt {
    pub fn of<'a>(&self, plan: &'a Value) -> Option<&'a Value> {
        plan["floors"].get(self.floor)?["walls"].get(self.wall)
    }
    pub fn of_mut<'a>(&self, plan: &'a mut Value) -> Option<&'a mut Value> {
        plan["floors"].get_mut(self.floor)?["walls"].get_mut(self.wall)
    }
}

/// The walls seen from floor `n`: its own, then those a floor under it keeps for both.
pub fn walls_seen(plan: &Value, n: usize) -> Vec<WallAt> {
    let floors = list(plan, "floors");
    let Some(here) = floors.get(n) else { return vec![] };
    let (y, height) = (num(here, "y"), num(here, "height"));
    let mut out: Vec<WallAt> = (0..list(here, "walls").len())
        .map(|wall| WallAt { floor: n, wall })
        .collect();
    for (k, f) in floors.iter().enumerate() {
        let low = num(f, "y");
        if k == n || low >= y {
            continue;
        }
        for (wall, w) in list(f, "walls").iter().enumerate() {
            let top = low + w["height"].as_f64().unwrap_or(num(f, "height"));
            if w["shared"] == true && top > y && low < y + height {
                out.push(WallAt { floor: k, wall });
            }
        }
    }
    out
}

/// The wall seen from floor `n` nearest `p`, within `reach` ft, and how far along it that is. With
/// `solid`, rails don't count.
pub fn wall_near(plan: &Value, n: usize, p: Point, reach: f64, solid: bool) -> Option<(WallAt, f64)> {
    walls_seen(plan, n)
        .into_iter()
        .filter_map(|at| {
            let w = at.of(plan)?;
            let wall = Wall::read(w).ok()?;
            let (gap, t) = wall.near(p);
            let counts = gap < reach && !(solid && w["rail"] == true);
            counts.then(|| (gap, at, t * wall.edge().length))
        })
        // Its own first, where two run together.
        .min_by(|a, b| a.0.total_cmp(&b.0).then((a.1.floor != n).cmp(&(b.1.floor != n))))
        .map(|(_, at, along)| (at, along))
}

/// The opening onto floor `n` at `p`: its wall, its place there, and how far along the wall `p` is.
pub fn opening_near(plan: &Value, n: usize, p: Point, reach: f64) -> Option<(WallAt, usize, f64)> {
    let (at, along) = wall_near(plan, n, p, reach, true)?;
    let here = &plan["floors"][n]["id"];
    let keeper = &plan["floors"][at.floor]["id"];
    let k = list(at.of(plan)?, "openings").iter().position(|o| {
        let from = num(o, "along");
        o.get("floor").unwrap_or(keeper) == here
            && (from - 0.3..=from + num(o, "width") + 0.3).contains(&along)
    })?;
    Some((at, k, along))
}

/// The room drawn over `p`, the latest where they overlap.
pub fn room_at(f: &Value, p: Point) -> Option<usize> {
    let rooms = list(f, "rooms");
    (0..rooms.len()).rev().find(|&n| within(&rooms[n]["outline"], p))
}

/// A part of a floor plan that's picked.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part {
    Piece(usize),
    Wall(WallAt),
    Opening(WallAt, usize),
    Room(usize),
    /// Stairs, a ramp, a drop or a passage, by its place among the plan's connections.
    Connection(usize),
    /// A roof, by its place among the plan's.
    Roof(usize),
    /// Something built in, and a light, each by its place on the floor shown.
    Object(usize),
    Light(usize),
    /// A mark on a wall, by its place among the wall's.
    Mark(WallAt, usize),
}

fn within(outline: &Value, p: Point) -> bool {
    let rings = outlines(&json!({"o": [outline]}), "o");
    rings.first().is_some_and(|ring| in_polygon(ring, p))
}

/// The stairs, ramp or drop at `p` that start on, climb to or open through floor `n`, the latest.
pub fn connection_at(plan: &Value, n: usize, p: Point) -> Option<usize> {
    let here = &plan["floors"].get(n)?["id"];
    let all = list(plan, "connections");
    (0..all.len()).rev().find(|&k| {
        let c = &all[k];
        if c["kind"] == "drop" {
            return c["floor"] == *here && within(&c["outline"], p);
        }
        (c["lower"] == *here || c["upper"] == *here)
            && parts_of(plan, c).is_some_and(|parts| in_polygon(&outline_points(&parts.footprint), p))
    })
}

/// The roof over `p`, the latest where they overlap.
pub fn roof_at(plan: &Value, p: Point) -> Option<usize> {
    let roofs = list(plan, "roofs");
    (0..roofs.len()).rev().find(|&k| within(&roofs[k]["outline"], p))
}

/// What's at `p` on floor `n`: a light, an object, an opening, a wall, stairs or the latest piece
/// there. Picking again where the object, stairs or piece `was` picked is gives what's next under it.
pub fn part_at(plan: &Value, n: usize, p: Point, reach: f64, was: Option<Part>) -> Option<Part> {
    let floor = plan["floors"].get(n)?;
    if let Some(k) = light_at(floor, p, reach / 2.) {
        return Some(Part::Light(k));
    }
    if let Some(k) = object_at(floor, p, reach / 4.)
        && was != Some(Part::Object(k))
    {
        return Some(Part::Object(k));
    }
    if let Some((at, k, _)) = opening_near(plan, n, p, reach) {
        return Some(Part::Opening(at, k));
    }
    if let Some((at, _)) = wall_near(plan, n, p, reach, false) {
        return Some(Part::Wall(at));
    }
    if !matches!(was, Some(Part::Connection(_) | Part::Piece(_)))
        && let Some(k) = connection_at(plan, n, p)
    {
        return Some(Part::Connection(k));
    }
    let under = pieces_at(plan["floors"].get(n)?, p);
    if let Some(Part::Piece(k)) = was
        && let Some(i) = under.iter().position(|u| *u == k)
    {
        // Past the last, round to any stairs over them.
        if i + 1 == under.len()
            && let Some(c) = connection_at(plan, n, p)
        {
            return Some(Part::Connection(c));
        }
        return Some(Part::Piece(under[(i + 1) % under.len()]));
    }
    under.first().map(|k| Part::Piece(*k))
}

/// The wall end, wall middle or corner of floor `f` within `reach` of `p`, or else the grid point
/// nearest it.
pub fn snapped(f: &Value, p: Point, reach: f64) -> Point {
    let mut near: Vec<Point> = vec![];
    for w in list(f, "walls") {
        if let Ok(w) = Wall::read(w) {
            near.extend([w.from, w.to, w.edge().point_at(0.5)]);
        }
    }
    let corners = ["areas", "holes"].iter().flat_map(|k| list(f, k));
    for ring in corners.chain(list(f, "rooms").iter().map(|r| &r["outline"])) {
        for c in ring.as_array().into_iter().flatten() {
            near.push([c[0].as_f64().unwrap_or(0.), c[1].as_f64().unwrap_or(0.)]);
        }
    }
    let gap = |q: &Point| (q[0] - p[0]).hypot(q[1] - p[1]);
    let best = near
        .into_iter()
        .filter(|q| gap(q) <= reach)
        .min_by(|a, b| gap(a).total_cmp(&gap(b)));
    crate::plan_walls::on_grid(best.unwrap_or(p))
}

/// An id no floor of a plan has, "floor2" and on.
pub fn new_floor_id(plan: &Value) -> String {
    (list(plan, "floors").len() + 1..)
        .map(|n| format!("floor{n}"))
        .find(|id| floor(plan, id).is_none())
        .expect("there's always another number")
}

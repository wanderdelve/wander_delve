//! What's wrong with a plan, a port of the old browser editor's `problems.js`: errors, which keep
//! it from standing right where it's placed, and warnings of what play would trip on, which an
//! author can dismiss.
//!
//! What's walked into is worked out on a 1 ft grid of each floor: from the ground outside, across
//! the edges of floors at the ground's height, through doorways, archways and gaps and wherever no
//! wall stands, onto floors beside one at about its height, up and down stairs and ramps that work,
//! and down through holes and drops. A door's leaves are in the way as walls are.

use crate::json::list;
use crate::plan_decor_problems::decor_trouble;
use crate::plan_moves::{
    WAYS, connection_trouble, ends_of, entrance, floor, floor_name, is_ship, on_area, parts_of,
};
use crate::plan_shapes::{off_floor, outlines};
use crate::plan_stories::thickness;
use crate::plan_tools::{Part, WallAt, room_at};
use crate::plan_walls::{Point, Wall, number, wall_length, wall_point};
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use wanderdelve_ground::{StructureLooks, outline_points};
use wanderdelve_render::structures::cuts::Recipes;
use wanderdelve_render::structures::shapes::{intersection, twice_area};
use wanderdelve_render::structures::walls::in_polygon;

/// How far up or down a floor beside another can be and still be walked onto, feet.
const STEP_FT: f64 = 1.5;
/// A space smaller than this, in square feet, isn't one.
const LEAST_CELLS: usize = 4;
/// How far either side of a doorway's middle is looked at for floor, feet.
const SIDE_FT: f64 = 0.75;
/// How wide a way a body needs, feet.
const BODY_FT: f64 = 2.;
/// How thick a door's leaf is, feet.
const LEAF_FT: f64 = 0.2;
/// How much of two rooms can be over each other before it counts, square feet.
const OVERLAP_SQFT: f64 = 0.5;

/// Something wrong with a plan.
#[derive(Clone, PartialEq, Debug)]
pub struct Problem {
    /// Whether it keeps the plan from standing right where it's placed.
    pub error: bool,
    pub text: String,
    /// The floor it's on, and what's to be picked there.
    pub floor: Option<String>,
    pub part: Option<Part>,
    pub at: Option<Point>,
    /// Whether its author's said it isn't one.
    pub dismissed: bool,
}

impl Problem {
    /// What a plan's `dismissed` keeps to know a warning again: one that moves or reads differently
    /// is a new one.
    fn dismissal(&self) -> Value {
        let mut out = json!({"text": self.text});
        if let Some(f) = &self.floor {
            out["floor"] = json!(f);
        }
        if let Some(at) = self.at {
            out["at"] = json!(at.map(|v| number(v.round() + 0.)));
        }
        out
    }

    pub fn value(&self) -> Value {
        let mut out = self.dismissal();
        out["level"] = json!(if self.error { "error" } else { "warning" });
        if self.dismissed {
            out["dismissed"] = json!(true);
        }
        out
    }
}

/// Dismisses a warning of a plan's, or brings it back.
pub fn dismiss(plan: &mut Value, p: &Problem, gone: bool) {
    let this = p.dismissal();
    let mut kept: Vec<Value> = list(plan, "dismissed")
        .iter()
        .filter(|d| **d != this)
        .cloned()
        .collect();
    if gone {
        kept.push(this);
    }
    crate::plan_shapes::set(plan, "dismissed", kept);
}

fn num(v: &Value, key: &str) -> f64 {
    v[key].as_f64().unwrap_or(0.)
}
fn point(v: &Value) -> Option<Point> {
    Some([v[0].as_f64()?, v[1].as_f64()?])
}
fn is_way(o: &Value) -> bool {
    WAYS.contains(&o["kind"].as_str().unwrap_or_default())
}
/// A length in feet, to a tenth.
fn feet(v: f64) -> f64 {
    (v * 10.).round() / 10.
}

/// What's wrong with a plan, errors first, `recipes` finding the definitions of the objects in it.
pub fn problems(plan: &Value, looks: Option<&'static StructureLooks>, recipes: Recipes<'_>) -> Vec<Problem> {
    let mut out = errors(plan);
    let dismissed = list(plan, "dismissed");
    out.extend(warnings(plan, looks, recipes).into_iter().map(|mut p| {
        p.dismissed = dismissed.contains(&p.dismissal());
        p
    }));
    out
}

fn errors(plan: &Value) -> Vec<Problem> {
    let error = |text: String, floor: Option<&Value>| Problem {
        error: true,
        text,
        floor: floor.and_then(|f| Some(f["id"].as_str()?.to_owned())),
        part: None,
        at: None,
        dismissed: false,
    };
    let Some(ground) = plan["ground"].as_str().and_then(|id| floor(plan, id)) else {
        return vec![error("It has no ground floor.".into(), None)];
    };
    if is_ship(plan) {
        return vec![];
    }
    let (name, y) = (floor_name(ground), num(ground, "y"));
    if y != 0. && !(plan["foundation"] == "stilts" && y > 0.) {
        let text = format!(
            "Its ground floor {name} is at {y} ft, and has to be at 0, its entrance's height, unless it stands on stilts."
        );
        return vec![error(text, Some(ground))];
    }
    if list(ground, "areas").is_empty() {
        return vec![error(
            format!("Nothing's drawn on its ground floor {name}."),
            Some(ground),
        )];
    }
    if entrance(plan).is_none() {
        let text = format!(
            "Its main entrance isn't on the edge of its ground floor {name}. Place it with the Entrance tool."
        );
        return vec![error(text, Some(ground))];
    }
    vec![]
}

fn warnings(plan: &Value, looks: Option<&'static StructureLooks>, recipes: Recipes<'_>) -> Vec<Problem> {
    let floors: Vec<(usize, &Value)> = list(plan, "floors")
        .iter()
        .enumerate()
        .filter(|(_, f)| f.get("passage").is_none())
        .collect();
    let mut out = vec![];
    let mut warn = |text: String, f: &Value, part: Option<Part>, at: Option<Point>| {
        out.push(Problem {
            error: false,
            text,
            floor: f["id"].as_str().map(Into::into),
            part,
            at,
            dismissed: false,
        });
    };
    let ground = plan["ground"].as_str().and_then(|id| floor(plan, id));
    if let Some(ground) = ground.filter(|g| num(g, "y") > 0. && !is_ship(plan)) {
        let text = format!(
            "Its ground floor {} stands {} ft over its entrance. On stilts it goes at 0 too, as they reach down where the ground drops away.",
            floor_name(ground),
            num(ground, "y")
        );
        warn(text, ground, None, None);
    }
    let thick = |f: &Value| thickness(plan, f, looks);
    let broken = connection_trouble(plan, &thick);
    for (n, why) in &broken {
        let c = &plan["connections"][*n];
        if c.get("passage").is_some() {
            continue;
        }
        let on = c["lower"].as_str().or(c["from"]["floor"].as_str());
        let on = on.and_then(|id| floor(plan, id)).unwrap_or(&Value::Null);
        let at = point(&c["foot"])
            .or(point(&c["centre"]))
            .or(point(&c["from"]["at"]));
        let text = format!("{} {why}.", called(c));
        warn(text, on, Some(Part::Connection(*n)), at);
    }
    for (n, c) in list(plan, "connections").iter().enumerate() {
        if c["shape"] != "spiral" || broken.iter().any(|(k, _)| *k == n) {
            continue;
        }
        let Some(left) = spiral_landing(plan, c).filter(|left| *left < BODY_FT - 1e-6) else {
            continue;
        };
        let on = c["lower"]
            .as_str()
            .and_then(|id| floor(plan, id))
            .unwrap_or(&Value::Null);
        let text = format!(
            "{} leaves only {} ft of floor past its top to step off onto, under the {BODY_FT} ft a body needs. Turn it less than a whole way round, or widen it.",
            called(c),
            feet(left)
        );
        warn(text, on, Some(Part::Connection(n)), point(&c["centre"]));
    }
    for (n, f) in &floors {
        let name = floor_name(f);
        for (k, w) in list(f, "walls").iter().enumerate() {
            if let Some([a, b]) = off_floor(f, w).first() {
                let what = if w["rail"] == true { "rail" } else { "wall" };
                let part = Part::Wall(WallAt { floor: *n, wall: k });
                let at = wall_point(w, (a + b) / 2.);
                warn(
                    format!("A {what} on floor {name} stands off the floor."),
                    f,
                    Some(part),
                    Some(at),
                );
            }
        }
        for (wall, k, text, at) in leaf_trouble(f) {
            let part = Part::Opening(WallAt { floor: *n, wall }, k);
            warn(format!("A door on floor {name} {text}."), f, Some(part), at);
        }
        for (wall, k, kind, at) in doors_onto_nothing(plan, f) {
            let part = Part::Opening(WallAt { floor: *n, wall }, k);
            let a = if kind == "archway" { "An" } else { "A" };
            warn(
                format!("{a} {kind} on floor {name} opens onto nothing."),
                f,
                Some(part),
                Some(at),
            );
        }
        for l in list(f, "lights") {
            let Some(at) = point(&l["at"]) else {
                continue;
            };
            let kind = l["kind"].as_str().unwrap_or("light");
            if !on_area(f, at) {
                warn(
                    format!("A {kind} on floor {name} isn't over the floor."),
                    f,
                    None,
                    Some(at),
                );
            } else if let Some(text) = light_out_in_the_open(plan, f, l, kind, at) {
                warn(format!("A {kind} on floor {name} {text}."), f, None, Some(at));
            }
        }
        for (later, older, at) in room_overlaps(f) {
            let called = |k: usize| {
                let name = f["rooms"][k]["name"].as_str();
                name.map_or((k + 1).to_string(), Into::into)
            };
            let text = format!(
                "On floor {name}, room {} overlaps room {}. Where they do, the later one counts.",
                called(later),
                called(older)
            );
            warn(text, f, Some(Part::Room(later)), Some(at));
        }
    }
    let broken: Vec<usize> = broken.into_iter().map(|(n, _)| n).collect();
    for (f, text, part, at) in unreached(plan, &broken) {
        warn(text, f, part, at);
    }
    for (text, n, part, at) in decor_trouble(plan, looks, recipes) {
        warn(text, n.map_or(&Value::Null, |n| &plan["floors"][n]), part, at);
    }
    out
}

fn called(c: &Value) -> &'static str {
    match (c["kind"].as_str(), c["shape"].as_str()) {
        (Some("passage"), _) => "A passage",
        (Some("ramp"), Some("switchback")) => "A switchback ramp",
        (Some("ramp"), Some("spiral")) => "A spiral ramp",
        (Some("ramp"), _) => "A ramp",
        (_, Some("switchback")) => "A switchback flight of stairs",
        (_, Some("spiral")) => "A spiral flight of stairs",
        _ => "A flight of stairs",
    }
}

/// How wide, across its steps' middle, the floor a spiral leaves past its top is.
fn spiral_landing(plan: &Value, c: &Value) -> Option<f64> {
    let steps = parts_of(plan, c)?.steps.len().max(1) as f64;
    let whole = std::f64::consts::TAU;
    let turn = (num(c, "sweep") * std::f64::consts::FRAC_PI_4).abs();
    let cut = turn.min(whole - turn / steps);
    Some((whole - cut) * (num(c, "inner") + num(c, "outer")) / 2.)
}

/// Rooms over each other: the later, the older and where.
fn room_overlaps(f: &Value) -> Vec<(usize, usize, Point)> {
    let rings: Vec<_> = list(f, "rooms")
        .iter()
        .map(|r| outlines(&json!({"o": [r["outline"]]}), "o"))
        .collect();
    let mut out = vec![];
    for later in 0..rings.len() {
        for older in 0..later {
            let shared = intersection(&rings[older], &rings[later]);
            let area: f64 = shared
                .iter()
                .flat_map(|p| p.iter().enumerate())
                .map(|(k, ring)| twice_area(ring).abs() / if k == 0 { 2. } else { -2. })
                .sum();
            if area > OVERLAP_SQFT {
                out.push((later, older, shared[0][0][0]));
            }
        }
    }
    out
}

/// The floors at about `f`'s height, `f` too.
fn beside<'a>(plan: &'a Value, f: &Value) -> impl Iterator<Item = &'a Value> {
    let y = num(f, "y");
    let floors = list(plan, "floors").iter();
    floors.filter(move |g| (num(g, "y") - y).abs() <= STEP_FT)
}

/// Whether a floor's at the ground's height, where it's stepped off outside: a ship's ground is the
/// deck it's boarded at.
fn at_ground(plan: &Value, f: &Value) -> bool {
    let ground = is_ship(plan)
        .then(|| floor(plan, plan["ground"].as_str()?))
        .flatten();
    (num(f, "y") - ground.map_or(0., |g| num(g, "y"))).abs() <= STEP_FT
}

/// The ways through a floor's walls with floor on one side and nothing to stand on at the other.
fn doors_onto_nothing(plan: &Value, f: &Value) -> Vec<(usize, usize, String, Point)> {
    let mut out = vec![];
    if at_ground(plan, f) {
        return out;
    }
    // A passage's steps can come right up to its doorway.
    let joins = |c: &&Value| c["lower"] == f["id"] || c["upper"] == f["id"];
    let stairs: Vec<Vec<Point>> = list(plan, "connections")
        .iter()
        .filter(joins)
        .filter_map(|c| Some(outline_points(&parts_of(plan, c)?.footprint)))
        .collect();
    for (k, w) in list(f, "walls").iter().enumerate() {
        let length = wall_length(w).max(1e-6);
        for (n, o) in list(w, "openings").iter().enumerate().filter(|(_, o)| is_way(o)) {
            let t = (num(o, "along") + num(o, "width") / 2.) / length;
            let [a, m, b] = [t - 0.01, t, t + 0.01].map(|t| wall_point(w, t.clamp(0., 1.)));
            let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-9);
            let side = [(b[1] - a[1]) / l * SIDE_FT, -(b[0] - a[0]) / l * SIDE_FT];
            let stood = |s: f64| {
                let p = [m[0] + side[0] * s, m[1] + side[1] * s];
                beside(plan, f).any(|g| on_area(g, p)) || stairs.iter().any(|ring| in_polygon(ring, p))
            };
            if stood(1.) != stood(-1.) {
                let kind = o["kind"].as_str().unwrap_or_default();
                out.push((k, n, kind.to_owned(), m));
            }
        }
    }
    out
}

/// A door's leaf, along its middle from end to end.
fn leaf_line(leaf: &Value) -> Option<[Point; 2]> {
    let at = point(&leaf["at"])?;
    let (s, c) = num(leaf, "yaw").sin_cos();
    let half = leaf["footprint"]["rect"][0].as_f64()? / 2.;
    Some([
        [at[0] - c * half, at[1] + s * half],
        [at[0] + c * half, at[1] - s * half],
    ])
}

/// Doors that swing into a wall, or leave too narrow a way: each by its wall and opening.
fn leaf_trouble(f: &Value) -> Vec<(usize, usize, String, Option<Point>)> {
    let mut hung: Vec<((usize, usize), Vec<&Value>)> = vec![];
    for leaf in list(f, "doors") {
        let index = |k: usize| leaf["opening"][k].as_u64().map(|n| n as usize);
        if let (Some(w), Some(n)) = (index(0), index(1)) {
            match hung.iter_mut().find(|(at, _)| *at == (w, n)) {
                Some((_, leaves)) => leaves.push(leaf),
                None => hung.push(((w, n), vec![leaf])),
            }
        }
    }
    let mut out = vec![];
    for ((w, n), leaves) in hung {
        let o = &f["walls"][w]["openings"][n];
        if o.is_null() {
            continue;
        }
        let at = point(&leaves[0]["at"]);
        let hits = leaves.iter().filter_map(|l| leaf_line(l)).any(|[a, b]| {
            let others = list(f, "walls").iter().enumerate().filter(|(k, _)| *k != w);
            others
                .flat_map(|(_, wall)| stretches(wall, 0., wall_length(wall)))
                .any(|[c, d]| crosses(a, b, c, d))
        });
        if hits {
            out.push((
                w,
                n,
                "swings into a wall. Hinge it at its other end, swing it the other way, or open it less"
                    .into(),
                at,
            ));
        }
        let (width, count) = (num(o, "width"), leaves.len() as f64);
        let turn = o["door"]["open"].as_f64().unwrap_or(1.).clamp(0., 1.) * std::f64::consts::PI;
        let square = turn >= std::f64::consts::FRAC_PI_2 - 1e-9;
        let gap = match (square, leaves.len()) {
            (true, _) => width,
            (_, 1) => width * turn.sin() - LEAF_FT,
            _ => width * (1. - turn.cos()) - count * LEAF_FT,
        };
        if gap < BODY_FT.min(width) - 1e-6 {
            let text = format!(
                "leaves only {} ft to go through, under the {BODY_FT} ft a way needs. Open it further, or widen its opening",
                feet(gap.max(0.))
            );
            out.push((w, n, text, at));
        }
    }
    out
}

/// How far from a wall's line a sconce on its face can be,
const SCONCE_REACH_FT: f64 = 3.;
/// and a brazier standing by it or beside its doorway.
const BRAZIER_REACH_FT: f64 = 8.;

/// What's wrong with where light `l`, of `kind` at `at`, stands on floor `f`, if it's out in the
/// open: a sconce off every wall at its height, whichever floor's it is, or a brazier far from
/// them, as if scattered across the floor. Chandeliers and lamps hang anywhere, and candles stand
/// on furniture.
fn light_out_in_the_open(plan: &Value, f: &Value, l: &Value, kind: &str, at: Point) -> Option<&'static str> {
    let reach = match kind {
        "sconce" => SCONCE_REACH_FT,
        "brazier" => BRAZIER_REACH_FT,
        _ => return None,
    };
    let y = num(f, "y") + num(l, "up");
    let walls = list(plan, "floors").iter().flat_map(|g| {
        let (bottom, height) = (num(g, "y"), num(g, "height"));
        let standing = move |w: &&Value| {
            let top = bottom + w["height"].as_f64().unwrap_or(height);
            w["rail"] != true && bottom <= y + 0.5 && y <= top
        };
        list(g, "walls").iter().filter(standing)
    });
    let near = walls
        .flat_map(|w| stretches(w, 0., wall_length(w)))
        .any(|[a, b]| to_segment(at, a, b) <= reach);
    if near {
        return None;
    }
    Some(if kind == "sconce" {
        "isn't on a wall. Hang it on a wall's face"
    } else {
        "stands out in the open floor. Set it by a wall or beside a doorway"
    })
}

/// How far `p` is from the line from `a` to `b`.
fn to_segment(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let l2 = (dx * dx + dz * dz).max(1e-12);
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / l2).clamp(0., 1.);
    (p[0] - a[0] - dx * t).hypot(p[1] - a[1] - dz * t)
}

/// A wall from `from` to `to` ft along it, as straight lines.
fn stretches(w: &Value, from: f64, to: f64) -> Vec<[Point; 2]> {
    let length = wall_length(w).max(1e-6);
    let curved = Wall::read(w).is_ok_and(|w| w.arc != 0.);
    let runs = if curved { (to - from).ceil().max(1.) } else { 1. };
    let at = |k: f64| wall_point(w, (from + (to - from) * k / runs) / length);
    (0..runs as usize)
        .map(|k| [at(k as f64), at(k as f64 + 1.)])
        .collect()
}

/// Whether lines ab and cd cross or touch.
fn crosses(a: Point, b: Point, c: Point, d: Point) -> bool {
    let side = |p: Point, q: Point, r: Point| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    let [d1, d2, d3, d4] = [side(c, d, a), side(c, d, b), side(a, b, c), side(a, b, d)];
    d1 * d2 <= 0. && d3 * d4 <= 0. && [d1, d2, d3, d4] != [0.; 4]
}

/// A floor in cells a foot square.
struct Grid<'a> {
    floor: &'a Value,
    x0: f64,
    z0: f64,
    w: usize,
    h: usize,
    /// The cells that are stood on.
    on: Vec<bool>,
    /// Those in its holes and drops, where you drop to the floor under.
    fall: Vec<bool>,
    /// Those whose way east, and whose way south, something blocks.
    east: Vec<bool>,
    south: Vec<bool>,
}

impl<'a> Grid<'a> {
    fn of(plan: &Value, f: &'a Value) -> Option<Self> {
        let areas = outlines(f, "areas");
        let points = || areas.iter().flatten();
        let least = |k: usize| points().map(|p| p[k]).reduce(f64::min);
        let most = |k: usize| points().map(|p| p[k]).reduce(f64::max);
        let (x0, z0) = (least(0)?.floor() - 1., least(1)?.floor() - 1.);
        let w = (most(0)? - x0).ceil() as usize + 2;
        let h = (most(1)? - z0).ceil() as usize + 2;
        let none = vec![false; w * h];
        let mut g = Grid {
            floor: f,
            x0,
            z0,
            w,
            h,
            on: none.clone(),
            fall: none.clone(),
            east: none.clone(),
            south: none,
        };
        for ring in &areas {
            g.fill(ring, |g, n| g.on[n] = true);
        }
        let connections = list(plan, "connections");
        let drops = connections
            .iter()
            .filter(|c| c["kind"] == "drop" && c["floor"] == f["id"]);
        let drops: Vec<Value> = drops.map(|c| c["outline"].clone()).collect();
        for ring in outlines(f, "holes")
            .iter()
            .chain(&outlines(&json!({"o": drops}), "o"))
        {
            g.fill(ring, |g, n| (g.on[n], g.fall[n]) = (false, true));
        }
        // The floor's cut away over stairs and ramps that climb to it.
        for c in connections.iter().filter(|c| c["upper"] == f["id"]) {
            if let Some(parts) = parts_of(plan, c) {
                let ring = outline_points(&parts.footprint);
                g.fill(&ring, |g, n| g.on[n] = false);
            }
        }
        for wall in beside(plan, f).flat_map(|g| list(g, "walls")) {
            g.block_wall(wall);
        }
        for [a, b] in list(f, "doors").iter().filter_map(leaf_line) {
            g.block(a, b);
        }
        Some(g)
    }

    /// Changes the cells whose middles are in a ring.
    fn fill(&mut self, ring: &[Point], mut to: impl FnMut(&mut Self, usize)) {
        for j in 0..self.h {
            let z = self.z0 + j as f64 + 0.5;
            let mut xs: Vec<f64> = (0..ring.len())
                .map(|n| (ring[n], ring[(n + 1) % ring.len()]))
                .filter(|(a, b)| (a[1] > z) != (b[1] > z))
                .map(|(a, b)| a[0] + (z - a[1]) * (b[0] - a[0]) / (b[1] - a[1]))
                .collect();
            xs.sort_by(f64::total_cmp);
            for pair in xs.as_chunks::<2>().0 {
                let from = (pair[0] - self.x0 - 0.5).ceil().max(0.) as usize;
                let past = ((pair[1] - self.x0 - 0.5).floor() + 1.).clamp(0., self.w as f64);
                for i in from..past as usize {
                    to(self, j * self.w + i);
                }
            }
        }
    }

    /// Blocks the ways a wall's in: all of it but its doorways, archways and gaps.
    fn block_wall(&mut self, w: &Value) {
        let length = wall_length(w);
        let ways = list(w, "openings").iter().filter(|o| is_way(o));
        let mut open: Vec<[f64; 2]> = ways
            .map(|o| [num(o, "along"), num(o, "along") + num(o, "width")])
            .collect();
        open.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut at = 0.;
        for [a, b] in open.into_iter().chain([[length, length]]) {
            if a > at {
                for [p, q] in stretches(w, at, a) {
                    self.block(p, q);
                }
            }
            at = b.max(at);
        }
    }

    /// Blocks the ways between cells that the line from `p` to `q` crosses.
    fn block(&mut self, p: Point, q: Point) {
        let (x0, z0) = (self.x0, self.z0);
        let mid = |i: usize, j: usize| [x0 + i as f64 + 0.5, z0 + j as f64 + 0.5];
        let span = |k: usize, from: f64, most: usize| {
            let lo = (p[k].min(q[k]) - from).floor() - 1.;
            let hi = (p[k].max(q[k]) - from).floor() + 2.;
            lo.clamp(0., most as f64) as usize..hi.clamp(0., most as f64) as usize
        };
        for j in span(1, z0, self.h) {
            for i in span(0, x0, self.w) {
                if crosses(p, q, mid(i, j), mid(i + 1, j)) {
                    self.east[j * self.w + i] = true;
                }
                if crosses(p, q, mid(i, j), mid(i, j + 1)) {
                    self.south[j * self.w + i] = true;
                }
            }
        }
    }

    fn cell(&self, p: Point) -> Option<usize> {
        let (i, j) = ((p[0] - self.x0).floor(), (p[1] - self.z0).floor());
        (i >= 0. && j >= 0. && i < self.w as f64 && j < self.h as f64)
            .then(|| j as usize * self.w + i as usize)
    }

    fn stood(&self, p: Point) -> Option<usize> {
        self.cell(p).filter(|n| self.on[*n])
    }

    /// The cell stood on at `p`, or else the nearest one beside it, so a point by an edge that
    /// falls in a cell judged off still finds the floor it's on.
    fn stood_near(&self, p: Point) -> Option<usize> {
        if let Some(n) = self.stood(p) {
            return Some(n);
        }
        let near = [-1., 0., 1.]
            .into_iter()
            .flat_map(|dz| [-1., 0., 1.].map(|dx| [p[0] + dx, p[1] + dz]));
        let gap = |n: usize| {
            let m = self.middle(n);
            (m[0] - p[0]).hypot(m[1] - p[1])
        };
        near.filter_map(|q| self.stood(q))
            .min_by(|a, b| gap(*a).total_cmp(&gap(*b)))
    }

    fn middle(&self, n: usize) -> Point {
        let (i, j) = (n % self.w, n / self.w);
        [self.x0 + i as f64 + 0.5, self.z0 + j as f64 + 0.5]
    }

    /// The ways out of a cell that nothing blocks: the cell each goes to, or where that'd be.
    fn ways(&self, n: usize) -> impl Iterator<Item = (Option<usize>, Point)> {
        let (i, j) = (n % self.w, n / self.w);
        let [x, z] = self.middle(n);
        // A cell that's stood on is never at the grid's edge.
        [
            (!self.east[n], i + 1 < self.w, n + 1, [x + 1., z]),
            (i > 0 && !self.east[n - 1], i > 0, n.wrapping_sub(1), [x - 1., z]),
            (!self.south[n], j + 1 < self.h, n + self.w, [x, z + 1.]),
            (
                j > 0 && !self.south[n.wrapping_sub(self.w).min(self.on.len() - 1)],
                j > 0,
                n.wrapping_sub(self.w),
                [x, z - 1.],
            ),
        ]
        .into_iter()
        .filter(|(open, ..)| *open)
        .map(|(_, there, to, p)| (there.then_some(to), p))
    }
}

/// Where a step goes.
#[derive(Clone, Copy, PartialEq)]
enum Step {
    Cell(usize, usize),
    Outside,
    Nowhere,
}

type Unreached<'a> = (&'a Value, String, Option<Part>, Option<Point>);

/// The floors nothing reaches, and the spaces on others shut off from the rest. Stairs in `broken`
/// don't count.
fn unreached<'a>(plan: &'a Value, broken: &[usize]) -> Vec<Unreached<'a>> {
    let grids: Vec<Grid> = list(plan, "floors")
        .iter()
        .filter_map(|f| Grid::of(plan, f))
        .collect();
    let y = |k: usize| num(grids[k].floor, "y");
    let grounded: Vec<bool> = grids.iter().map(|g| at_ground(plan, g.floor)).collect();
    let outside = |k: usize| if grounded[k] { Step::Outside } else { Step::Nowhere };
    // Where a step off floor k's own cells lands.
    let landing = |k: usize, p: Point| {
        if let Some(n) = grids[k].stood(p) {
            return Step::Cell(k, n);
        }
        if grids[k].cell(p).is_some_and(|n| grids[k].fall[n]) {
            let under = (0..grids.len())
                .filter(|m| y(*m) < y(k))
                .filter_map(|m| Some((m, grids[m].stood(p)?)))
                .max_by(|a, b| y(a.0).total_cmp(&y(b.0)));
            // With no floor under it, a hole at the ground's height is a courtyard.
            return under.map_or_else(|| outside(k), |(m, n)| Step::Cell(m, n));
        }
        (0..grids.len())
            .filter(|m| *m != k && (y(*m) - y(k)).abs() <= STEP_FT)
            .find_map(|m| Some(Step::Cell(m, grids[m].stood(p)?)))
            .unwrap_or_else(|| outside(k))
    };
    let steps = |k: usize, n: usize| -> Vec<Step> {
        grids[k]
            .ways(n)
            .map(|(to, p)| match to.filter(|to| grids[k].on[*to]) {
                Some(to) => Step::Cell(k, to),
                None => landing(k, p),
            })
            .collect()
    };
    // Stairs and ramps that work join the cell at their foot and those past their tops.
    let mut links: HashMap<(usize, usize), Vec<(usize, usize)>> = HashMap::new();
    for (n, c) in list(plan, "connections").iter().enumerate() {
        let on = |key: &str| grids.iter().position(|g| g.floor["id"] == c[key]);
        let (Some(lower), Some(upper)) = (on("lower"), on("upper")) else {
            continue;
        };
        let Some(parts) = parts_of(plan, c).filter(|_| !broken.contains(&n)) else {
            continue;
        };
        let ends = ends_of(&parts, grids[lower].floor);
        let Some(foot) = grids[lower].stood_near(ends.foot) else {
            continue;
        };
        for top in ends.exits.iter().filter_map(|p| grids[upper].stood_near(*p)) {
            links.entry((lower, foot)).or_default().push((upper, top));
            links.entry((upper, top)).or_default().push((lower, foot));
        }
    }
    let mut seen: Vec<Vec<bool>> = grids.iter().map(|g| vec![false; g.on.len()]).collect();
    let mut queue: VecDeque<(usize, usize)> = VecDeque::new();
    for k in (0..grids.len()).filter(|k| grounded[*k]) {
        for n in (0..grids[k].on.len()).filter(|n| grids[k].on[*n]) {
            if steps(k, n).contains(&Step::Outside) {
                seen[k][n] = true;
                queue.push_back((k, n));
            }
        }
    }
    while let Some((k, n)) = queue.pop_front() {
        let walked = steps(k, n).into_iter().filter_map(|s| match s {
            Step::Cell(k, n) => Some((k, n)),
            _ => None,
        });
        let climbed = links.get(&(k, n)).into_iter().flatten().copied();
        for (k, n) in walked.chain(climbed) {
            if grids[k].on[n] && !seen[k][n] {
                seen[k][n] = true;
                queue.push_back((k, n));
            }
        }
    }
    let mut out = vec![];
    for (g, seen) in grids.iter().zip(&mut seen) {
        if g.floor.get("passage").is_some() {
            continue;
        }
        let name = floor_name(g.floor);
        if !seen.contains(&true) {
            let text =
                format!("Nothing reaches floor {name}: no way in from outside, stairs, a ramp or a passage.");
            out.push((g.floor, text, None, None));
            continue;
        }
        for start in 0..g.on.len() {
            if !g.on[start] || seen[start] {
                continue;
            }
            let mut cells = vec![start];
            seen[start] = true;
            let mut at = 0;
            while at < cells.len() {
                for to in g.ways(cells[at]).filter_map(|(to, _)| to) {
                    if g.on[to] && !seen[to] {
                        seen[to] = true;
                        cells.push(to);
                    }
                }
                at += 1;
            }
            if cells.len() < LEAST_CELLS {
                continue;
            }
            // Named by the room drawn round its middle, where there is one.
            let count = cells.len() as f64;
            let centre = [0, 1].map(|k| cells.iter().map(|n| g.middle(*n)[k]).sum::<f64>() / count);
            let gap = |p: Point| (p[0] - centre[0]).hypot(p[1] - centre[1]);
            let middles = cells.iter().map(|n| g.middle(*n));
            let middle = middles
                .min_by(|a, b| gap(*a).total_cmp(&gap(*b)))
                .unwrap_or(centre);
            let room = room_at(g.floor, middle);
            let what = room
                .and_then(|k| g.floor["rooms"][k]["name"].as_str())
                .map_or(format!("A space of {count} sq ft"), |name| {
                    format!("The room {name}")
                });
            let text = format!("{what} on floor {name} has no way in.");
            out.push((g.floor, text, room.map(Part::Room), Some(middle)));
        }
    }
    out
}

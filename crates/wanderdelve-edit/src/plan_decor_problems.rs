//! What's wrong with what's on a plan's floors, for its list of problems (`plan_problems`):
//! objects and candles floating, objects in walls or in the way, places with more kinds of light than the lighting can
//! draw, and spaces set pitch dark that the day gets into. Rules as the old browser editor's
//! `problems.js` has them. A light an object of its own gives isn't counted.

use crate::json::list;
use crate::plan_moves::{WAYS, ends_of, floor_name, parts_of};
use crate::plan_stories::thickness;
use crate::plan_tools::Part;
use crate::plan_walls::Point;
use serde_json::Value;
use wanderdelve_ground::{
    Placement, PlanEdge, Structure, StructureFloor, StructureLooks, StructureObject, StructureWall,
    outline_points, wall_height,
};
use wanderdelve_render::lighting::{crowding::crowded_of, sources::fixture_sources};
use wanderdelve_render::structures::ambient::{Open, spaces};
use wanderdelve_render::structures::cuts::{Hole, Recipes, cuts_in, holes_in};
use wanderdelve_render::structures::walls::{Line, in_polygon};

/// An object reaching within this of a wall's face is in it to that face, feet.
const SKIN_FT: f64 = 1. / 12.;
/// How near what holds an object up has to be, feet.
const SUPPORT_FT: f64 = 0.3;
/// How far round a doorway's middle, or a stair's foot or top, has to be clear, feet.
const CLEAR_FT: f64 = 1.;
/// An object lower than this over its floor is in the way there, and a passage this near the
/// floor's height crosses it, feet.
const STEP_FT: f64 = 1.5;

/// Something wrong: what it is, the floor it's on by its place in the plan, and what and where.
pub(crate) type Trouble = (String, Option<usize>, Option<Part>, Option<Point>);

/// What's wrong with what's on plan `plan`'s floors.
pub(crate) fn decor_trouble(
    plan: &Value,
    looks: Option<&'static StructureLooks>,
    recipes: Recipes<'_>,
) -> Vec<Trouble> {
    let Ok(mut s) = serde_json::from_value::<Structure>(plan.clone()) else {
        return vec![];
    };
    s.wear(looks);
    let mut out = object_trouble(plan, &s, looks, recipes);
    out.extend(candles_floating(plan, &s));
    out.extend(crowded(&s));
    out.extend(not_dark(plan, &s));
    out
}

/// An object as it stands in the plan.
struct Stood<'a> {
    o: &'a StructureObject,
    /// Its foot's and its top's heights.
    low: f64,
    high: f64,
    /// How far from its middle it reaches.
    reach: f64,
}

impl<'a> Stood<'a> {
    /// One that stands in the way, or None for one that can be walked through, or a door's leaf,
    /// which hangs in its wall.
    fn of(f: &StructureFloor, o: &'a StructureObject) -> Option<Self> {
        let foot = o.footprint.as_ref().filter(|p| p.open == 0.)?;
        if o.opening.is_some() || o.kind == "door" {
            return None;
        }
        let corners = foot.outlines.iter().flatten().map(|p| p[0].hypot(p[1]));
        let reach = match foot.rect[..] {
            [w, d] => w.hypot(d) / 2.,
            _ => corners.fold(foot.circle, f64::max),
        };
        let low = f.y + o.up;
        Some(Self {
            o,
            low,
            high: low + o.height.unwrap_or(0.) * o.scale,
            reach: reach * o.scale,
        })
    }

    /// Whether it's at `p`, or within `gap` ft of there.
    fn covers(&self, p: Point, gap: f64) -> bool {
        let d = [p[0] - self.o.at[0], p[1] - self.o.at[1]];
        let Some(foot) = self.o.footprint.as_ref() else {
            return false;
        };
        if d[0].hypot(d[1]) > self.reach + gap {
            return false;
        }
        let (s, c) = self.o.yaw.sin_cos();
        let [x, z] = [d[0] * c - d[1] * s, d[0] * s + d[1] * c];
        let k = self.o.scale;
        if foot.circle > 0. {
            return x.hypot(z) < foot.circle * k + gap;
        }
        if !foot.outlines.is_empty() {
            return foot.outlines.iter().any(|ring| {
                let ring: Vec<Point> = ring.iter().map(|p| p.map(|v| v * k)).collect();
                let near = |n: usize| {
                    let side = PlanEdge::new(ring[n], ring[(n + 1) % ring.len()], 0.);
                    along(&side, 0.25).any(|q| (q[0] - x).hypot(q[1] - z) < gap)
                };
                in_polygon(&ring, [x, z]) || gap > 0. && (0..ring.len()).any(near)
            });
        }
        let [w, deep] = foot.rect[..] else { return false };
        x.abs() < w * k / 2. + gap && z.abs() < deep * k / 2. + gap
    }
}

/// Places along an edge, `step` ft apart or less, both ends among them.
fn along(e: &PlanEdge, step: f64) -> impl Iterator<Item = Point> + '_ {
    let steps = (e.length / step).ceil().max(1.) as usize;
    (0..=steps).map(move |k| e.point_at(k as f64 / steps as f64))
}

fn edge(w: &StructureWall) -> PlanEdge {
    PlanEdge::new(w.from, w.to, w.arc)
}

fn on_areas(f: &StructureFloor, p: Point) -> bool {
    f.areas.iter().any(|a| in_polygon(&outline_points(a), p))
}

fn object_trouble(
    plan: &Value,
    s: &Structure,
    looks: Option<&'static StructureLooks>,
    recipes: Recipes<'_>,
) -> Vec<Trouble> {
    let passage = |n: usize| plan["floors"][n].get("passage").is_some();
    let floors: Vec<(usize, &StructureFloor)> = s
        .floors
        .iter()
        .enumerate()
        .filter(|(n, _)| !passage(*n))
        .collect();
    let mut all: Vec<(usize, usize, Stood)> = vec![];
    for (n, f) in &floors {
        let stood = f.objects.iter().enumerate();
        all.extend(stood.filter_map(|(k, o)| Some((*n, k, Stood::of(f, o)?))));
    }
    let ends = slope_ends(plan);
    let mut out = vec![];
    for (at, (n, k, o)) in all.iter().enumerate() {
        let f = &s.floors[*n];
        let others = || {
            all.iter()
                .enumerate()
                .filter(|(m, _)| *m != at)
                .map(|(_, a)| &a.2)
        };
        let over = floors.iter().filter(|(_, g)| g.y > f.y);
        let over = over.min_by(|a, b| a.1.y.total_cmp(&b.1.y));
        let ceiling = over.map_or(f.y + f.height, |(m, g)| {
            g.y - thickness(plan, &plan["floors"][*m], looks)
        });
        let held = (o.low - f.y).abs() <= SUPPORT_FT && on_areas(f, o.o.at)
            || (o.high - ceiling).abs() <= SUPPORT_FT
            || others().any(|p| (p.high - o.low).abs() <= SUPPORT_FT && p.covers(o.o.at, 0.))
            || others().any(|p| p.low < o.high && p.high > o.low && p.covers(o.o.at, SUPPORT_FT))
            || f.walls.iter().filter(|w| !w.rail).any(|w| by_wall(s, f, w, o));
        let mut wrong = vec![];
        if !held {
            wrong.push("floats, with nothing under it, no wall behind it and no ceiling over it");
        }
        let holes = holes_in(o.o, recipes);
        let into: Vec<Depth> = f
            .walls
            .iter()
            .filter_map(|w| into_wall(s, f, w, o, &holes))
            .collect();
        if into.contains(&Depth::Through) {
            wrong.push("goes right through a wall and out of its other side");
        } else if !into.is_empty() {
            wrong.push("reaches into a wall");
        }
        if o.low <= f.y + STEP_FT {
            let crosses = |m: usize, g: &StructureFloor| {
                passage(m) && (g.y - f.y).abs() <= STEP_FT && on_areas(g, o.o.at)
            };
            if doorways(f).any(|p| o.covers(p, CLEAR_FT)) {
                wrong.push("stands in a doorway, in the way through it");
            } else if ends.iter().any(|(id, p)| *id == f.id && o.covers(*p, CLEAR_FT)) {
                wrong.push("stands at the foot or top of stairs or a ramp, in the way");
            } else if s.floors.iter().enumerate().any(|(m, g)| crosses(m, g)) {
                wrong.push("stands across a passage, in the way");
            }
        }
        let name = floor_name(&plan["floors"][*n]);
        out.extend(wrong.into_iter().map(|why| {
            let text = format!("An object on floor {name} {why}.");
            (text, Some(*n), Some(Part::Object(*k)), Some(o.o.at))
        }));
    }
    out
}

/// Candles with no floor, object or wall's top under them. The other kinds of light bring their own
/// bracket, chain or stand.
fn candles_floating(plan: &Value, s: &Structure) -> Vec<Trouble> {
    let stood: Vec<Stood> = s
        .floors
        .iter()
        .flat_map(|f| f.objects.iter().filter_map(move |o| Stood::of(f, o)))
        .collect();
    let mut out = vec![];
    for (n, f) in s.floors.iter().enumerate() {
        for (k, l) in f.lights.iter().enumerate().filter(|(_, l)| l.kind == "candle") {
            let foot = f.y + l.up;
            let on_wall = |w: &StructureWall| {
                (f.y + wall_height(f, w) - foot).abs() <= SUPPORT_FT
                    && along(&edge(w), 0.5)
                        .any(|q| (q[0] - l.at[0]).hypot(q[1] - l.at[1]) <= s.wall_thickness(w) / 2.)
            };
            // An object's height is to its highest part, so a candle may stand lower on it.
            let on_object = |o: &Stood| o.low <= foot && foot <= o.high + SUPPORT_FT && o.covers(l.at, 0.);
            let held = l.up.abs() <= SUPPORT_FT && on_areas(f, l.at)
                || stood.iter().any(on_object)
                || f.walls.iter().filter(|w| !w.rail).any(on_wall);
            if !held {
                let name = floor_name(&plan["floors"][n]);
                let text = format!(
                    "A candle on floor {name} floats, with nothing under it. Stand it on something, or make it a light that hangs."
                );
                out.push((text, Some(n), Some(Part::Light(k)), Some(l.at)));
            }
        }
    }
    out
}

/// Whether a wall holds object `o` up: it's against it, or on its top.
fn by_wall(s: &Structure, f: &StructureFloor, w: &StructureWall, o: &Stood) -> bool {
    let top = (f.y + wall_height(f, w) - o.low).abs() <= SUPPORT_FT;
    let half = s.wall_thickness(w) / 2.;
    along(&edge(w), 0.5)
        .any(|q| o.covers(q, half + SUPPORT_FT) || top && (q[0] - o.o.at[0]).hypot(q[1] - o.o.at[1]) <= half)
}

#[derive(Clone, Copy, PartialEq)]
enum Depth {
    Face,
    Through,
}

/// How far object `o` is into a wall, if it is, where neither an opening nor one of its own
/// `holes`, which cut the wall away, leaves it room.
fn into_wall(
    s: &Structure,
    f: &StructureFloor,
    w: &StructureWall,
    o: &Stood,
    holes: &[Hole],
) -> Option<Depth> {
    let e = edge(w);
    if w.rail || e.length < 1e-6 || o.low >= f.y + wall_height(f, w) || o.high <= f.y {
        return None;
    }
    let half = s.wall_thickness(w) / 2.;
    let cuts = cuts_in(holes, &Line::of(w), half);
    let open = |at: f64| {
        let in_cut = cuts.iter().any(|c| at >= c.from - 0.25 && at <= c.to + 0.25);
        in_cut
            || w.openings.iter().any(|g| {
                let floor = s.floors.iter().find(|f| f.id == g.floor);
                let low = floor.map_or(f.y, |f| f.y) + g.sill;
                let beside = at >= g.along - 0.25 && at <= g.along + g.width + 0.25;
                beside && low < o.high && low + g.height > o.low
            })
    };
    let steps = (e.length / 0.25).ceil().max(1.) as usize;
    let mut found = None;
    for t in (0..=steps).map(|k| k as f64 / steps as f64) {
        let q = e.point_at(t);
        let [a, b] = [t - 0.01, t + 0.01].map(|t| e.point_at(t.clamp(0., 1.)));
        let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-9);
        let out = [(b[1] - a[1]) / l, (a[0] - b[0]) / l];
        let face = |side: f64| [0, 1].map(|k| q[k] + out[k] * side * (half - SKIN_FT));
        match [1., -1.].map(|side| o.covers(face(side), 0.)) {
            [true, true] => return Some(Depth::Through),
            [false, false] => {}
            _ if open(t * e.length) => {}
            _ => found = Some(Depth::Face),
        }
    }
    found
}

/// The middles of a floor's doorways, archways and gaps.
fn doorways(f: &StructureFloor) -> impl Iterator<Item = Point> + '_ {
    f.walls.iter().filter(|w| !w.rail).flat_map(|w| {
        let e = edge(w);
        let ways = w.openings.iter().filter(|o| WAYS.contains(&o.kind.as_str()));
        ways.map(move |o| e.point_at((o.along + o.width / 2.) / e.length.max(1e-9)))
    })
}

/// The foot and tops of the stairs and ramps, each with the floor it's on.
fn slope_ends(plan: &Value) -> Vec<(String, Point)> {
    let mut out = vec![];
    for c in list(plan, "connections") {
        let lower = list(plan, "floors").iter().find(|f| f["id"] == c["lower"]);
        let (Some(lower), Some(parts)) = (lower, parts_of(plan, c)) else {
            continue;
        };
        let on = |key: &str| c[key].as_str().unwrap_or_default().to_owned();
        let ends = ends_of(&parts, lower);
        out.push((on("lower"), ends.foot));
        out.extend(ends.exits.iter().map(|p| (on("upper"), *p)));
    }
    out
}

/// Where more kinds of light reach one place than the lighting has channels for.
fn crowded(s: &Structure) -> Option<Trouble> {
    let here = Placement {
        id: "here".into(),
        structure: String::new(),
        at: [0.; 3],
        turn: 0.,
        tiles: vec![],
    };
    let lights: Vec<_> = fixture_sources(&here, s, 1.)
        .into_iter()
        .map(|light| (light, None))
        .collect();
    let borrowed = crowded_of(&lights);
    let [x, _, z] = lights[borrowed.first()?.0].0.at;
    let many = match borrowed.len() {
        1 => "A light looks".to_owned(),
        n => format!("{n} lights look"),
    };
    let text = format!(
        "{many} like those beside, as more kinds of light reach there than can be drawn. Take some out, or make some the same."
    );
    Some((text, None, None, Some([x, z])))
}

/// Spaces set pitch dark that are open to outside.
fn not_dark(plan: &Value, s: &Structure) -> Vec<Trouble> {
    let mut out = vec![];
    for space in spaces(s).into_iter().filter(|x| x.level == "pitch-dark") {
        let Some(why) = space.open.map(|open| match open {
            Open::Outdoors => "a side of it's open to outside, so it's as light as outside",
            Open::Aperture => "it has a window, door or gap to outside, so it's dim at its darkest",
        }) else {
            continue;
        };
        let Some(n) = s.floors.iter().position(|f| f.id == space.floor) else {
            continue;
        };
        let f = &plan["floors"][n];
        let name = floor_name(f);
        let place = match space.room {
            None => format!("Floor {name}"),
            Some(k) => {
                let called = f["rooms"][k]["name"].as_str();
                let called = called.map_or_else(|| (k + 1).to_string(), str::to_owned);
                format!("Room {called} on floor {name}")
            }
        };
        let text = format!("{place} is set pitch dark, but {why}.");
        out.push((text, Some(n), space.room.map(Part::Room), None));
    }
    out
}

//! Moving a plan's floors, and the stairs, ramps and passages between them, a port of the old
//! browser editor's `moving.js` and `passages.js`. Sliding a floor or turning it a quarter rewrites
//! its own points. Its stairs and ramps stay where they are, and say what's wrong once they no
//! longer join it. A plan's anchor is its main entrance, on its ground floor's edge.

use crate::json::list;
use crate::plan_shapes::{outlines, set};
use crate::plan_walls::{Point, Wall, number, on_grid};
use serde_json::{Value, json};
use wanderdelve_ground::{SlopeShape, StructureConnection, StructureFloor, StructureLooks, slope_parts};
use wanderdelve_render::structures::walls::in_polygon;

/// How near another floor's height or wall tops a floor snaps to them, feet.
const RISE_SNAP_FT: f64 = 1.5;
/// How much room over stairs another floor has to leave, feet.
const HEADROOM_FT: f64 = 6.;
/// How narrow and how wide a new flight can be, feet.
const SLOPE_WIDTH_FT: (f64, f64) = (5., 100.);
/// The steepest stairs and ramps climb, degrees.
pub const STEEPEST_DEG: f64 = 50.;
/// How far in from a flight's foot, or out past its exits, it has to have floor, feet.
const NUDGE_FT: f64 = 0.5;
/// How near its ground floor's edge an entrance has to be, feet.
const ENTRANCE_FT: f64 = 1.;
/// The openings a passage joins.
pub const WAYS: [&str; 3] = ["doorway", "archway", "gap"];
/// How high a passage's walls stand over its higher doorway, feet.
const PASSAGE_WALL_FT: f64 = 10.;
/// How steep a passage climbs where there's room, degrees.
const PASSAGE_DEG: f64 = 35.;

fn num(v: &Value, key: &str) -> f64 {
    v[key].as_f64().unwrap_or(0.)
}
fn point(v: &Value) -> Option<Point> {
    Some([v[0].as_f64()?, v[1].as_f64()?])
}
fn at_key(v: &Value, key: &str) -> Point {
    point(&v[key]).unwrap_or_default()
}
fn json_point(p: Point) -> Value {
    json!(p.map(number))
}
fn length(a: Point, b: Point) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}
fn middle(a: Point, b: Point) -> Point {
    [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.]
}

/// The floor `id` of a plan.
pub fn floor<'a>(plan: &'a Value, id: &str) -> Option<&'a Value> {
    list(plan, "floors").iter().find(|f| f["id"] == id)
}

/// A floor's name, or its id where it has none.
pub fn floor_name(f: &Value) -> &str {
    let word = |k: &str| f[k].as_str().filter(|s| !s.is_empty());
    word("name").or(word("id")).unwrap_or_default()
}

/// Whether a plan is a ship's, whose anchor is its waterline's middle.
pub fn is_ship(plan: &Value) -> bool {
    plan["kind"] == "ship"
}

fn bounds(points: impl IntoIterator<Item = Point>) -> Option<[f64; 4]> {
    points.into_iter().fold(None, |b, [x, z]| {
        let [x0, z0, x1, z1] = b.unwrap_or([x, z, x, z]);
        Some([x0.min(x), z0.min(z), x1.max(x), z1.max(z)])
    })
}

/// The box round a floor's areas, walls and pieces, [x0, z0, x1, z1].
pub fn floor_bounds(f: &Value) -> Option<[f64; 4]> {
    let mut points: Vec<Point> = outlines(f, "areas").into_iter().flatten().collect();
    for w in list(f, "walls") {
        points.extend([at_key(w, "from"), at_key(w, "to")]);
    }
    for p in list(f, "pieces") {
        points.extend(crate::plan_shapes::piece_ring(p).unwrap_or_default());
    }
    bounds(points)
}

/// A floor's middle, on the 1 ft grid.
pub fn floor_middle(f: &Value) -> Point {
    floor_bounds(f).map_or([0., 0.], |[x0, z0, x1, z1]| on_grid(middle([x0, z0], [x1, z1])))
}

/// How a floor moves: turned quarters clockwise seen from above round `about`, then slid.
#[derive(Clone, Copy, Default, Debug)]
pub struct Move {
    /// Feet along x, up and along z.
    pub by: [f64; 3],
    pub turns: i32,
    pub about: Point,
}

impl Move {
    pub fn point(&self, [x, z]: Point) -> Point {
        let (mut u, mut v) = (x - self.about[0], z - self.about[1]);
        for _ in 0..self.turns.rem_euclid(4) {
            (u, v) = (-v, u);
        }
        [
            self.about[0] + u + self.by[0] + 0.,
            self.about[1] + v + self.by[2] + 0.,
        ]
    }

    fn pair(&self, v: &mut Value) {
        if let Some(p) = point(v) {
            let [x, z] = self.point(p);
            v[0] = number(x);
            v[1] = number(z);
        }
    }

    fn ring(&self, v: &mut Value) {
        for c in v.as_array_mut().into_iter().flatten() {
            self.pair(c);
        }
    }
}

fn each<'a>(v: &'a mut Value, key: &str) -> impl Iterator<Item = &'a mut Value> {
    v.get_mut(key).and_then(Value::as_array_mut).into_iter().flatten()
}

/// Moves floor `id` of a plan, with what's on it, the drops through it and the passage ends on it.
pub fn move_floor(plan: &mut Value, id: &str, how: Move) {
    for f in each(plan, "floors").filter(|f| f["id"] == id) {
        f["y"] = number(num(f, "y") + how.by[1]);
        for p in each(f, "pieces") {
            if let Ok([x0, z0, x1, z1]) = serde_json::from_value::<[f64; 4]>(p["rect"].clone()) {
                let (a, b) = (how.point([x0, z0]), how.point([x1, z1]));
                let sides = [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])];
                p["rect"] = json!(sides.map(number));
            }
            if let Some(c) = p.get_mut("circle") {
                how.pair(c);
            }
            if let Some(o) = p.get_mut("outline") {
                how.ring(o);
            }
        }
        for key in ["lines", "walls"] {
            for w in each(f, key) {
                how.pair(&mut w["from"]);
                how.pair(&mut w["to"]);
            }
        }
        for key in ["areas", "holes"] {
            for ring in each(f, key) {
                how.ring(ring);
            }
        }
        for r in each(f, "rooms") {
            how.ring(&mut r["outline"]);
        }
        for o in each(f, "objects") {
            how.pair(&mut o["at"]);
            if how.turns != 0 {
                let yaw = num(o, "yaw") - how.turns as f64 * std::f64::consts::FRAC_PI_2;
                o["yaw"] = number((yaw * 1000.).round() / 1000.);
            }
        }
        for l in each(f, "lights") {
            how.pair(&mut l["at"]);
            if how.turns != 0 && (l.get("yaw").is_some() || l["kind"] == "sconce") {
                l["yaw"] = number((num(l, "yaw") - 90. * how.turns as f64).rem_euclid(360.));
            }
        }
    }
    for c in each(plan, "connections") {
        if c["kind"] == "drop" && c["floor"] == id {
            how.ring(&mut c["outline"]);
        }
        if c["kind"] == "passage" {
            for end in ["from", "to"] {
                if c[end]["floor"] == id {
                    how.pair(&mut c[end]["at"]);
                }
            }
        }
    }
}

/// Puts a plan's anchor, its main entrance, at `to` on floor `ground`, its ground floor from then
/// on, by moving everything else. Gives how far it all moved.
pub fn anchor_at(plan: &mut Value, to: Point, ground: &str) -> [f64; 3] {
    let y = floor(plan, ground).map_or(0., |f| num(f, "y"));
    let by = [-to[0] + 0., -y + 0., -to[1] + 0.];
    let how = Move {
        by,
        ..Default::default()
    };
    let ids: Vec<String> = list(plan, "floors")
        .iter()
        .filter_map(|f| Some(f["id"].as_str()?.to_owned()))
        .collect();
    for id in &ids {
        move_floor(plan, id, how);
    }
    for c in each(plan, "connections") {
        for key in ["foot", "head", "landing", "centre"] {
            if let Some(p) = c.get_mut(key) {
                how.pair(p);
            }
        }
    }
    for r in each(plan, "roofs") {
        how.ring(&mut r["outline"]);
        r["y"] = number(num(r, "y") + by[1]);
    }
    plan["ground"] = json!(ground);
    by
}

/// Moves floor `id` as it's slid or turned by an author: the ground floor takes its entrance with
/// it, so the rest move the other way about it. Gives how far the anchor's move shifted everything.
pub fn slide_floor(plan: &mut Value, id: &str, by: [f64; 3], turns: i32) -> [f64; 3] {
    let Some(f) = floor(plan, id) else { return [0.; 3] };
    let about = floor_middle(f);
    let how = Move { by, turns, about };
    move_floor(plan, id, how);
    if plan["ground"] == id && !is_ship(plan) {
        anchor_at(plan, how.point([0., 0.]), id)
    } else {
        [0.; 3]
    }
}

/// The nearest point to one on a floor's edge.
#[derive(Clone, Copy, Debug)]
pub struct Edge {
    pub at: Point,
    /// The way out of the floor there.
    pub out: Point,
    pub gap: f64,
}

pub fn edge_near(f: &Value, p: Point) -> Option<Edge> {
    let areas = outlines(f, "areas");
    let inside = |p: Point| areas.iter().any(|a| in_polygon(a, p));
    let mut best: Option<(Edge, Point)> = None;
    for ring in &areas {
        for n in 0..ring.len() {
            let (a, b) = (ring[n], ring[(n + 1) % ring.len()]);
            let side = Wall::along(a, b, 0.);
            let l = length(a, b);
            if l == 0. {
                continue;
            }
            let (gap, t) = side.near(p);
            if best.is_none_or(|(e, _)| gap < e.gap) {
                let at = side.edge().point_at(t);
                let way = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
                let out = [way[1], -way[0]];
                best = Some((Edge { at, out, gap }, way));
            }
        }
    }
    best.map(|(mut e, _)| {
        // Outlines run either way round, so out is whichever side isn't the floor.
        if inside([e.at[0] + e.out[0] * 0.25, e.at[1] + e.out[1] * 0.25]) {
            e.out = e.out.map(|v| -v);
        }
        e
    })
}

/// A plan's main entrance, where its anchor is on the edge of its ground floor.
pub fn entrance(plan: &Value) -> Option<Edge> {
    let ground = floor(plan, plan["ground"].as_str()?)?;
    edge_near(ground, [0., 0.]).filter(|e| e.gap <= ENTRANCE_FT)
}

/// Where the entrance goes for a pointer at `p`: the grid point nearest the ground floor's edge
/// there, if the pointer's within `reach` of it.
pub fn doorstep(plan: &Value, p: Point, reach: f64) -> Option<Point> {
    let ground = floor(plan, plan["ground"].as_str()?)?;
    let [x, z] = edge_near(ground, p).filter(|e| e.gap <= reach)?.at;
    [x.floor(), x.ceil()]
        .into_iter()
        .flat_map(|x| [z.floor(), z.ceil()].map(|z| [x, z]))
        .filter_map(|q| Some((q, edge_near(ground, q)?.gap)))
        .filter(|(_, gap)| *gap <= ENTRANCE_FT)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(q, _)| q)
}

/// The middle of a floor's south edge, on the 1 ft grid.
pub fn south_middle(f: &Value) -> Option<Point> {
    let areas = outlines(f, "areas");
    let [x0, _, x1, z1] = bounds(areas.iter().flatten().copied())?;
    let x = ((x0 + x1) / 2.).round();
    let z = areas
        .iter()
        .flat_map(|r| (0..r.len()).map(|n| (r[n], r[(n + 1) % r.len()])))
        .filter(|(a, b)| (a[0] - x) * (b[0] - x) <= 0. && a[0] != b[0])
        .map(|(a, b)| a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0]))
        .fold(f64::NEG_INFINITY, f64::max);
    Some([x, if z.is_finite() { z.round() } else { z1.round() }])
}

/// Puts the entrance of a plan that hasn't got one at the middle of its ground floor's south edge.
/// Gives how far everything moved.
pub fn find_entrance(plan: &mut Value) -> [f64; 3] {
    if is_ship(plan) || entrance(plan).is_some() {
        return [0.; 3];
    }
    let ground = plan["ground"].as_str().unwrap_or_default().to_owned();
    match floor(plan, &ground).and_then(south_middle) {
        Some(at) => anchor_at(plan, at, &ground),
        None => [0.; 3],
    }
}

/// How high floor `id` goes when it's dragged to `y`: to another floor's height, or to sit on its
/// walls with `thickness` under it, where that's near.
pub fn rise_snapped(plan: &Value, id: &str, y: f64, thickness: f64) -> f64 {
    list(plan, "floors")
        .iter()
        .filter(|f| f["id"] != id)
        .flat_map(|f| {
            let walls = list(f, "walls")
                .iter()
                .filter_map(|w| w["height"].as_f64())
                .fold(num(f, "height"), f64::max);
            [num(f, "y"), num(f, "y") + walls + thickness]
        })
        .filter(|t| (t - y).abs() <= RISE_SNAP_FT)
        .min_by(|a, b| (a - y).abs().total_cmp(&(b - y).abs()))
        .unwrap_or_else(|| y.round())
}

/// The floor stairs from floor `lower` climb to: the lowest over it.
pub fn floor_over<'a>(plan: &'a Value, lower: &str) -> Option<&'a Value> {
    let y = num(floor(plan, lower)?, "y");
    list(plan, "floors")
        .iter()
        .filter(|f| num(f, "y") > y && f.get("passage").is_none())
        .min_by(|a, b| num(a, "y").total_cmp(&num(b, "y")))
}

fn easy(kind: &str) -> f64 {
    if kind == "ramp" { 25f64 } else { 35. }.to_radians()
}
/// The least run a rise climbs in, on the grid.
fn least_run(rise: f64) -> f64 {
    (rise / STEEPEST_DEG.to_radians().tan() - 1e-9).ceil()
}
const EIGHTH: f64 = std::f64::consts::FRAC_PI_4;
/// The least eighths of a turn a spiral climbs a rise in, at its middle radius.
fn least_sweep(rise: f64, radius: f64) -> f64 {
    (least_run(rise) / (EIGHTH * radius) - 1e-9).ceil().max(1.)
}

/// How far apart a switchback's flights go along `side`: an even number of feet where that's square
/// to the grid, so its landing's middle is on it and the flights run straight.
fn even(apart: f64, side: Point) -> f64 {
    if side.iter().any(|v| v.abs() < 1e-9) {
        (apart / 2.).ceil() * 2.
    } else {
        apart
    }
}

/// How new stairs or a ramp climb.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Climb {
    Straight,
    Switchback,
    Spiral,
}

/// New stairs or a ramp (`kind`) from floor `lower` to the floor over it, drawn from `a` to `b`: a
/// spiral's middle out to its edge, or another's bottom edge, climbing square to it toward the
/// middle of the floor over it.
pub fn new_slope(
    plan: &Value,
    lower: &str,
    a: Point,
    b: Point,
    kind: &str,
    climb: Climb,
) -> Result<Value, String> {
    let low = floor(plan, lower).ok_or("Pick a floor to climb from.")?;
    let high = floor_over(plan, lower)
        .ok_or("There's no floor over this one to climb to. Make one, or slide one up, first.")?;
    let rise = num(high, "y") - num(low, "y");
    let mut out = json!({"kind": kind, "lower": low["id"], "upper": high["id"], "rail": true});
    if climb == Climb::Spiral {
        let outer = length(a, b).round().min(100.);
        if outer < 3. {
            return Err("Drag a spiral out at least 3 ft from its middle.".into());
        }
        let inner = (outer / 4.).floor();
        let mid = (inner + outer) / 2.;
        let sweep = (rise / easy(kind).tan() / (EIGHTH * mid)).ceil();
        out["shape"] = json!("spiral");
        out["centre"] = json_point(a);
        out["inner"] = number(inner);
        out["outer"] = number(outer);
        out["start"] = json!(0);
        out["sweep"] = number(sweep.max(least_sweep(rise, mid)).min(32.));
        return Ok(out);
    }
    let across = length(a, b);
    let width = across.round().clamp(SLOPE_WIDTH_FT.0, SLOPE_WIDTH_FT.1);
    let foot = on_grid(middle(a, b));
    // North, for a click.
    let mut way = if across > 0. {
        [-(b[1] - a[1]) / across, (b[0] - a[0]) / across]
    } else {
        [0., -1.]
    };
    let over = floor_middle(high);
    if way[0] * (over[0] - foot[0]) + way[1] * (over[1] - foot[1]) < 0. {
        way = way.map(|v| -v);
    }
    let on = |from: Point, way: Point, by: f64| on_grid([from[0] + way[0] * by, from[1] + way[1] * by]);
    out["width"] = number(width);
    out["foot"] = json_point(foot);
    if climb == Climb::Straight {
        out["head"] = json_point(on(foot, way, (rise / easy(kind).tan()).ceil()));
        return Ok(out);
    }
    let side = if across > 0. {
        [(b[0] - a[0]) / across, (b[1] - a[1]) / across]
    } else {
        [1., 0.]
    };
    let width = even(width, side);
    let head = on(foot, side, width);
    let run = (rise / 2. / easy(kind).tan()).ceil();
    out["width"] = number(width);
    out["shape"] = json!("switchback");
    out["head"] = json_point(head);
    out["landing"] = json_point(on(middle(foot, head), way, run + width));
    Ok(out)
}

/// Stairs or a ramp, with the floors they join, as the game reads them.
fn slope(plan: &Value, c: &Value) -> Option<(StructureConnection, StructureFloor, StructureFloor)> {
    if !matches!(c["kind"].as_str(), Some("stairs" | "ramp")) {
        return None;
    }
    let read = |key: &str| serde_json::from_value(floor(plan, c[key].as_str()?)?.clone()).ok();
    Some((
        serde_json::from_value(c.clone()).ok()?,
        read("lower")?,
        read("upper")?,
    ))
}

/// The parts stairs or a ramp is made of.
pub fn parts_of(plan: &Value, c: &Value) -> Option<SlopeShape> {
    let (c, lower, upper) = slope(plan, c)?;
    Some(slope_parts(&c, &lower, &upper))
}

/// How steep stairs or a ramp climbs, degrees.
pub fn steepness(plan: &Value, c: &Value) -> Option<f64> {
    let (c, lower, upper) = slope(plan, c)?;
    if c.shape == "spiral" {
        let run = c.sweep.abs() * EIGHTH * (c.inner + c.outer) / 2.;
        return Some((upper.y - lower.y).atan2(run).to_degrees());
    }
    let flights = slope_parts(&c, &lower, &upper).flights;
    flights
        .iter()
        .map(|f| f.rise.atan2(length(f.foot, f.head)).to_degrees())
        .reduce(f64::max)
}

/// What stairs or a ramp drags by.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Grip {
    Head,
    Landing,
    Start,
    End,
    Inner,
    Outer,
}

/// A picked slope's grips, each from one point to another at a height, the same point for a dot.
pub fn slope_grips(plan: &Value, c: &Value) -> Vec<(Grip, f64, [Point; 2])> {
    let Some((s, lower, upper)) = slope(plan, c) else {
        return vec![];
    };
    let parts = slope_parts(&s, &lower, &upper);
    if s.shape == "spiral" {
        let at = |eighths: f64, r: f64| {
            let (sin, cos) = (eighths * EIGHTH).sin_cos();
            [s.centre[0] + r * cos, s.centre[1] + r * sin]
        };
        let radial = |e: f64| [at(e, s.inner), at(e, s.outer)];
        let dot = |r: f64| [at(s.start - 1., r); 2];
        return vec![
            (Grip::Start, lower.y, radial(s.start)),
            (Grip::End, upper.y, radial(s.start + s.sweep)),
            (Grip::Inner, lower.y, dot(s.inner)),
            (Grip::Outer, lower.y, dot(s.outer)),
        ];
    }
    let mut out = vec![(Grip::Head, upper.y, parts.exits[0])];
    if s.shape == "switchback" {
        let step = &parts.steps[0];
        let corner = |n: usize| [step.outline[n][0], step.outline[n][1]];
        out.push((Grip::Landing, step.top, [corner(2), corner(3)]));
    }
    out
}

/// Stairs or a ramp with a grip dragged to `p`, on the grid and never steeper than walkers climb.
pub fn slope_dragged(plan: &Value, c: &Value, grip: Grip, p: Point) -> Value {
    let Some((s, lower, upper)) = slope(plan, c) else {
        return c.clone();
    };
    let rise = upper.y - lower.y;
    let mut out = c.clone();
    let way_to = |from: Point, to: Point| {
        let l = length(from, to).max(1e-9);
        [(to[0] - from[0]) / l, (to[1] - from[1]) / l]
    };
    let along = |from: Point, way: Point| ((p[0] - from[0]) * way[0] + (p[1] - from[1]) * way[1]).round();
    let on = |from: Point, way: Point, by: f64| on_grid([from[0] + way[0] * by, from[1] + way[1] * by]);
    match (s.shape.as_str(), grip) {
        ("switchback", Grip::Landing) => {
            let mid = middle(s.foot, s.head);
            let way = way_to(mid, s.landing);
            let reach = along(mid, way).max(s.width + least_run(rise / 2.));
            out["landing"] = json_point(on(mid, way, reach));
        }
        ("switchback", _) => {
            let mid = middle(s.foot, s.head);
            let (way, far) = (way_to(mid, s.landing), length(mid, s.landing));
            let side = way_to(s.foot, s.head);
            let head = on(s.foot, side, even(along(s.foot, side).max(s.width), side));
            out["head"] = json_point(head);
            out["landing"] = json_point(on(middle(s.foot, head), way, far));
        }
        ("spiral", Grip::Inner | Grip::Outer) => {
            let r = length(s.centre, p).round();
            let (mut inner, mut outer) = (s.inner, s.outer);
            if grip == Grip::Inner {
                inner = r.min(outer - 2.).max(0.);
            } else {
                outer = r.max(inner + 2.).clamp(3., 100.);
            }
            let least = least_sweep(rise, (inner + outer) / 2.);
            out["inner"] = number(inner);
            out["outer"] = number(outer);
            out["sweep"] = number(s.sweep.signum() * s.sweep.abs().max(least).min(32.));
        }
        ("spiral", _) => {
            // To the eighth nearest the pointer and nearest where it was, so it winds past a turn.
            let was = if grip == Grip::Start {
                s.start
            } else {
                s.start + s.sweep
            };
            let mut to = ((p[1] - s.centre[1]).atan2(p[0] - s.centre[0]) / EIGHTH).round();
            to += 8. * ((was - to) / 8.).round();
            let sweep = if grip == Grip::Start {
                s.start + s.sweep - to
            } else {
                to - s.start
            };
            if (least_sweep(rise, (s.inner + s.outer) / 2.)..=32.).contains(&sweep.abs()) {
                out["sweep"] = number(sweep);
                if grip == Grip::Start {
                    out["start"] = number(to.rem_euclid(8.));
                }
            }
        }
        _ => {
            let way = way_to(s.foot, s.head);
            out["head"] = json_point(on(s.foot, way, along(s.foot, way).max(least_run(rise))));
        }
    }
    out
}

pub(crate) fn on_area(f: &Value, p: Point) -> bool {
    outlines(f, "areas").iter().any(|a| in_polygon(a, p))
}
fn on_floor(f: &Value, p: Point) -> bool {
    on_area(f, p) && !outlines(f, "holes").iter().any(|h| in_polygon(h, p))
}
fn centroid(points: &[Vec<f64>]) -> Point {
    let n = points.len().max(1) as f64;
    [0, 1].map(|k| points.iter().map(|p| p[k]).sum::<f64>() / n)
}

/// Where stairs or a ramp are stepped onto and off.
pub(crate) struct SlopeEnds {
    /// On the floor at its foot, where that's there.
    pub foot: Point,
    /// Just past each of its ways off at the top.
    pub exits: Vec<Point>,
}

pub(crate) fn ends_of(parts: &SlopeShape, lower: &Value) -> SlopeEnds {
    let ring: Vec<Point> = parts.footprint.iter().map(|p| [p[0], p[1]]).collect();
    let mid = centroid(&parts.footprint);
    let start = parts
        .flights
        .first()
        .map_or_else(|| centroid(&parts.steps[0].outline), |f| f.foot);
    let d = length(mid, start).max(1e-9);
    let nudged = |by: f64| [0, 1].map(|k| start[k] + (start[k] - mid[k]) * by / d);
    let feet = [-NUDGE_FT, NUDGE_FT].map(nudged);
    let foot = feet.into_iter().find(|p| on_area(lower, *p)).unwrap_or(feet[0]);
    let exits = parts.exits.iter().map(|[a, b]| {
        let (m, d) = (middle(*a, *b), length(*a, *b).max(1e-9));
        let n = [(a[1] - b[1]) * NUDGE_FT / d, (b[0] - a[0]) * NUDGE_FT / d];
        let sides = [[m[0] + n[0], m[1] + n[1]], [m[0] - n[0], m[1] - n[1]]];
        let out = sides.into_iter().find(|p| !in_polygon(&ring, *p));
        out.unwrap_or(sides[0])
    });
    SlopeEnds {
        foot,
        exits: exits.collect(),
    }
}

/// What's wrong with each of a plan's stairs, ramps and passages as its floors stand, by index:
/// those that don't start on their lower floor or step off onto their upper one, don't climb,
/// climb too steeply, or pass through another floor.
pub fn connection_trouble(plan: &Value, thickness: &dyn Fn(&Value) -> f64) -> Vec<(usize, String)> {
    let trouble = |c: &Value| -> Option<String> {
        if c["kind"] == "passage" {
            let written = passage_written(plan, c);
            return written.map_or_else(Some, |w| w.problem);
        }
        if !matches!(c["kind"].as_str(), Some("stairs" | "ramp")) {
            return None;
        }
        let ends = [&c["lower"], &c["upper"]].map(|id| floor(plan, id.as_str().unwrap_or_default()));
        let [Some(lower), Some(upper)] = ends else {
            return Some("joins a floor the plan hasn't got".into());
        };
        if num(upper, "y") <= num(lower, "y") {
            return Some("doesn't climb: its upper floor isn't over its lower one".into());
        }
        if steepness(plan, c).is_none_or(|d| d.is_nan() || d > STEEPEST_DEG + 1e-9) {
            return Some(format!("climbs steeper than {STEEPEST_DEG}°"));
        }
        let parts = parts_of(plan, c)?;
        let ends = ends_of(&parts, lower);
        if !on_area(lower, ends.foot) {
            return Some(format!("doesn't start on its lower floor, {}", floor_name(lower)));
        }
        if !ends.exits.iter().all(|p| on_area(upper, *p)) {
            let name = floor_name(upper);
            return Some(format!("doesn't step off onto its upper floor, {name}"));
        }
        let mut spots: Vec<(Point, f64)> = vec![];
        for f in &parts.flights {
            let steps = length(f.foot, f.head).ceil().max(2.);
            for k in 1..steps as usize {
                let t = k as f64 / steps;
                let at = |k: usize| f.foot[k] + (f.head[k] - f.foot[k]) * t;
                spots.push(([at(0), at(1)], f.low + f.rise * t));
            }
        }
        spots.extend(parts.steps.iter().map(|s| (centroid(&s.outline), s.top)));
        let through = list(plan, "floors").iter().find(|f| {
            f["id"] != lower["id"]
                && f["id"] != upper["id"]
                && spots.iter().any(|(p, h)| {
                    let y = num(f, "y");
                    *h > y - thickness(f) && *h < y + HEADROOM_FT && on_floor(f, *p)
                })
        });
        through.map(|f| format!("passes through floor {}", floor_name(f)))
    };
    list(plan, "connections")
        .iter()
        .enumerate()
        .filter_map(|(n, c)| Some((n, trouble(c)?)))
        .collect()
}

/// A doorway, archway or gap, by the floor it opens onto.
pub struct Doorway<'a> {
    pub floor: &'a Value,
    pub width: f64,
    pub middle: Point,
}

/// Every way through a wall onto a plan's floors, those a floor beside one keeps for it too.
pub fn doorways(plan: &Value) -> Vec<Doorway<'_>> {
    let mut out = vec![];
    for keeper in list(plan, "floors") {
        for w in list(keeper, "walls") {
            let Ok(wall) = Wall::read(w) else { continue };
            let e = wall.edge();
            for o in list(w, "openings") {
                let onto = o["floor"].as_str().or(keeper["id"].as_str());
                let kind = o["kind"].as_str().unwrap_or_default();
                if let Some(f) = onto.and_then(|id| floor(plan, id))
                    && WAYS.contains(&kind)
                {
                    let width = num(o, "width");
                    out.push(Doorway {
                        floor: f,
                        width,
                        middle: e.point_at((num(o, "along") + width / 2.) / e.length.max(1e-9)),
                    });
                }
            }
        }
    }
    out
}

/// What a passage writes out: floors and stairs the game walks as any others.
pub struct Written {
    floors: Vec<Value>,
    connections: Vec<Value>,
    /// What's wrong with it that moving its floors may clear.
    pub problem: Option<String>,
}

/// A rectangle's corners, from the middle of one end to the middle of the other.
fn strip(a: Point, b: Point, width: f64) -> [Point; 4] {
    let l = length(a, b).max(1e-9);
    let [x, z] = [(b[1] - a[1]) / l * width / 2., -(b[0] - a[0]) / l * width / 2.];
    [
        [a[0] - x, a[1] - z],
        [b[0] - x, b[1] - z],
        [b[0] + x, b[1] + z],
        [a[0] + x, a[1] + z],
    ]
}

/// What passage `c` writes out, or why it can't be.
pub fn passage_written(plan: &Value, c: &Value) -> Result<Written, String> {
    let all = doorways(plan);
    let end = |key: &str| {
        let at = at_key(&c[key], "at");
        all.iter()
            .filter(|d| d.floor["id"] == c[key]["floor"] && length(d.middle, at) <= 1.)
            .min_by(|a, b| length(a.middle, at).total_cmp(&length(b.middle, at)))
            .ok_or("has lost one of its doorways")
    };
    let (from, to) = (end("from")?, end("to")?);
    let (low, high) = if num(from.floor, "y") <= num(to.floor, "y") {
        (from, to)
    } else {
        (to, from)
    };
    let (a, b) = (low.middle, high.middle);
    let (y, l) = (num(low.floor, "y"), length(a, b));
    if l < 1. {
        return Err("joins two doorways at one spot".into());
    }
    let width = low.width.min(high.width);
    let rise = num(high.floor, "y") - y;
    let run = if rise > 0. {
        (rise / PASSAGE_DEG.to_radians().tan()).ceil().min(l.floor())
    } else {
        0.
    };
    if rise > 0. && rise.atan2(run).to_degrees() > STEEPEST_DEG + 1e-9 {
        return Err(format!(
            "would climb steeper than {STEEPEST_DEG}° in the room it has"
        ));
    }
    let u = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
    // Between its doorways it should run outside every floor about its heights, theirs too.
    let beside: Vec<_> = list(plan, "floors")
        .iter()
        .filter(|f| {
            let (at, thick) = (num(f, "y"), f["thickness"].as_f64().unwrap_or(1.));
            f.get("passage").is_none() && at - thick < y + rise + PASSAGE_WALL_FT && at + PASSAGE_WALL_FT > y
        })
        .collect();
    let through = (2..((l - 1.).max(0.) * 2.).ceil() as usize).any(|k| {
        let t = k as f64 / 2.;
        beside
            .iter()
            .any(|f| on_area(f, [a[0] + u[0] * t, a[1] + u[1] * t]))
    });
    let foot = on_grid([b[0] - u[0] * run, b[1] - u[1] * run]);
    let head = on_grid(b);
    let flat = if rise > 0. { foot } else { head };
    let mut out = Written {
        floors: vec![],
        connections: vec![],
        problem: through.then(|| "runs through a floor: move the floors apart, or join doorways that face each other across a gap".into()),
    };
    let id = &c["id"];
    let bridged = length(a, flat) >= 1. || rise == 0.;
    if bridged {
        let sides = strip(a, b, width).map(|p| json_point(on_grid(p)));
        let area = strip(a, flat, width).map(|p| json_point(on_grid(p)));
        out.floors.push(json!({
            "id": id, "name": "passage", "passage": id, "y": number(y),
            "height": number(rise + PASSAGE_WALL_FT), "theme": "plain", "areas": [area],
            "walls": [{"from": sides[0], "to": sides[1]}, {"from": sides[2], "to": sides[3]}],
        }));
    }
    if rise > 0. {
        out.connections.push(json!({
            "kind": "stairs", "passage": id, "lower": if bridged { id } else { &low.floor["id"] },
            "upper": high.floor["id"], "foot": json_point(foot), "head": json_point(head),
            "width": number(width),
        }));
    }
    Ok(out)
}

/// Writes a plan's passages out again, so they follow the floors they join.
pub fn write_passages(plan: &mut Value) {
    let made = |v: &Value| v.get("passage").is_some();
    let connections = list(plan, "connections").to_vec();
    if !connections.iter().any(|c| c["kind"] == "passage" || made(c))
        && !list(plan, "floors").iter().any(made)
    {
        return;
    }
    let mut kept: Vec<Value> = connections.into_iter().filter(|c| !made(c)).collect();
    if let Some(floors) = plan["floors"].as_array_mut() {
        floors.retain(|f| !made(f));
    }
    for c in kept.clone().iter().filter(|c| c["kind"] == "passage") {
        if let Ok(w) = passage_written(plan, c) {
            if let Some(floors) = plan["floors"].as_array_mut() {
                floors.extend(w.floors);
            }
            kept.extend(w.connections);
        }
    }
    set(plan, "connections", kept);
}

/// A new passage between two doorways, each by its floor and its middle.
pub fn new_passage(plan: &Value, from: (&str, Point), to: (&str, Point)) -> Result<Value, String> {
    let taken = |id: &str| {
        ["floors", "connections"]
            .iter()
            .any(|k| list(plan, k).iter().any(|v| v["id"] == id))
    };
    let id = (1..)
        .map(|n| format!("passage{n}"))
        .find(|id| !taken(id))
        .expect("there's always another number");
    let end = |(floor, at): (&str, Point)| json!({"floor": floor, "at": json_point(on_grid(at))});
    let c = json!({"kind": "passage", "id": id, "from": end(from), "to": end(to)});
    passage_written(plan, &c).map_err(|why| format!("A passage there {why}."))?;
    Ok(c)
}

/// Writes a changed plan out: its floors, the passages between them, and the entrance of a ground
/// floor that's just got its first shape. `before` is the plan as it was. Gives how far everything
/// moved to put the anchor on that entrance.
pub fn write_plan(
    plan: &mut Value,
    before: &Value,
    looks: Option<&'static StructureLooks>,
) -> Result<[f64; 3], String> {
    crate::plan_shapes::settle(plan, looks)?;
    let shaped = |p: &Value| {
        let ground = p["ground"].as_str().and_then(|id| floor(p, id));
        ground.is_some_and(|f| !list(f, "areas").is_empty())
    };
    let moved = if shaped(plan) && !shaped(before) {
        find_entrance(plan)
    } else {
        [0.; 3]
    };
    write_passages(plan);
    Ok(moved)
}

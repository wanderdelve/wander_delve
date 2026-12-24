//! A floor shaped from pieces, a port of the old browser editor's `shaping.js`: rectangles, circles
//! and outlines, each added, cut or made a hole, and lines, every wall the floor has. Written out
//! from them are its areas, holes and walls, which the game reads.
//!
//! A run of edge round a circle stays an arc, and corners land on the 1 ft grid. A change to the
//! pieces puts a line along each stretch of edge it makes or moves and takes away those along
//! stretches it does away with, so the edge has walls until they're taken away, and those taken
//! away stay away.

use crate::json::list;
use crate::plan_hull::Within;
use crate::plan_walls::{Point, Wall, number, on_grid, same, walls_of};
use serde_json::{Value, json};
use std::f64::consts::{PI, TAU};
use wanderdelve_ground::{PlanEdge, StructureLooks, outline_points};
use wanderdelve_render::structures::{
    shapes::{difference, intersection, rings, twice_area},
    walls::{in_polygon, left_of},
};

const EPS: f64 = 1e-6;
/// How far a circle's straight runs stray inside it while it's joined, feet.
const SAG_FT: f64 = 0.01;
/// How near a line a point has to be to be on it, feet.
const ON_FT: f64 = 0.05;
/// What's left of a line any shorter is dropped, feet.
const SHORTEST_FT: f64 = 0.5;
/// How finely a wall is looked along for where it's off its floor, feet.
const LOOK_FT: f64 = 0.5;
/// How far off its floor's edge a wall can stand and still be on it, feet.
const OFF_FT: f64 = 0.1;

type Circle = [f64; 3];
type Ring = Vec<Point>;
/// An outline's corners, each [x, z], or [x, z, arc] for an arc to the next.
pub type Outline = Vec<Vec<f64>>;

fn read<T: serde::de::DeserializeOwned>(v: &Value) -> Result<T, String> {
    serde_json::from_value(v.clone()).map_err(|e| e.to_string())
}

/// What's wrong with an outline without enough corners.
pub(crate) const FEW_CORNERS: &str = "give at least three corners in feet, or two with a curve between them";

/// Whether an outline has enough corners to go round something: three, or two where an edge curves.
pub(crate) fn has_corners(outline: &[Vec<f64>]) -> bool {
    let curves = outline.iter().any(|c| c.get(2).is_some_and(|arc| *arc != 0.));
    outline.len() >= if curves { 2 } else { 3 } && outline.iter().all(|c| (2..=3).contains(&c.len()))
}

/// A piece's outline as points.
pub fn piece_ring(piece: &Value) -> Result<Vec<Point>, String> {
    let points = if let Some(v) = piece.get("rect") {
        let [x, z, u, w]: [f64; 4] = read(v)?;
        vec![[x, z], [u, z], [u, w], [x, w]]
    } else if let Some(v) = piece.get("circle") {
        let [x, z, r]: Circle = read(v)?;
        if !(0.01..=10000.).contains(&r) {
            return Err("invalid circle radius".into());
        }
        let n = ((PI / (1. - SAG_FT / r).max(-1.).acos()).ceil() as usize).max(16);
        (0..n)
            .map(|i| {
                let (s, c) = (TAU * i as f64 / n as f64).sin_cos();
                [x + r * c, z + r * s]
            })
            .collect()
    } else {
        let outline: Outline = read(&piece["outline"])?;
        if !has_corners(&outline) {
            return Err(FEW_CORNERS.into());
        }
        outline_points(&outline)
    };
    if points.iter().flatten().any(|n| n.abs() > 1e5) || twice_area(&points).abs() < EPS {
        return Err("invalid floor piece".into());
    }
    Ok(points)
}

/// How far round a circle from one point to another, radians, the short way.
fn turn_round([x, z, _]: Circle, a: Point, b: Point) -> f64 {
    let angle = |p: Point| (p[1] - z).atan2(p[0] - x);
    let d = angle(b) - angle(a);
    d - TAU * (d / TAU).round()
}

struct RingEdge {
    from: Point,
    to: Point,
    circle: Option<usize>,
    /// Radians round its circle.
    turn: f64,
}

/// Whether straight edges a-b and b-c run on along one line.
fn runs_on(a: Point, b: Point, c: Point) -> bool {
    ((b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])).abs() < EPS
}

/// A joined ring as an outline, its corners put by `snap`: runs round one of the circles as arcs, and straight
/// runs along one line as one edge.
fn outline_of(ring: &[Point], circles: &[Circle], snap: impl Fn(Point) -> Point) -> Outline {
    let n = ring.len();
    let circle_of = |a: Point, b: Point| {
        circles.iter().position(|&[x, z, r]| {
            let on = |p: Point| ((p[0] - x).hypot(p[1] - z) - r).abs() < 2. * SAG_FT + EPS;
            on(a) && on(b) && (b[0] - a[0]).hypot(b[1] - a[1]) < r
        })
    };
    let raw: Vec<RingEdge> = (0..n)
        .map(|k| {
            let (from, to) = (ring[k], ring[(k + 1) % n]);
            let circle = circle_of(from, to);
            RingEdge {
                from,
                to,
                circle,
                turn: circle.map_or(0., |c| turn_round(circles[c], from, to)),
            }
        })
        .collect();
    // Start where a run begins, so none wraps past the end.
    let start = (0..n)
        .find(|&k| raw[k].circle.is_none() || raw[k].circle != raw[(k + n - 1) % n].circle)
        .unwrap_or(0);
    let mut merged: Vec<RingEdge> = Vec::new();
    for k in 0..n {
        let e = &raw[(start + k) % n];
        match merged.last_mut() {
            Some(last) if e.circle.is_some() && last.circle == e.circle => {
                last.to = e.to;
                last.turn += e.turn;
            }
            _ => merged.push(RingEdge { ..*e }),
        }
    }
    // A whole circle is two half arcs, as an outline can't start and end at one corner.
    if let [whole] = merged.as_slice()
        && let Some(c) = whole.circle
    {
        let [x, z, r] = circles[c];
        let a = (whole.from[1] - z).atan2(whole.from[0] - x) + whole.turn / 2.;
        let mid = [x + r * a.cos(), z + r * a.sin()];
        let half = |from, to| RingEdge {
            from,
            to,
            circle: Some(c),
            turn: whole.turn / 2.,
        };
        merged = vec![half(whole.from, mid), half(mid, whole.to)];
    }
    let mut out: Vec<(Point, Point, f64)> = Vec::new();
    for e in merged {
        let (from, to) = (snap(e.from), snap(e.to));
        if same(from, to) {
            continue;
        }
        let arc = (e.turn.to_degrees() * 1000.).round() / 1000.;
        if let Some((a, b, last_arc)) = out.last_mut()
            && arc == 0.
            && *last_arc == 0.
            && same(*b, from)
            && runs_on(*a, *b, to)
        {
            *b = to;
            continue;
        }
        out.push((from, to, arc));
    }
    if out.len() > 1 {
        let (a, b, arc) = out[out.len() - 1];
        let (from, to, first) = out[0];
        if arc == 0. && first == 0. && same(b, from) && runs_on(a, b, to) {
            out[0].0 = a;
            out.pop();
        }
    }
    out.into_iter()
        .map(|(p, _, arc)| {
            if arc == 0. {
                p.to_vec()
            } else {
                vec![p[0], p[1], arc]
            }
        })
        .collect()
}

/// The areas and holes `pieces` write out: the adds less the cuts, in order, and the holes out of
/// what's left last, but those walked on as floor. A ship's floor is cut to the room `within` its hull.
pub fn shaped(pieces: &[Value], within: Option<&Within>) -> Result<(Vec<Outline>, Vec<Outline>), String> {
    let (mut shape, mut holes): (Vec<Ring>, Vec<Ring>) = Default::default();
    let mut circles = vec![];
    for piece in pieces {
        let mut points = piece_ring(piece)?;
        if twice_area(&points) < 0. {
            points.reverse();
        }
        if let Some(c) = piece.get("circle") {
            circles.push(read::<Circle>(c)?);
        }
        match piece["op"].as_str() {
            // Walked on as floor, it's no hole in the areas.
            Some("hole") if walkable(piece) => {}
            Some("hole") => holes.push(points),
            Some("cut") => shape = rings(&difference(&shape, &[points])),
            Some("add") => {
                shape.push(points);
                shape = rings(&difference(&shape, &[]));
            }
            _ => return Err("a floor piece adds, cuts or makes a hole".into()),
        }
    }
    if let Some(within) = within {
        shape = rings(&intersection(&shape, &within.region));
    }
    let snap = |p| within.map_or_else(|| on_grid(p), |w| w.snapped(p));
    let (mut areas, mut cuts) = (vec![], vec![]);
    for polygon in difference(&shape, &holes) {
        for (k, ring) in polygon.iter().enumerate() {
            let outline = outline_of(ring, &circles, snap);
            let round = outline.len() == 2 && outline.iter().all(|c| c.len() == 3);
            if outline.len() >= 3 || round {
                if k == 0 { &mut areas } else { &mut cuts }.push(outline);
            }
        }
    }
    Ok((areas, cuts))
}

fn edges_of(outline: &Outline) -> Vec<Wall> {
    (0..outline.len())
        .map(|n| {
            let (a, b) = (&outline[n], &outline[(n + 1) % outline.len()]);
            Wall::along([a[0], a[1]], [b[0], b[1]], a.get(2).copied().unwrap_or(0.))
        })
        .collect()
}

/// The stretches of edge round a floor of `pieces`. Holes are for stairs and drops through the
/// floor, so their edges aren't among them, nor are those along a ship's hull.
fn edge_stretches(pieces: &[Value], within: Option<&Within>) -> Result<Vec<Wall>, String> {
    let solid: Vec<Value> = pieces.iter().filter(|p| p["op"] != "hole").cloned().collect();
    let (areas, holes) = shaped(&solid, within)?;
    let edges = areas.iter().chain(&holes).flat_map(edges_of);
    Ok(edges
        .filter_map(|e| match within {
            Some(w) => w.walled(e),
            None => Some(e),
        })
        .collect())
}

fn same_arc(a: &Wall, b: &Wall) -> bool {
    same(a.from, b.from) && same(a.to, b.to) && (a.arc - b.arc).abs() < 1e-3
        || same(a.from, b.to) && same(a.to, b.from) && (a.arc + b.arc).abs() < 1e-3
}

/// How far along straight line `l` point `p` is, and how far off it, its ends running on.
fn on_line(l: &Wall, p: Point) -> (f64, f64) {
    let (dx, dz) = (l.to[0] - l.from[0], l.to[1] - l.from[1]);
    let length = dx.hypot(dz).max(EPS);
    let (x, z) = (p[0] - l.from[0], p[1] - l.from[1]);
    ((x * dx + z * dz) / length, (x * dz - z * dx).abs() / length)
}

/// Whether line `l` runs along all of stretch `w`.
fn covers(l: &Wall, w: &Wall) -> bool {
    if l.arc != 0. || w.arc != 0. {
        return l.arc != 0. && w.arc != 0. && same_arc(l, w);
    }
    let length = l.edge().length;
    [w.from, w.to].into_iter().all(|p| {
        let (along, off) = on_line(l, p);
        off < ON_FT && along >= -EPS && along <= length + EPS
    })
}

/// `lines` with what of them runs along `cutters` taken out. What's left keeps the line's settings.
fn without(mut lines: Vec<Wall>, cutters: &[Wall]) -> Vec<Wall> {
    for c in cutters {
        lines = lines
            .into_iter()
            .flat_map(|l| {
                if l.arc != 0. || c.arc != 0. {
                    let gone = l.arc != 0. && c.arc != 0. && same_arc(&l, c);
                    return if gone { vec![] } else { vec![l] };
                }
                let ((s, off), (t, far)) = (on_line(&l, c.from), on_line(&l, c.to));
                let length = l.edge().length;
                let (a, b) = (s.min(t).max(0.), s.max(t).min(length));
                if off >= ON_FT || far >= ON_FT || b - a < EPS {
                    return vec![l];
                }
                [(0., a), (b, length)]
                    .into_iter()
                    .filter(|(a, b)| b - a >= SHORTEST_FT)
                    .map(|(a, b)| Wall {
                        from: on_grid(l.edge().point_at(a / length)),
                        to: on_grid(l.edge().point_at(b / length)),
                        ..l.clone()
                    })
                    .collect()
            })
            .collect();
    }
    lines
}

fn walls(list: &[Value]) -> Result<Vec<Wall>, String> {
    list.iter().map(Wall::read).collect()
}

/// The lines a floor has once its edges or rails change from `was` to `now`: those along what's
/// gone go, and each new stretch gets one with `settings`.
fn followed(lines: Vec<Wall>, was: Vec<Wall>, now: Vec<Wall>, rail: bool) -> Vec<Wall> {
    let gone = without(was.clone(), &now);
    let mut made = without(without(now, &was), &lines);
    for w in &mut made {
        if rail {
            w.fields.insert("rail".into(), json!(true));
        }
    }
    let mut out = without(lines, &gone);
    out.extend(made);
    out
}

/// The stretches round the holes of `pieces` that have a rail.
fn rail_stretches(pieces: &[Value]) -> Result<Vec<Wall>, String> {
    let mut out = vec![];
    for p in pieces {
        if p["op"] == "hole" && p["rail"] == true {
            let mut solid = p.clone();
            solid["op"] = json!("add");
            let (areas, _) = shaped(&[solid], None)?;
            out.extend(areas.iter().flat_map(edges_of));
        }
    }
    Ok(out)
}

/// What a wall written out says as a line.
fn wall_line(w: &Value) -> Value {
    let mut out = json!({"from": w["from"], "to": w["to"]});
    for k in ["arc", "thickness", "rail"] {
        if let Some(v) = w.get(k) {
            out[k] = v.clone();
        }
    }
    if out.get("rail").is_none() && w["height"] == json!(crate::plan_walls::LOW_WALL_FT) {
        out["low"] = json!(true);
    }
    out
}

pub(crate) fn set(floor: &mut Value, key: &str, list: Vec<Value>) {
    if list.is_empty() {
        if let Some(f) = floor.as_object_mut() {
            f.remove(key);
        }
    } else {
        floor[key] = json!(list);
    }
}

/// Gives a floor drawn before it had pieces the pieces it's made of, and lines along every wall
/// that has none.
fn made_of_pieces(floor: &mut Value) -> Result<(), String> {
    if list(floor, "pieces").is_empty() {
        let mut pieces = vec![];
        for (key, op) in [("areas", "add"), ("holes", "hole")] {
            pieces.extend(
                list(floor, key)
                    .iter()
                    .map(|ring| json!({"op": op, "outline": ring})),
            );
        }
        floor["pieces"] = json!(pieces);
    }
    let mut lines = list(floor, "lines").to_vec();
    let drawn = walls(&lines)?;
    for w in list(floor, "walls") {
        let wall = Wall::read(w)?;
        if w.get("shared").is_none() && !drawn.iter().any(|l| covers(l, &wall)) {
            lines.push(wall_line(w));
        }
    }
    set(floor, "lines", lines);
    Ok(())
}

/// The outlines of the walkable holes among `pieces`: drawn open, but walked on as floor.
fn clear_of(pieces: &[Value], within: Option<&Within>) -> Result<Vec<Outline>, String> {
    let walkable: Vec<Value> = pieces
        .iter()
        .filter(|p| walkable(p))
        .map(|p| {
            let mut solid = p.clone();
            solid["op"] = json!("add");
            solid
        })
        .collect();
    if walkable.is_empty() {
        return Ok(Vec::new());
    }
    Ok(shaped(&walkable, within)?.0)
}

/// Whether floor piece `p` is a hole walked on as floor.
fn walkable(p: &Value) -> bool {
    p["op"] == "hole" && p["walkable"] == true
}

/// Writes out a floor's areas, holes and walls from its pieces and lines. One with no pieces keeps
/// the areas it has, and one with no lines its walls.
pub fn write_out(floor: &mut Value, within: Option<&Within>) -> Result<(), String> {
    if !list(floor, "pieces").is_empty() {
        let (areas, holes) = shaped(list(floor, "pieces"), within)?;
        let as_json = |outlines: Vec<Outline>| -> Vec<Value> {
            outlines
                .into_iter()
                .map(|o| {
                    o.into_iter()
                        .map(|c| c.into_iter().map(number).collect::<Value>())
                        .collect()
                })
                .collect()
        };
        floor["areas"] = json!(as_json(areas));
        set(floor, "holes", as_json(holes));
        set(floor, "clear", as_json(clear_of(list(floor, "pieces"), within)?));
    }
    if floor["lines"].is_array() {
        floor["walls"] = json!(walls_of(list(floor, "lines"), list(floor, "walls"))?);
    }
    Ok(())
}

/// Changes a floor's pieces or lines with `change`, the walls round its edge and its railed holes
/// following, and writes it out.
pub fn reshape(floor: &mut Value, change: impl FnOnce(&mut Value)) -> Result<(), String> {
    reshape_within(floor, None, change)
}

/// The same, for a ship's floor with the room `within` its hull.
pub fn reshape_within(
    floor: &mut Value,
    within: Option<&Within>,
    change: impl FnOnce(&mut Value),
) -> Result<(), String> {
    let mut made = floor.clone();
    made_of_pieces(&mut made)?;
    let before = made.clone();
    change(&mut made);
    let (was, now) = (list(&before, "pieces"), list(&made, "pieces"));
    if was != now {
        let lines = walls(list(&made, "lines"))?;
        let lines = followed(
            lines,
            edge_stretches(was, within)?,
            edge_stretches(now, within)?,
            false,
        );
        let lines = followed(lines, rail_stretches(was)?, rail_stretches(now)?, true);
        let lines = lines.iter().map(Wall::value).collect();
        set(&mut made, "lines", lines);
        if list(&made, "pieces").is_empty() {
            made["areas"] = json!([]);
            set(&mut made, "holes", vec![]);
            set(&mut made, "pieces", vec![]);
        }
    }
    if made.get("lines").is_none() {
        made["walls"] = json!([]);
    }
    write_out(&mut made, within)?;
    *floor = made;
    Ok(())
}

/// The line that runs along all of wall `w`.
pub fn line_along<'a>(floor: &'a Value, w: &Value) -> Option<&'a Value> {
    let w = Wall::read(w).ok()?;
    list(floor, "lines")
        .iter()
        .find(|l| Wall::read(l).is_ok_and(|l| covers(&l, &w)))
}

/// Takes the part of the lines along wall `w` away, for `change` to give back changed, if it does.
fn line_changed(floor: &mut Value, w: &Value, change: impl FnOnce(Wall) -> Option<Wall>) {
    let Ok(stretch) = Wall::read(w) else { return };
    let Some(mut part) = line_along(floor, w).and_then(|l| Wall::read(l).ok()) else {
        return;
    };
    (part.from, part.to, part.arc) = (stretch.from, stretch.to, stretch.arc);
    let Ok(lines) = walls(list(floor, "lines")) else {
        return;
    };
    let mut lines = without(lines, &[stretch]);
    lines.extend(change(part));
    set(floor, "lines", lines.iter().map(Wall::value).collect());
}

/// What a wall can be.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum WallKind {
    Full,
    Low,
    Rail,
}

impl WallKind {
    /// What wall `w`, written out, is.
    pub fn of(w: &Value) -> WallKind {
        if w["rail"] == true {
            WallKind::Rail
        } else if w["height"] == json!(crate::plan_walls::LOW_WALL_FT) {
            WallKind::Low
        } else {
            WallKind::Full
        }
    }
}

/// Takes wall `w` away. Its floor has to be changed through `reshape`, as with those below.
pub fn unwall(floor: &mut Value, w: &Value) {
    line_changed(floor, w, |_| None);
}

/// Makes wall `w` a `kind` of wall.
pub fn restyle(floor: &mut Value, w: &Value, kind: WallKind) {
    line_changed(floor, w, |mut part| {
        for k in ["rail", "low"] {
            part.fields.remove(k);
        }
        match kind {
            WallKind::Full => None,
            WallKind::Low => part.fields.insert("low".into(), json!(true)),
            WallKind::Rail => part.fields.insert("rail".into(), json!(true)),
        };
        Some(part)
    });
}

/// Makes wall `w` a curve, flat till it's bent, or straight again.
pub fn curve(floor: &mut Value, w: &Value, curved: bool) {
    line_changed(floor, w, |mut part| {
        part.arc = 0.;
        part.fields.remove("curved");
        if curved {
            part.fields.insert("curved".into(), json!(true));
        }
        Some(part)
    });
}

/// Bends wall `w` through point `p`.
pub fn bend(floor: &mut Value, w: &Value, p: Point) {
    line_changed(floor, w, |mut part| {
        part.arc = arc_through(part.from, part.to, p);
        part.fields.insert("curved".into(), json!(true));
        Some(part)
    });
}

/// The degrees a curve turns through to bulge through `p`: more than 0 bulging to the left of its
/// way, on the whole degree and short of a whole turn.
pub fn arc_through(from: Point, to: Point, p: Point) -> f64 {
    let chord = (to[0] - from[0]).hypot(to[1] - from[1]);
    if chord < EPS {
        return 0.;
    }
    let [lx, lz] = left_of([(to[0] - from[0]) / chord, (to[1] - from[1]) / chord]);
    let sag = (p[0] - (from[0] + to[0]) / 2.) * lx + (p[1] - (from[1] + to[1]) / 2.) * lz;
    let degrees = (4. * (2. * sag / chord).atan()).to_degrees().round() + 0.;
    degrees.clamp(-359., 359.)
}

/// A piece moved by [x, z] feet.
pub fn moved_piece(piece: &Value, [dx, dz]: Point) -> Value {
    let mut out = piece.clone();
    let shift = |v: &mut Value, by: f64| *v = number(v.as_f64().unwrap_or(0.) + by);
    for (key, pairs) in [("rect", 2), ("circle", 1)] {
        if out.get(key).is_some() {
            for n in 0..pairs {
                shift(&mut out[key][n * 2], dx);
                shift(&mut out[key][n * 2 + 1], dz);
            }
        }
    }
    for c in out
        .get_mut("outline")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        shift(&mut c[0], dx);
        shift(&mut c[1], dz);
    }
    out
}

/// What of a piece a handle moves.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Handle {
    /// Which of a rectangle's sides: x0 or x1, and z0 or z1.
    Sides(Option<usize>, Option<usize>),
    /// A circle's edge.
    Radius,
    /// An outline's corner.
    Corner(usize),
}

/// A piece's handles and where each is: a rectangle's corners and the middles of its edges, four
/// points round a circle's edge, and an outline's corners.
pub fn piece_handles(piece: &Value) -> Vec<(Handle, Point)> {
    if let Ok([x0, z0, x1, z1]) = read::<[f64; 4]>(&piece["rect"]) {
        let x = [(Some(0), x0), (None, (x0 + x1) / 2.), (Some(2), x1)];
        let z = [(Some(1), z0), (None, (z0 + z1) / 2.), (Some(3), z1)];
        return x
            .iter()
            .flat_map(|a| z.iter().map(move |b| (Handle::Sides(a.0, b.0), [a.1, b.1])))
            .filter(|(h, _)| *h != Handle::Sides(None, None))
            .collect();
    }
    if let Ok([x, z, r]) = read::<Circle>(&piece["circle"]) {
        return [[r, 0.], [0., r], [-r, 0.], [0., -r]]
            .map(|[dx, dz]| (Handle::Radius, [x + dx, z + dz]))
            .to_vec();
    }
    list(piece, "outline")
        .iter()
        .enumerate()
        .filter_map(|(n, c)| Some((Handle::Corner(n), [c[0].as_f64()?, c[1].as_f64()?])))
        .collect()
}

/// A piece with a handle dragged to `p`: a rectangle's sides stay 1 ft apart, and a circle's
/// radius is 1 ft or more.
pub fn resized_piece(piece: &Value, handle: Handle, p: Point) -> Value {
    let mut out = piece.clone();
    match handle {
        Handle::Sides(x, z) => {
            let Ok(mut r) = read::<[f64; 4]>(&piece["rect"]) else {
                return out;
            };
            for (side, to) in [(x, p[0]), (z, p[1])] {
                match side {
                    Some(n) if n < 2 => r[n] = to.min(r[n + 2] - 1.),
                    Some(n) => r[n] = to.max(r[n - 2] + 1.),
                    None => {}
                }
            }
            out["rect"] = json!(r.map(number));
        }
        Handle::Radius => {
            let Ok([x, z, _]) = read::<Circle>(&piece["circle"]) else {
                return out;
            };
            out["circle"][2] = number((p[0] - x).hypot(p[1] - z).round().max(1.));
        }
        Handle::Corner(n) => {
            if let Some(c) = out["outline"].get_mut(n) {
                c[0] = number(p[0]);
                c[1] = number(p[1]);
            }
        }
    }
    out
}

/// The pieces that hold `p`, the latest first.
pub fn pieces_at(floor: &Value, p: Point) -> Vec<usize> {
    let pieces = list(floor, "pieces");
    (0..pieces.len())
        .rev()
        .filter(|&k| piece_ring(&pieces[k]).is_ok_and(|ring| in_polygon(&ring, p)))
        .collect()
}

/// A floor's outlines under `key`, as points.
pub fn outlines(floor: &Value, key: &str) -> Vec<Vec<Point>> {
    list(floor, key)
        .iter()
        .filter_map(|o| Some(outline_points(&read::<Outline>(o).ok()?)))
        .collect()
}

/// The stretches of wall `w` that are off its floor, out of its areas or over its holes, as shares
/// of the way along it. One along the edge is on it.
pub fn off_floor(floor: &Value, w: &Value) -> Vec<[f64; 2]> {
    let Ok(wall) = Wall::read(w) else { return vec![] };
    let (areas, holes) = (outlines(floor, "areas"), outlines(floor, "holes"));
    let near = |ring: &Vec<Point>, p: Point| {
        (0..ring.len()).any(|n| {
            let side = Wall::along(ring[n], ring[(n + 1) % ring.len()], 0.);
            side.near(p).0 < OFF_FT
        })
    };
    let on = |p: Point| {
        areas.iter().any(|r| in_polygon(r, p) || near(r, p))
            && !holes.iter().any(|r| in_polygon(r, p) && !near(r, p))
    };
    let e: PlanEdge = wall.edge();
    let steps = (e.length / LOOK_FT).ceil().max(1.);
    let mut out: Vec<[f64; 2]> = vec![];
    for k in 0..=steps as usize {
        let k = k as f64;
        if on(e.point_at(k / steps)) {
            continue;
        }
        let (a, b) = (((k - 0.5) / steps).max(0.), ((k + 0.5) / steps).min(1.));
        match out.last_mut() {
            Some(last) if last[1] >= a - EPS => last[1] = b,
            _ => out.push([a, b]),
        }
    }
    out
}

/// Straight wall `w`'s stretch from `a` to `b` ft along it, with the openings and marks that lie
/// in it, unless it's too short to be one.
fn stretch_of(w: &Wall, a: f64, b: f64) -> Option<Wall> {
    if b - a < SHORTEST_FT {
        return None;
    }
    let length = w.edge().length;
    let mut out = w.clone();
    out.from = on_grid(w.edge().point_at(a / length));
    out.to = on_grid(w.edge().point_at(b / length));
    for key in ["openings", "marks"] {
        let Some(things) = out.fields.get_mut(key).and_then(Value::as_array_mut) else {
            continue;
        };
        things.retain(|o| {
            let (at, width) = span(o);
            at >= a - EPS && at + width <= b + EPS
        });
        for o in things.iter_mut() {
            o["along"] = number(span(o).0 - a);
        }
        if things.is_empty() {
            out.fields.remove(key);
        }
    }
    Some(out)
}

/// How far along its wall an opening is, and how wide.
fn span(o: &Value) -> (f64, f64) {
    let num = |k: &str| o[k].as_f64().unwrap_or(0.);
    (num("along"), num("width"))
}

/// A floor's height over the anchor, and its walls'.
fn heights(f: &Value) -> (f64, f64) {
    (f["y"].as_f64().unwrap_or(0.), f["height"].as_f64().unwrap_or(0.))
}

/// Joins wall `b` of a floor at `high` to `a` of one under it at `low`, where they run along one
/// line at heights that overlap. Gives what's left of each, `a`'s stretch they share as tall as
/// the taller, with `b`'s openings there, each onto its own floor.
fn joined(a: &Wall, b: &Wall, low: (f64, f64), high: (f64, f64), floor: &Value) -> Option<[Vec<Wall>; 2]> {
    let plain = |w: &Wall| w.arc == 0. && w.fields.get("rail") != Some(&json!(true));
    let top = |w: &Wall, (y, height): (f64, f64)| {
        y + w.fields.get("height").and_then(Value::as_f64).unwrap_or(height)
    };
    if !plain(a) || !plain(b) || high.0 >= top(a, low) - EPS {
        return None;
    }
    let ((s, off), (t, far)) = (on_line(a, b.from), on_line(a, b.to));
    let (la, lb) = (a.edge().length, b.edge().length);
    let (s0, s1) = (s.min(t).max(0.), s.max(t).min(la));
    if off > 0.01 || far > 0.01 || s1 - s0 < SHORTEST_FT {
        return None;
    }
    let way = if s > t { -1. } else { 1. };
    let on_b = |at: f64| (at - s) * way;
    let (t0, t1) = (on_b(s0).min(on_b(s1)), on_b(s0).max(on_b(s1)));
    let mut middle = stretch_of(a, s0, s1)?;
    let mut openings: Vec<Value> = stretch_of(b, t0, t1)
        .and_then(|w| w.fields.get("openings")?.as_array().cloned())
        .unwrap_or_default();
    for o in &mut openings {
        let (along, width) = span(o);
        let at = s + way * (t0 + along + width / 2.) - width / 2. - s0;
        o["along"] = number((at * 2.).round() / 2.);
        if o.get("floor").is_none() {
            o["floor"] = floor.clone();
        }
    }
    if let Some(own) = middle.fields.get("openings").and_then(Value::as_array) {
        openings.extend(own.iter().cloned());
    }
    openings.sort_by(|x, y| span(x).0.total_cmp(&span(y).0));
    if !openings.is_empty() {
        middle.fields.insert("openings".into(), json!(openings));
    }
    let height = top(a, low).max(top(b, high)) - low.0;
    middle.fields.insert("height".into(), number(height));
    middle.fields.insert("shared".into(), json!(true));
    let keep = [stretch_of(b, 0., t0), stretch_of(b, t1, lb)];
    let parts = [stretch_of(a, 0., s0), Some(middle), stretch_of(a, s1, la)];
    Some([
        parts.into_iter().flatten().collect(),
        keep.into_iter().flatten().collect(),
    ])
}

/// Writes out every floor of a plan, so floors whose walls run along one line, at heights that
/// overlap, have one wall there and not two: a hall's beside the rooms along it. The lower floor
/// keeps it. Only floors made of pieces and lines are joined.
pub fn settle(plan: &mut Value, looks: Option<&'static StructureLooks>) -> Result<(), String> {
    let within = list(plan, "floors")
        .iter()
        .map(|f| Within::of(plan, f, looks))
        .collect::<Result<Vec<_>, _>>()?;
    let Some(floors) = plan["floors"].as_array_mut() else {
        return Ok(());
    };
    let mut order = vec![];
    for (n, f) in floors.iter_mut().enumerate() {
        if list(f, "pieces").is_empty() || !f["lines"].is_array() {
            write_out(f, within[n].as_ref())?;
            continue;
        }
        for w in f["walls"].as_array_mut().into_iter().flatten() {
            if w.get("shared").is_some()
                && let Some(w) = w.as_object_mut()
            {
                w.remove("shared");
                w.remove("height");
            }
        }
        write_out(f, within[n].as_ref())?;
        order.push((n, heights(f), f["id"].clone(), walls(list(f, "walls"))?));
    }
    order.sort_by(|a, b| a.1.0.total_cmp(&b.1.0));
    for j in 1..order.len() {
        for i in 0..j {
            let (under, over) = order.split_at_mut(j);
            let ((_, low, _, below), (_, high, id, above)) = (&mut under[i], &mut over[0]);
            let mut k = 0;
            while k < below.len() {
                let hit = above
                    .iter()
                    .enumerate()
                    .find_map(|(m, b)| Some((m, joined(&below[k], b, *low, *high, id)?)));
                match hit {
                    Some((m, [parts, keep])) => {
                        above.splice(m..=m, keep);
                        below.splice(k..=k, parts);
                    }
                    None => k += 1,
                }
            }
        }
    }
    for (n, _, _, walls) in order {
        floors[n]["walls"] = walls.iter().map(Wall::value).collect();
    }
    Ok(())
}

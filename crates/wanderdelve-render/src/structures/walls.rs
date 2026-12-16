//! Walls (the old client's `wallFaces` in `render/structureMeshes.js`): each a run of pieces between
//! its openings, solid from under its floor's top up its height but for the openings over each
//! stretch and the holes of objects set into it, its ends mitred where it meets one other wall end
//! to end. Each side wears its floor's
//! inside walls, or its structure's outside walls where it faces out of the floor's areas; its top
//! and ends wear the outside's where either side faces out.

use std::collections::HashMap;

use serde_json::{Value, json};
use wanderdelve_ground::{PlanEdge, Structure, StructureFloor, StructureWall, outline_points, wall_height};

use crate::slabs::mesh::V3;
use crate::structures::cuts::{Hole, cuts_in};
use crate::structures::daylight::{Daylight, day_at};
use crate::structures::faces::Faces;
use crate::structures::openings::{curve_of, head_fill, opening_low};
use crate::structures::shapes::{EVEN_DAY, FINE_FT};
use crate::structures::themes::{Theme, opening_style, theme_in};
use wanderdelve_ground::StructureLooks;

const EPS: f64 = 1e-9;
/// How far a wall stops under its floor's top under an opening with no sill, so the floor's drawn
/// there rather than fighting it.
const UNDER_OPENING_FT: f64 = 0.05;
/// How far past a wall's face its side is looked at, to see whether it faces out.
const PROBE_FT: f64 = 0.75;
/// About how long each straight run round an arced wall is.
const ARC_STEP_FT: f64 = 1.0;

/// A wall's line: its length, the point s ft along it, and the unit way along it there.
pub struct Line {
    edge: PlanEdge,
    pub length: f64,
}

impl Line {
    pub fn of(wall: &StructureWall) -> Line {
        Line::along(PlanEdge::new(wall.from, wall.to, wall.arc))
    }

    pub fn along(edge: PlanEdge) -> Line {
        Line {
            length: edge.length,
            edge,
        }
    }

    /// Whether it's an arc.
    pub fn arc(&self) -> bool {
        self.edge.arc
    }

    pub fn point_at(&self, s: f64) -> [f64; 2] {
        let t = if self.length > 0.0 {
            (s / self.length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.edge.point_at(t)
    }

    pub fn way_at(&self, s: f64) -> [f64; 2] {
        let e = &self.edge;
        if !e.arc {
            let l = if self.length > 0.0 { self.length } else { 1.0 };
            return [(e.to[0] - e.from[0]) / l, (e.to[1] - e.from[1]) / l];
        }
        let d = 0.01f64.min(self.length / 4.0);
        let (a, b) = (
            self.point_at((s - d).max(0.0)),
            self.point_at((s + d).min(self.length)),
        );
        let l = (b[0] - a[0]).hypot(b[1] - a[1]);
        [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
    }
}

pub fn left_of([dx, dz]: [f64; 2]) -> [f64; 2] {
    [dz, -dx]
}

fn cross2(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

/// Where a wall's side, `side` (1 left, -1 right) `half` ft off its line, meets the line between it
/// and another wall meeting it at `joint`: `away` is this wall's way from the joint, `other` the
/// other's. None where they run straight on, or fold back on each other.
fn mitred(joint: [f64; 2], away: [f64; 2], other: [f64; 2], side: f64, half: f64) -> Option<[f64; 2]> {
    let sum = [away[0] + other[0], away[1] + other[1]];
    let length = sum[0].hypot(sum[1]);
    if length < 1e-3 || cross2(away, other).abs() < 1e-3 {
        return None;
    }
    let b = [sum[0] / length, sum[1] / length];
    let l = left_of(away);
    let n = [l[0] * side * half, l[1] * side * half];
    let t = -cross2(n, b) / cross2(away, b);
    Some([joint[0] + n[0] + away[0] * t, joint[1] + n[1] + away[1] * t])
}

/// A wall's ends' sides, [left, right] each, mitred where it meets one other wall end to end.
#[derive(Debug, Clone, Copy, Default)]
pub struct Join {
    pub start: [Option<[f64; 2]>; 2],
    pub end: [Option<[f64; 2]>; 2],
}

/// The walls' lines and their joins.
pub fn wall_joins(walls: &[&StructureWall], structure: &Structure) -> (Vec<Line>, Vec<Join>) {
    let lines: Vec<Line> = walls.iter().map(|w| Line::of(w)).collect();
    struct End {
        k: usize,
        at: [f64; 2],
        away: [f64; 2],
        start: bool,
    }
    let mut ends = Vec::new();
    for (k, w) in walls.iter().enumerate() {
        ends.push(End {
            k,
            at: w.from,
            away: lines[k].way_at(0.0),
            start: true,
        });
        let back = lines[k].way_at(lines[k].length);
        ends.push(End {
            k,
            at: w.to,
            away: [-back[0], -back[1]],
            start: false,
        });
    }
    let key = |p: [f64; 2]| (p[0].to_bits(), p[1].to_bits());
    let mut at: HashMap<_, Vec<usize>> = HashMap::new();
    for (n, e) in ends.iter().enumerate() {
        at.entry(key(e.at)).or_default().push(n);
    }
    let mut joins = vec![Join::default(); walls.len()];
    for e in &ends {
        let meets: Vec<&End> = at[&key(e.at)]
            .iter()
            .map(|&n| &ends[n])
            .filter(|o| o.k != e.k)
            .collect();
        if meets.len() != 1 {
            continue;
        }
        let half = structure.wall_thickness(walls[e.k]) / 2.0;
        // Seen walking from its from, a wall's left side is on the left of `away` at its start, and
        // on the right of `away` at its end.
        let sides = if e.start { [1.0, -1.0] } else { [-1.0, 1.0] };
        let both = sides.map(|side| mitred(e.at, e.away, meets[0].away, side, half));
        if e.start {
            joins[e.k].start = both;
        } else {
            joins[e.k].end = both;
        }
    }
    (lines, joins)
}

/// Whether a point is inside a ring of corners.
pub fn in_polygon(points: &[[f64; 2]], [x, z]: [f64; 2]) -> bool {
    let mut inside = false;
    let mut m = points.len().wrapping_sub(1);
    for (n, &[ax, az]) in points.iter().enumerate() {
        let [bx, bz] = points[m];
        if (az > z) != (bz > z) && x < ax + (z - az) * (bx - ax) / (bz - az) {
            inside = !inside;
        }
        m = n;
    }
    inside
}

/// A room drawn on a floor: its own theme, if it has one, and its outline's corners.
pub struct Room {
    pub theme: Option<&'static Theme>,
    pub points: Vec<[f64; 2]>,
}

/// A floor's rooms that have outlines, the latest first, as it holds where they overlap.
pub fn rooms_of(floor: &StructureFloor, looks: Option<&'static StructureLooks>) -> Vec<Room> {
    floor
        .rooms
        .iter()
        .rev()
        .filter(|r| !r.outline.is_empty())
        .map(|r| Room {
            theme: (!r.theme.is_empty()).then(|| theme_in(looks, &r.theme)),
            points: outline_points(&r.outline),
        })
        .collect()
}

/// The theme inside at `p` with a floor's `rooms` and its own theme `inside`: the room's it's in
/// where that room has one, or else the floor's.
pub fn theme_at<'a>(rooms: &[Room], inside: &'a Theme, p: [f64; 2]) -> &'a Theme {
    match rooms.iter().find(|r| in_polygon(&r.points, p)) {
        Some(Room { theme: Some(t), .. }) => t,
        _ => inside,
    }
}

/// A wall's side: whether it faces out of its floor's areas, and the theme it wears.
pub struct Side<'a> {
    pub out: bool,
    pub theme: &'a Theme,
}

/// What drawing a floor's walls needs of it and its structure.
pub struct WallContext<'a> {
    pub structure: &'a Structure,
    pub floor: &'a StructureFloor,
    pub outside: &'a Theme,
    pub inside: &'a Theme,
    /// The floor's areas' corners.
    pub areas: &'a [Vec<[f64; 2]>],
    /// Its rooms, the latest first.
    pub rooms: &'a [Room],
    /// The holes in the objects on the floor, which cut away the walls they reach into.
    pub holes: &'a [Hole],
    /// The day in the structure, which a wall's sides are cut finer for.
    pub day: Option<&'a Daylight>,
}

impl<'a> WallContext<'a> {
    fn in_area(&self, p: [f64; 2]) -> bool {
        self.areas.iter().any(|a| in_polygon(a, p))
    }

    /// The theme inside at `p`.
    pub fn theme_at(&self, p: [f64; 2]) -> &'a Theme {
        theme_at(self.rooms, self.inside, p)
    }

    /// A wall's left and right sides, looked at just past its faces at its middle: the outside's
    /// theme where it faces out, and else the room's there.
    pub fn sides(&self, wall: &StructureWall) -> [Side<'a>; 2] {
        let half = self.structure.wall_thickness(wall) / 2.0;
        let edge = PlanEdge::new(wall.from, wall.to, wall.arc);
        let (a, m, b) = (edge.point_at(0.49), edge.point_at(0.5), edge.point_at(0.51));
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        let length = if length > 0.0 { length } else { 1.0 };
        let probe = [(b[1] - a[1]) / length, -(b[0] - a[0]) / length];
        let side = |sign: f64| {
            let reach = sign * (half + PROBE_FT);
            let at = [m[0] + probe[0] * reach, m[1] + probe[1] * reach];
            let out = !self.in_area(at);
            Side {
                out,
                theme: if out { self.outside } else { self.theme_at(at) },
            }
        };
        [side(1.0), side(-1.0)]
    }

    /// Whether a wall's left and right sides face out of the floor's areas.
    pub fn sides_out(&self, wall: &StructureWall) -> (bool, bool) {
        let [left, right] = self.sides(wall);
        (left.out, right.out)
    }

    /// The theme a wall wears for its openings' styles: the outside's where either side faces out,
    /// and its left side's otherwise.
    pub fn wall_theme(&self, wall: &StructureWall) -> &'a Theme {
        let [left, right] = self.sides(wall);
        if left.out || right.out {
            self.outside
        } else {
            left.theme
        }
    }

    /// Whether another floor's slab reaches up to height `top` over point `p`, so a wall's top
    /// there is hidden in it.
    fn covered(&self, top: f64, p: [f64; 2]) -> bool {
        self.structure.floors.iter().any(|f| {
            !std::ptr::eq(f, self.floor)
                && f.y >= top - 1e-6
                && f.y - self.structure.floor_thickness(f) <= top + 1e-6
                && f.areas.iter().any(|a| in_polygon(&outline_points(a), p))
        })
    }
}

/// A piece of a wall's stretch, from y0 to y1 over its base, `l` ft to its line's left and `r` to
/// its right: less than half where a recess goes in, whose sides wear `lc` or `rc`.
#[derive(Clone, Copy)]
struct Span<'a> {
    y0: f64,
    y1: f64,
    l: f64,
    r: f64,
    lc: Option<&'a Value>,
    rc: Option<&'a Value>,
}

impl<'a> Span<'a> {
    /// What a face over [a, b] across the wall, bare of this piece beside it, wears: its recess's
    /// where it's in one, and `rest` elsewhere.
    fn worn(&self, [a, b]: [f64; 2], rest: &'a Value) -> &'a Value {
        match (self.lc, self.rc) {
            (Some(lc), _) if a >= self.l - EPS => lc,
            (_, Some(rc)) if b <= EPS - self.r => rc,
            _ => rest,
        }
    }

    /// What of [a, b] across the wall this piece beside it leaves bare.
    fn bares(&self, [a, b]: [f64; 2]) -> Vec<[f64; 2]> {
        [[a, b.min(-self.r)], [a.max(self.l), b]]
            .into_iter()
            .filter(|[x, y]| y - x > EPS)
            .collect()
    }

    /// What of a piece's end, its [y0, y1] up by its [a, b] across, this piece beside it leaves
    /// bare, as the same.
    fn uncovers(&self, (y0, y1, across): End) -> Vec<End> {
        let [a, b] = across;
        if self.y0 >= y1 - EPS || self.y1 <= y0 + EPS || -self.r >= b - EPS || self.l <= a + EPS {
            return vec![(y0, y1, across)];
        }
        let (m0, m1) = (y0.max(self.y0), y1.min(self.y1));
        let mut out = vec![(y0, m0, across), (m1, y1, across)];
        out.extend(self.bares(across).into_iter().map(|part| (m0, m1, part)));
        out.retain(|(p, q, _)| q - p > EPS);
        out
    }
}

/// A part of a piece's end: its [y0, y1] up and [a, b] across.
type End = (f64, f64, [f64; 2]);

/// Adds wall `wall`'s faces, `line` its line and `join` its ends' joins.
pub fn wall_faces(faces: &mut Faces, cx: &WallContext<'_>, wall: &StructureWall, line: &Line, join: &Join) {
    let (structure, floor) = (cx.structure, cx.floor);
    // Drawn down through its floor's thickness, so the floor's edge doesn't show between storeys.
    let depth = structure.floor_thickness(floor);
    let height = wall_height(floor, wall) + depth;
    let half = structure.wall_thickness(wall) / 2.0;
    let base = floor.y - depth;
    let [left_side, right_side] = cx.sides(wall);
    let (left_out, right_out) = (left_side.out, right_side.out);
    // Each side its paint, or its theme's walls, outside or in.
    let paint = wall.paint.as_ref();
    let side_wears = |side: &Side<'_>, paint: Option<&Value>| -> Value {
        paint.cloned().unwrap_or_else(|| {
            if side.out {
                side.theme.walls.outside.clone()
            } else {
                side.theme.walls.inside.clone()
            }
        })
    };
    let left = &side_wears(&left_side, paint.and_then(|p| p.left.as_ref()));
    let right = &side_wears(&right_side, paint.and_then(|p| p.right.as_ref()));
    let rest = if left_out || right_out {
        &cx.outside.walls.outside
    } else {
        left
    };
    // Its openings, in feet along it and up from its base.
    let mut openings: Vec<(f64, f64, f64, f64)> = wall
        .openings
        .iter()
        .map(|o| {
            let sill_floor = structure
                .floors
                .iter()
                .find(|f| !o.floor.is_empty() && f.id == o.floor)
                .map_or(floor.y, |f| f.y);
            let low = depth + sill_floor - floor.y + o.sill;
            let bottom = if o.sill != 0.0 {
                low
            } else {
                low - UNDER_OPENING_FT
            };
            (o.along, o.along + o.width, bottom, low + o.height)
        })
        .collect();
    // Objects' holes cut it away, a fireplace's firebox: right through as openings do, or as a
    // recess in from one side, whose sides are the hole's colour.
    let holed = cuts_in(cx.holes, line, half);
    let mut recesses = Vec::new();
    for c in &holed {
        let place = (c.from, c.to, depth + c.low, depth + c.high);
        match &c.recess {
            None => openings.push(place),
            Some(r) => recesses.push((place, r, json!({"color": r.color}))),
        }
    }
    // An arched head fills its opening's corners over its curve.
    let theme = cx.wall_theme(wall);
    for o in &wall.openings {
        let low = opening_low(structure, floor, o);
        if let Some(curve) = curve_of(opening_style(o, theme), o, low) {
            let high = low + o.height;
            head_fill(
                faces,
                line,
                &curve,
                (o.along, o.along + o.width),
                high,
                half,
                [left, right, rest],
            );
        }
    }
    let mut cuts = vec![0.0, line.length];
    for &(from, to, _, _) in openings.iter().chain(recesses.iter().map(|(place, _, _)| place)) {
        for s in [from, to] {
            if s > 0.0 && s < line.length {
                cuts.push(s);
            }
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();
    // What's solid up each stretch between its cuts: its height less the openings over it, split
    // where a recess starts and stops.
    let spans_at = |mid: f64| -> Vec<Span<'_>> {
        let over = |&(from, to, _, _): &(f64, f64, f64, f64)| from <= mid && to >= mid;
        let mut solid = vec![(0.0, height)];
        for &(_, _, low, high) in openings.iter().filter(|o| over(o)) {
            solid = solid
                .iter()
                .flat_map(|&(y0, y1)| [(y0, y1.min(low)), (high.max(y0), y1)])
                .filter(|(y0, y1)| y1 - y0 > EPS)
                .collect();
        }
        let recessed: Vec<_> = recesses.iter().filter(|(place, _, _)| over(place)).collect();
        let mut out: Vec<Span<'_>> = Vec::new();
        for (y0, y1) in solid {
            let mut steps = vec![y0, y1];
            let edges = recessed
                .iter()
                .flat_map(|((_, _, low, high), _, _)| [*low, *high]);
            steps.extend(edges.filter(|y| *y > y0 + EPS && *y < y1 - EPS));
            steps.sort_by(f64::total_cmp);
            steps.dedup();
            for step in steps.windows(2) {
                let mut span = Span {
                    y0: step[0],
                    y1: step[1],
                    l: half,
                    r: half,
                    lc: None,
                    rc: None,
                };
                let at = (step[0] + step[1]) / 2.0;
                for ((_, _, low, high), recess, wears) in &recessed {
                    let left_over = half - recess.depth;
                    if *low > at || *high < at {
                        continue;
                    }
                    if recess.left && left_over < span.l {
                        (span.l, span.lc) = (left_over, Some(wears));
                    } else if !recess.left && left_over < span.r {
                        (span.r, span.rc) = (left_over, Some(wears));
                    }
                }
                if span.l + span.r > EPS {
                    out.push(span);
                }
            }
        }
        out
    };
    let stretches: Vec<Vec<Span<'_>>> = cuts.windows(2).map(|w| spans_at((w[0] + w[1]) / 2.0)).collect();
    // A point s ft along, `off` ft to its left (negative to its right), its sides mitred at the
    // wall's ends.
    let point_at = |s: f64, off: f64| -> [f64; 2] {
        let which = if off > 0.0 { 0 } else { 1 };
        if off.abs() >= half - EPS {
            if s <= EPS
                && let Some(p) = join.start[which]
            {
                return p;
            }
            if s >= line.length - EPS
                && let Some(p) = join.end[which]
            {
                return p;
            }
        }
        let (p, l) = (line.point_at(s), left_of(line.way_at(s)));
        [p[0] + l[0] * off, p[1] + l[1] * off]
    };
    // Faces no one sees aren't drawn: its bottom on its floor, its top up in a floor over it, its
    // ends where another wall meets it.
    let on_floor = !left_out || !right_out;
    let top = floor.y + wall_height(floor, wall);
    let top_hidden = cx.covered(top, line.point_at(line.length / 2.0));
    let v3 = |[x, z]: [f64; 2], y: f64| -> V3 { [x, y, z] };
    // Whether the day differs along it, on either side, low or high: then its sides are cut finer.
    let day_varies = wall.arc == 0.0 && {
        let l = left_of(line.way_at(0.0));
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for q in 0..=4 {
            let [x, z] = line.point_at(line.length * q as f64 / 4.0);
            for side in [1.0, -1.0] {
                for y in [floor.y + 1.0, top - 1.0] {
                    let out = side * (half + 0.1);
                    let d = day_at(
                        cx.day,
                        [x + l[0] * out, y, z + l[1] * out],
                        [l[0] * side, 0.0, l[1] * side],
                    );
                    (lo, hi) = (lo.min(d), hi.max(d));
                }
            }
        }
        hi - lo > EVEN_DAY
    };
    for k in 0..stretches.len() {
        let (a, b) = (cuts[k], cuts[k + 1]);
        let steps = if wall.arc != 0.0 {
            ((b - a) / ARC_STEP_FT).ceil().max(1.0) as usize
        } else {
            1
        };
        let at = |n: usize| a + (b - a) * n as f64 / steps as f64;
        for span in &stretches[k] {
            let (y0, y1) = (span.y0, span.y1);
            let (lo, hi) = (base + y0, base + y1);
            for n in 0..steps {
                let (s0, s1) = (at(n), at(n + 1));
                let l = left_of(line.way_at((s0 + s1) / 2.0));
                let way = line.way_at((s0 + s1) / 2.0);
                for (surface, p0, p1, facing) in [
                    (
                        span.lc.unwrap_or(left),
                        point_at(s0, span.l),
                        point_at(s1, span.l),
                        [l[0], 0.0, l[1]],
                    ),
                    (
                        span.rc.unwrap_or(right),
                        point_at(s0, -span.r),
                        point_at(s1, -span.r),
                        [-l[0], 0.0, -l[1]],
                    ),
                ] {
                    // Cut finer only where the day differs along the wall, each side still one
                    // light face.
                    let pieces = if day_varies {
                        ((s1 - s0) / FINE_FT).ceil().max(1.0) as usize
                    } else {
                        1
                    };
                    if pieces == 1 {
                        faces.quad(
                            surface,
                            [v3(p0, lo), v3(p1, lo), v3(p1, hi), v3(p0, hi)],
                            [[s0, y0], [s1, y0], [s1, y1], [s0, y1]],
                            facing,
                        );
                        continue;
                    }
                    let u = [p1[0] - p0[0], 0.0, p1[1] - p0[1]];
                    let ul = u[0].hypot(u[2]);
                    let ul = if ul == 0.0 { 1.0 } else { ul };
                    faces.face(v3(p0, lo), [u[0] / ul, 0.0, u[2] / ul], [0.0, 1.0, 0.0], facing);
                    for c in 0..pieces {
                        let (t0, t1) = (c as f64 / pieces as f64, (c + 1) as f64 / pieces as f64);
                        let along = |t: f64| [p0[0] + (p1[0] - p0[0]) * t, p0[1] + (p1[1] - p0[1]) * t];
                        let (q0, q1) = (along(t0), along(t1));
                        let (u0, u1) = (s0 + (s1 - s0) * t0, s0 + (s1 - s0) * t1);
                        faces.quad(
                            surface,
                            [v3(q0, lo), v3(q1, lo), v3(q1, hi), v3(q0, hi)],
                            [[u0, y0], [u1, y0], [u1, y1], [u0, y1]],
                            facing,
                        );
                    }
                    faces.end_face();
                }
                let across = [-span.r, span.l];
                // Its top or bottom, less what the piece right over or under it covers.
                let flat = |faces: &mut Faces, y: f64, up: f64, beside: Option<&Span<'_>>| {
                    let parts = beside.map_or_else(|| vec![across], |o| o.bares(across));
                    for [p, q] in parts {
                        faces.quad(
                            beside.map_or(rest, |o| o.worn([p, q], rest)),
                            [
                                v3(point_at(s0, q), y),
                                v3(point_at(s1, q), y),
                                v3(point_at(s1, p), y),
                                v3(point_at(s0, p), y),
                            ],
                            [[s0, q], [s1, q], [s1, p], [s0, p]],
                            [0.0, up, 0.0],
                        );
                    }
                };
                let above = stretches[k].iter().find(|o| (o.y0 - y1).abs() < EPS);
                let below = stretches[k].iter().find(|o| (o.y1 - y0).abs() < EPS);
                let at_top = y1 >= height - EPS;
                if !(top_hidden && at_top) {
                    flat(faces, hi, 1.0, above);
                }
                if !(on_floor && y0 <= EPS) {
                    flat(faces, lo, -1.0, below);
                }
                // An end: the wall's own where nothing meets it, or between stretches the part the
                // stretch beside doesn't carry on.
                let end = |faces: &mut Faces, s: f64, out: V3, beside: Option<&Vec<Span<'_>>>| {
                    let mut bare = vec![(y0, y1, across)];
                    for o in beside.into_iter().flatten() {
                        bare = bare.into_iter().flat_map(|part| o.uncovers(part)).collect();
                    }
                    for (e0, e1, [p, q]) in bare {
                        let mid = (e0 + e1) / 2.0;
                        let next = beside.and_then(|b| b.iter().find(|o| o.y0 <= mid && o.y1 >= mid));
                        let (right, left) = (point_at(s, p), point_at(s, q));
                        faces.quad(
                            next.map_or(rest, |o| o.worn([p, q], rest)),
                            [
                                v3(right, base + e0),
                                v3(left, base + e0),
                                v3(left, base + e1),
                                v3(right, base + e1),
                            ],
                            [[p, e0], [q, e0], [q, e1], [p, e1]],
                            out,
                        );
                    }
                };
                let last = cuts.len() - 2;
                let joined_start = join.start[0].is_some() && join.start[1].is_some();
                let joined_end = join.end[0].is_some() && join.end[1].is_some();
                if n == 0 && !(k == 0 && joined_start) {
                    let beside = (k > 0).then(|| &stretches[k - 1]);
                    end(faces, s0, [-way[0], 0.0, -way[1]], beside);
                }
                if n == steps - 1 && !(k == last && joined_end) {
                    let beside = (k < last).then(|| &stretches[k + 1]);
                    end(faces, s1, [way[0], 0.0, way[1]], beside);
                }
            }
        }
    }
}

//! Where objects' holes cut into walls (the old client's `objectCuts` in
//! `world/structures/decor.js`), so a fireplace set into a wall shows its firebox and not the wall
//! through it. Only a built object's hole pieces (`cut`) do, and nothing else of it.

use std::sync::Arc;

use glam::DVec3;
use wanderdelve_ground::{StructureFloor, StructureObject, convex_hull};

use crate::objects::build::turn_of;
use crate::objects::recipe::{Piece, Recipe};
use crate::structures::walls::{Line, left_of};

/// Finds the definition of a kind of object.
pub type Recipes<'a> = &'a dyn Fn(&str) -> Option<Arc<Recipe>>;

/// How finely a wall's looked along for objects in it.
const STEP_FT: f64 = 0.25;
/// How near a wall's side a hole has to come to open onto it.
const FACE_FT: f64 = 1e-3;

/// A hole in an object on a floor: its outline, convex, its low and high over the floor's top, and
/// its colour.
#[derive(Debug, Clone, PartialEq)]
pub struct Hole {
    ring: Vec<[f64; 2]>,
    low: f64,
    high: f64,
    color: String,
}

/// A stretch of a wall cut away: from and to, feet along its line, its low and high over its
/// floor's top, and how it goes in where it doesn't go right through.
#[derive(Debug, Clone, PartialEq)]
pub struct Cut {
    pub from: f64,
    pub to: f64,
    pub low: f64,
    pub high: f64,
    pub recess: Option<Recess>,
}

/// A cut in from one side: the left or not, how deep it goes, and what its sides are coloured.
#[derive(Debug, Clone, PartialEq)]
pub struct Recess {
    pub left: bool,
    pub depth: f64,
    pub color: String,
}

/// The holes in the objects on a floor.
pub fn holes_of(floor: &StructureFloor, recipes: Recipes<'_>) -> Vec<Hole> {
    floor.objects.iter().flat_map(|o| holes_in(o, recipes)).collect()
}

/// The holes in an object on a floor.
pub fn holes_in(o: &StructureObject, recipes: Recipes<'_>) -> Vec<Hole> {
    let Some(recipe) = recipes(&o.kind) else {
        return Vec::new();
    };
    let colors = recipe.colors(&o.colors);
    let cuts = recipe.pieces.iter().filter(|p| p.cut);
    cuts.map(|p| hole(o, p, &colors)).collect()
}

fn hole(o: &StructureObject, piece: &Piece, colors: &[&str]) -> Hole {
    let (s, c) = o.yaw.sin_cos();
    let scale = if o.scale > 0.0 { o.scale } else { 1.0 };
    let turn = turn_of(piece.turn);
    let mut ring = Vec::new();
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    for n in 0..8 {
        let side = |bit: usize| if n >> bit & 1 == 0 { -0.5 } else { 0.5 };
        let corner = DVec3::new(side(0), side(1), side(2)) * DVec3::from_array(piece.size);
        let p = (turn * corner + DVec3::from_array(piece.at)) * scale;
        ring.push([o.at[0] + p.x * c + p.z * s, o.at[1] - p.x * s + p.z * c]);
        (low, high) = (low.min(o.up + p.y), high.max(o.up + p.y));
    }
    Hole {
        ring: convex_hull(&ring),
        low: low.max(0.0),
        high,
        color: colors.get(piece.color).map_or("#808080", |c| c).to_string(),
    }
}

/// Where `holes` reach into a wall, `line` its line and `half` half its thickness: right through
/// where one reaches out of both its sides, and a recess where it opens onto one.
pub fn cuts_in(holes: &[Hole], line: &Line, half: f64) -> Vec<Cut> {
    let mut out = Vec::new();
    let steps = (line.length / STEP_FT).ceil().max(1.0) as usize;
    let at = |k: usize| line.length * k as f64 / steps as f64;
    for hole in holes {
        let across = |s: f64| across(&hole.ring, line, s, half);
        // Where between `outside` and `inside`, feet along the line, the hole starts to cross it.
        let edge = |mut outside: f64, mut inside: f64| {
            for _ in 0..12 {
                let mid = (outside + inside) / 2.0;
                if across(mid).is_some() {
                    inside = mid;
                } else {
                    outside = mid;
                }
            }
            inside
        };
        // Each run of the line the hole's across: where it starts, and how near and far it goes.
        let mut run: Option<(f64, f64, f64)> = None;
        for k in 0..=steps {
            let s = at(k);
            match (across(s), run) {
                (Some((near, far)), None) => {
                    let from = if k == 0 { 0.0 } else { edge(at(k - 1), s) };
                    run = Some((from, near, far));
                }
                (Some((near, far)), Some((from, n, f))) => run = Some((from, n.min(near), f.max(far))),
                (None, Some(done)) => {
                    out.extend(cut_of(hole, done, edge(s, at(k - 1)), half));
                    run = None;
                }
                (None, None) => {}
            }
        }
        if let Some(done) = run {
            out.extend(cut_of(hole, done, line.length, half));
        }
    }
    out
}

/// How far across the wall, feet left of its line, a convex outline goes `s` ft along it, kept to
/// `half` either side, or None where it doesn't cross it.
fn across(ring: &[[f64; 2]], line: &Line, s: f64, half: f64) -> Option<(f64, f64)> {
    if ring.len() < 3 {
        return None;
    }
    let left = left_of(line.way_at(s));
    let p = line.point_at(s);
    let n = ring.len() as f64;
    let mid = ring
        .iter()
        .fold([0.0; 2], |m, q| [m[0] + q[0] / n, m[1] + q[1] / n]);
    let (mut t0, mut t1) = (-half, half);
    for (k, q) in ring.iter().enumerate() {
        let r = ring[(k + 1) % ring.len()];
        // The way in from this edge.
        let mut m = [r[1] - q[1], q[0] - r[0]];
        if m[0] * (mid[0] - q[0]) + m[1] * (mid[1] - q[1]) < 0.0 {
            m = [-m[0], -m[1]];
        }
        let from = m[0] * (p[0] - q[0]) + m[1] * (p[1] - q[1]);
        let grows = m[0] * left[0] + m[1] * left[1];
        if grows.abs() < 1e-12 {
            if from < 0.0 {
                return None;
            }
        } else if grows > 0.0 {
            t0 = t0.max(-from / grows);
        } else {
            t1 = t1.min(-from / grows);
        }
    }
    (t1 - t0 > 1e-6).then_some((t0, t1))
}

/// The cut a hole's run along a wall makes, or None where it opens onto neither side.
fn cut_of(hole: &Hole, (from, near, far): (f64, f64, f64), to: f64, half: f64) -> Option<Cut> {
    let (left, right) = (far >= half - FACE_FT, near <= FACE_FT - half);
    if !(left || right) || to - from <= 1e-6 {
        return None;
    }
    Some(Cut {
        from,
        to,
        low: hole.low,
        high: hole.high,
        recess: (left != right).then(|| Recess {
            left,
            depth: if left { half - near } else { far + half },
            color: hole.color.clone(),
        }),
    })
}

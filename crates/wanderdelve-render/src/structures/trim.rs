//! A floor's trim, as its themes' trim says (the old client's `trimFaces` and `insideTrimFaces`):
//! posts up its outside corners, a beam along each outside face at its walls' top, a base course
//! along them on the ground floor, a sill under each window outside, and inside, baseboards, chair
//! rails and crown mouldings, each clear of the openings it would cross.

use std::collections::HashMap;

use serde_json::Value;
use wanderdelve_ground::{StructureWall, wall_height};

use crate::structures::cuts::cuts_in;
use crate::structures::faces::Faces;
use crate::structures::openings::{FRAME_FT, PROUD_FT, opening_low};
use crate::structures::pieces::along;
use crate::structures::shapes::prism;
use crate::structures::themes::{Theme, is_window};
use crate::structures::walls::{Line, WallContext, left_of};

const EPS: f64 = 1e-9;
/// How deep a beam is, at a wall's top.
const BEAM_FT: f64 = 1.0;
/// How high a base course reaches over its floor.
const BASE_FT: f64 = 1.5;
/// How deep a sill is under its window.
const SILL_FT: f64 = 0.45;
/// How high a baseboard reaches, where a chair rail runs and how deep a crown moulding is, and how
/// far inside trim stands out from a wall's face.
const BASEBOARD_FT: f64 = 0.6;
const CHAIR_RAIL_FT: [f64; 2] = [2.9, 3.15];
const CROWN_FT: f64 = 0.5;
const INSIDE_PROUD_FT: f64 = 0.08;

/// The stretches along a wall, [s0, s1] ft along its line, clear of what reaches between `low` and
/// `high`, for a band of trim on its side `sign` (1 its left, -1 its right) that mustn't cross them:
/// its openings, and objects' holes through it or into that side.
fn clear_of(
    cx: &WallContext<'_>,
    wall: &StructureWall,
    line: &Line,
    sign: f64,
    low: f64,
    high: f64,
) -> Vec<(f64, f64)> {
    let (structure, floor) = (cx.structure, cx.floor);
    let openings = wall.openings.iter().map(|o| {
        let from = opening_low(structure, floor, o);
        (o.along, o.along + o.width, from, from + o.height)
    });
    let cuts = cuts_in(cx.holes, line, structure.wall_thickness(wall) / 2.0)
        .into_iter()
        .filter(|c| c.recess.as_ref().is_none_or(|r| r.left == (sign > 0.0)))
        .map(|c| (c.from, c.to, floor.y + c.low, floor.y + c.high));
    let mut spans: Vec<(f64, f64)> = vec![(0.0, line.length)];
    for (from, to, from_y, to_y) in openings.chain(cuts) {
        if to_y <= low || from_y >= high {
            continue;
        }
        spans = spans
            .into_iter()
            .flat_map(|(a, b)| [(a, b.min(from)), (a.max(to), b)])
            .filter(|(a, b)| b - a > EPS)
            .collect();
    }
    spans
}

/// A wall side's inside trim, as `theme`'s trim says, `sign` 1 for its left side and -1 for its
/// right. A low wall has no crown, as it meets no ceiling, and one too low for a chair rail has
/// none.
fn inside_trim(
    faces: &mut Faces,
    cx: &WallContext<'_>,
    wall: &StructureWall,
    line: &Line,
    theme: &Theme,
    sign: f64,
) {
    let Some(inside) = &theme.trim.inside else {
        return;
    };
    let (structure, floor) = (cx.structure, cx.floor);
    let fallback = theme
        .trim
        .surface
        .clone()
        .unwrap_or_else(|| Value::from("woodgrain"));
    let surface = inside.surface.as_ref().unwrap_or(&fallback);
    let half = structure.wall_thickness(wall) / 2.0;
    let height = wall_height(floor, wall);
    let top = floor.y + height;
    let mut bands = Vec::new();
    if inside.baseboard {
        bands.push((floor.y, floor.y + BASEBOARD_FT));
    }
    if inside.chair_rail && height > CHAIR_RAIL_FT[1] + 1.0 {
        bands.push((floor.y + CHAIR_RAIL_FT[0], floor.y + CHAIR_RAIL_FT[1]));
    }
    if inside.crown && height >= floor.height {
        bands.push((top - CROWN_FT, top));
    }
    let offs = (sign * (half - 0.05), sign * (half + INSIDE_PROUD_FT));
    for (low, high) in bands {
        for span in clear_of(cx, wall, line, sign, low, high) {
            along(faces, surface, line, span, offs, low, high);
        }
    }
}

/// A corner where outside walls meet: where it is, the walls' greatest half and top there, and
/// their ways from it.
type Post = ([f64; 2], f64, f64, Vec<[f64; 2]>);

/// A floor's trim: its walls (rails left out) and their lines, on a ground floor or not.
pub fn trim_faces(
    faces: &mut Faces,
    cx: &WallContext<'_>,
    walls: &[&StructureWall],
    lines: &[Line],
    ground: bool,
) {
    let (structure, floor) = (cx.structure, cx.floor);
    let theme = cx.outside;
    let trim = &theme.trim;
    let surface = trim.surface.clone().unwrap_or_else(|| Value::from("woodgrain"));
    let depth = structure.floor_thickness(floor);
    let mut posts: HashMap<(u64, u64), Post> = HashMap::new();
    let mut order = Vec::new();
    for (k, wall) in walls.iter().enumerate() {
        let line = &lines[k];
        let half = structure.wall_thickness(wall) / 2.0;
        let top = floor.y + wall_height(floor, wall);
        let (left_out, right_out) = cx.sides_out(wall);
        let outs: Vec<f64> = [(left_out, 1.0), (right_out, -1.0)]
            .into_iter()
            .filter_map(|(out, sign)| out.then_some(sign))
            .collect();
        for &sign in &outs {
            // From just inside the face out past it, so it meets the face with no crack.
            let (in0, out1) = (sign * (half - 0.05), sign * (half + PROUD_FT));
            if trim.beams {
                for span in clear_of(cx, wall, line, sign, top - BEAM_FT, top) {
                    along(faces, &surface, line, span, (in0, out1), top - BEAM_FT, top);
                }
            }
            // A base course, or with its height a base that high standing its proud out, or the
            // whole floor's.
            if let (Some(base), true) = (&trim.base, ground) {
                let (reach, out) = match &trim.base_height {
                    Some(Value::String(h)) if h == "floor" => (f64::INFINITY, true),
                    Some(h) => (h.as_f64().unwrap_or(BASE_FT), true),
                    None => (BASE_FT, false),
                };
                let base_top = floor.y + reach.min(top - floor.y);
                let base_out = if out {
                    sign * (half + trim.base_proud.unwrap_or(0.3))
                } else {
                    out1
                };
                for span in clear_of(cx, wall, line, sign, floor.y - depth, base_top) {
                    along(
                        faces,
                        base,
                        line,
                        span,
                        (in0, base_out),
                        floor.y - depth,
                        base_top,
                    );
                }
            }
            if trim.sills {
                for o in wall.openings.iter().filter(|o| is_window(&o.kind)) {
                    let low = opening_low(structure, floor, o);
                    let span = (
                        (o.along - FRAME_FT).max(0.0),
                        (o.along + o.width + FRAME_FT).min(line.length),
                    );
                    let offs = (-sign * (half - 0.05), sign * (half + PROUD_FT + 0.15));
                    along(faces, &surface, line, span, offs, low - SILL_FT, low);
                }
            }
        }
        // Inside trim on each side facing into the floor.
        for (side, sign) in cx.sides(wall).into_iter().zip([1.0, -1.0]) {
            if !side.out {
                inside_trim(faces, cx, wall, line, side.theme, sign);
            }
        }
        if !trim.corners || outs.is_empty() {
            continue;
        }
        for (at, s) in [(wall.from, 0.0), (wall.to, line.length)] {
            let key = (at[0].to_bits(), at[1].to_bits());
            let post = posts.entry(key).or_insert_with(|| {
                order.push(key);
                (at, 0.0, f64::NEG_INFINITY, Vec::new())
            });
            post.1 = post.1.max(half);
            post.2 = post.2.max(top);
            post.3.push(line.way_at(s));
        }
    }
    // A post where outside walls meet at an angle, square to the first of them.
    for key in order {
        let (at, half, top, ways) = &posts[&key];
        let w = ways[0];
        if ways.len() < 2 || ways.iter().all(|v| (v[0] * w[1] - v[1] * w[0]).abs() < 1e-3) {
            continue;
        }
        let (l, h) = (left_of(w), half + trim.corner_proud.unwrap_or(PROUD_FT));
        let corner = |i: f64, j: f64| {
            [
                at[0] + (w[0] * i + l[0] * j) * h,
                at[1] + (w[1] * i + l[1] * j) * h,
            ]
        };
        let ring = vec![
            corner(-1.0, -1.0),
            corner(1.0, -1.0),
            corner(1.0, 1.0),
            corner(-1.0, 1.0),
        ];
        prism(faces, &surface, &[vec![ring]], *top, top - (floor.y - depth));
    }
}

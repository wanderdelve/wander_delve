//! Structures (the old client's `render/structureMeshes.js`): a structure's floors, walls and roofs,
//! flat or sloped with their end walls, the stairs and ramps between its floors,
//! its rails and parapets, a ship's hull, its light fixtures, its trim, the marks put on its walls and those its themes scatter, its openings dressed as their styles say and glazed, and what each placement
//! stands on,
//! as triangles in the surfaces its themes give them, made once in its own feet, then stood where
//! each placement puts it, turned about its anchor.

pub mod ambient;
pub mod cuts;
pub mod daylight;
pub mod edges;
pub mod faces;
pub mod fittings;
pub mod fixtures;
pub mod footings;
pub mod hulls;
pub mod mark_pixels;
pub mod marks;
pub mod openings;
pub mod pieces;
pub mod roofs;
pub mod shapes;
pub mod slopes;
pub mod themes;
pub mod trim;
pub mod walls;

#[cfg(test)]
mod daylight_tests;
#[cfg(test)]
mod tests;

use crate::lighting::atlas::structure_face_key;
use std::collections::HashMap;

use wanderdelve_ground::{
    Structure, balcony_edges, ground_top, grown_points, outline_points, prepare, roof_shape, slope_parts,
    slope_rails,
};

use crate::slabs::mesh::SlabVertex;
use crate::structures::ambient::Ambient;
use crate::structures::cuts::{Recipes, holes_of};
use crate::structures::daylight::{Daylight, day_at};
use crate::structures::edges::{edge_faces, rail_runs, trim_surface};
use crate::structures::faces::{Faces, Part};
use crate::structures::fixtures::fixture_faces;
use crate::structures::hulls::hull_faces;
use crate::structures::marks::{glass_faces, slab_mark_faces, slab_scatter, wall_mark_faces, wall_marks};
use crate::structures::openings::{InWall, frame_faces, leaf_faces, portcullis_faces, window_faces};
use crate::structures::roofs::{roof_horn_faces, sloped_roof_faces};
use crate::structures::shapes::{difference, intersection, rings, slab_fine};
use crate::structures::slopes::{flight_faces, step_faces};
use crate::structures::themes::{opening_style, theme_in};
use crate::structures::trim::trim_faces;
use crate::structures::walls::{WallContext, rooms_of, wall_faces, wall_joins};

/// A structure's triangles, by surface, in its own feet, its walls cut away where the objects on its
/// floors have holes, `recipes` finding their definitions.
pub fn build(structure: &Structure, recipes: Recipes<'_>) -> Faces {
    let mut faces = Faces::default();
    let outside = theme_in(structure.looks, &structure.theme);
    let floor_theme = |id: &str| {
        theme_in(
            structure.looks,
            match structure.floors.iter().find(|f| f.id == id) {
                Some(f) if !f.theme.is_empty() => &f.theme,
                _ => &structure.theme,
            },
        )
    };
    // Each floor's holes: its own, a courtyard's or a stairwell's, those walked on as floor that
    // objects poke through, and those its stairs, ramps and drops cut.
    let mut holes: HashMap<&str, Vec<Vec<[f64; 2]>>> = structure
        .floors
        .iter()
        .map(|f| {
            (
                f.id.as_str(),
                f.holes
                    .iter()
                    .chain(&f.clear)
                    .map(|h| outline_points(h))
                    .collect(),
            )
        })
        .collect();
    for c in &structure.connections {
        if c.kind == "drop" {
            if let Some(h) = holes.get_mut(c.floor.as_str()) {
                h.push(outline_points(&c.outline));
            }
            continue;
        }
        let find = |id: &str| structure.floors.iter().find(|f| f.id == id);
        let (Some(lower), Some(upper)) = (find(&c.lower), find(&c.upper)) else {
            continue;
        };
        let parts = slope_parts(c, lower, upper);
        let theme = floor_theme(&lower.id);
        let ramp = c.kind == "ramp";
        let surface = if ramp { &theme.ramp } else { &theme.stairs };
        if let Some(h) = holes.get_mut(upper.id.as_str()) {
            h.push(outline_points(&parts.footprint));
        }
        let n = parts.flights.len() as i64;
        let steps = if c.steps > 0 && n > 1 {
            ((c.steps as f64 / n as f64).round() as i64).max(1)
        } else {
            c.steps
        };
        for f in &parts.flights {
            flight_faces(&mut faces, f, ramp, steps, surface);
        }
        for e in slope_rails(c, structure) {
            edge_faces(&mut faces, &e, outside);
        }
        for step in &parts.steps {
            step_faces(&mut faces, &step.outline, step.top, step.bottom, surface);
        }
    }
    // Its plan as it's walked, and the day in it, which its floors and walls are cut finer for.
    let day = Daylight::of(&prepare(structure));
    // Its ground floors, the lowest at or over its anchor, take its base course.
    let ground_y = ground_top(structure);
    for floor in &structure.floors {
        let inside = floor_theme(&floor.id);
        let areas: Vec<Vec<[f64; 2]>> = floor.areas.iter().map(|a| outline_points(a)).collect();
        let rooms = rooms_of(floor, structure.looks);
        let polygons = difference(&areas, &holes[floor.id.as_str()]);
        // Each room with a theme of its own in that theme's floor, holding only what no later one
        // does, and the rest in the floor's.
        let depth = structure.floor_thickness(floor);
        // The day on its top, where it's cut finer.
        let day_on = |x: f64, z: f64| day_at(day.as_ref(), [x, floor.y, z], [0.0, 1.0, 0.0]);
        let mut themed = Vec::new();
        for (k, room) in rooms.iter().enumerate() {
            let Some(theme) = room.theme else {
                continue;
            };
            let later: Vec<Vec<[f64; 2]>> = rooms[..k].iter().map(|r| r.points.clone()).collect();
            let own = rings(&difference(std::slice::from_ref(&room.points), &later));
            let piece = intersection(&rings(&polygons), &own);
            let worn = [&theme.floor, theme.ceiling()];
            slab_fine(&mut faces, worn, &piece, floor.y, depth, Some(&day_on));
            themed.extend(own);
        }
        let rest = if themed.is_empty() {
            polygons
        } else {
            difference(&rings(&polygons), &themed)
        };
        let worn = [&inside.floor, inside.ceiling()];
        slab_fine(&mut faces, worn, &rest, floor.y, depth, Some(&day_on));
        // Rails along a floor's edges are drawn as balconies' are, and walls join without them.
        for rail in floor.walls.iter().filter(|w| w.rail) {
            for e in rail_runs(structure, floor, rail) {
                edge_faces(&mut faces, &e, outside);
            }
        }
        let walls: Vec<_> = floor.walls.iter().filter(|w| !w.rail).collect();
        let (lines, joins) = wall_joins(&walls, structure);
        let object_holes = holes_of(floor, recipes);
        let cx = WallContext {
            structure,
            floor,
            outside,
            inside,
            areas: &areas,
            rooms: &rooms,
            holes: &object_holes,
            day: day.as_ref(),
        };
        let trim = trim_surface(outside);
        trim_faces(&mut faces, &cx, &walls, &lines, floor.y == ground_y);
        for (k, wall) in walls.iter().enumerate() {
            wall_faces(&mut faces, &cx, wall, &lines[k], &joins[k]);
            let marks = wall_marks(&cx, wall, &lines[k]);
            wall_mark_faces(&mut faces, &cx, wall, &lines[k], &marks);
            // Its openings dressed as their styles say.
            let (left_out, right_out) = cx.sides_out(wall);
            let out_sign = if left_out {
                1.0
            } else if right_out {
                -1.0
            } else {
                0.0
            };
            let theme = cx.wall_theme(wall);
            let w = InWall {
                structure,
                floor,
                wall,
                line: &lines[k],
                half: structure.wall_thickness(wall) / 2.0,
                top: floor.y + wanderdelve_ground::wall_height(floor, wall),
            };
            for o in &wall.openings {
                let style = opening_style(o, theme);
                if o.glass || o.translucent {
                    let low = openings::opening_low(structure, floor, o);
                    let pane = [o.along, o.along + o.width, low, low + o.height];
                    glass_faces(&mut faces, &lines[k], wall.arc != 0.0, &style.glass, o, pane);
                }
                frame_faces(&mut faces, &w, o, style, &trim);
                window_faces(&mut faces, &w, o, style, &trim, out_sign);
                portcullis_faces(&mut faces, &w, o, style);
            }
        }
        // Its doors' leaves, their styles their openings' in walls with all the floor's walls.
        let style_at = |w: usize, n: usize| {
            let wall = &floor.walls[w];
            opening_style(&wall.openings[n], cx.wall_theme(wall))
        };
        leaf_faces(&mut faces, structure, floor, &style_at, &trim);
    }
    let marks = slab_scatter(
        structure,
        &|id| holes.get(id).cloned().unwrap_or_default(),
        &floor_theme,
    );
    slab_mark_faces(&mut faces, &marks);
    fixture_faces(&mut faces, structure);
    if structure.kind == "ship"
        && let Some(hull) = &structure.hull
    {
        hull_faces(&mut faces, hull, &outside.walls.outside, &outside.walls.inside);
    }
    // An end wall's inside wears the top floor's theme.
    let top = structure.floors.iter().max_by(|a, b| a.y.total_cmp(&b.y));
    let top_theme = top.map_or(outside, |f| floor_theme(&f.id));
    let woodgrain = serde_json::Value::from("woodgrain");
    for roof in &structure.roofs {
        let shape = roof_shape(roof, structure);
        if shape.flat {
            let ring = grown_points(&outline_points(&roof.outline), roof.overhang);
            // A balcony's walked on, so it wears the theme's floor.
            let surface = roof.surface.as_ref().unwrap_or(if roof.style == "balcony" {
                &outside.floor
            } else {
                &outside.roof
            });
            // Its underside's the top floor's ceiling, where its theme gives one.
            let under = top_theme.ceiling.as_ref().unwrap_or(surface);
            slab_fine(
                &mut faces,
                [surface, under],
                &[vec![ring]],
                roof.y + shape.thickness,
                shape.thickness,
                None,
            );
            for e in balcony_edges(roof, structure) {
                edge_faces(&mut faces, &e, outside);
            }
        } else {
            sloped_roof_faces(
                &mut faces,
                roof,
                &shape,
                roof.surface.as_ref().unwrap_or(&outside.roof),
                (&outside.walls.outside, &top_theme.walls.inside),
                outside.trim.frame.as_ref().map(|f| {
                    let worn = f.surface.as_ref().or(outside.trim.surface.as_ref());
                    (f, worn.unwrap_or(&woodgrain))
                }),
            );
            roof_horn_faces(&mut faces, roof, &shape, &trim_surface(outside));
        }
    }
    faces.settle_day(day.as_ref(), &Ambient::of(structure));
    faces.settle_spots();
    faces.settle_edges();
    // A leaning drawing is lit where its points are in the plan, then moved.
    if let Some(lean) = lean_of(structure) {
        for corner in faces.parts.iter_mut().flat_map(|p| &mut p.corners) {
            corner.at = lean(corner.at.map(f64::from)).map(|v| v as f32);
        }
    }
    faces
}

/// How a structure's drawing spreads as it rises, by its `lean`, ft out for each ft up at its
/// ground floor's outline, up to `leanTop` ft over that floor and level above it. Every point moves
/// away from the outline's middle in proportion to how far out it is, so its walls lean outward and
/// their timbers and windows fan with them, each the more the nearer a corner. Only drawn: walking
/// keeps the plan.
fn lean_of(structure: &Structure) -> Option<impl Fn([f64; 3]) -> [f64; 3]> {
    if structure.lean == 0.0 {
        return None;
    }
    let y = ground_top(structure);
    let ground = structure
        .floors
        .iter()
        .find(|f| f.y == y && !f.areas.is_empty())?;
    let ring = ground.areas.first()?;
    let span = |k: usize| {
        let (lo, hi) = ring
            .iter()
            .filter_map(|p| p.get(k))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &v| {
                (lo.min(v), hi.max(v))
            });
        ((lo + hi) / 2.0, (hi - lo) / 2.0)
    };
    let ((cx, hx), (cz, hz)) = (span(0), span(1));
    if hx <= 0.0 || hz <= 0.0 {
        return None;
    }
    let (lean, top) = (structure.lean, structure.lean_top.unwrap_or(ground.height));
    Some(move |[x, h, z]: [f64; 3]| {
        let up = (h - y).clamp(0.0, top.max(0.0));
        [
            cx + (x - cx) * (1.0 + lean * up / hx),
            h,
            cz + (z - cz) * (1.0 + lean * up / hz),
        ]
    })
}

/// What structure `s` placed at `at`, turned `turn_deg`, stands on there, in its own feet:
/// `ground(x, z)` is the ground's height in continent feet, or None off the tiles.
pub fn footings(
    s: &Structure,
    at: [f64; 3],
    turn_deg: f64,
    ground: &dyn Fn(f64, f64) -> Option<f64>,
) -> Faces {
    let (sin, cos) = turn_deg.to_radians().sin_cos();
    let height_at =
        |x: f64, z: f64| ground(at[0] + x * cos - z * sin, at[2] + x * sin + z * cos).map(|h| h - at[1]);
    let mut faces = Faces::default();
    footings::footing_faces(&mut faces, s, &height_at);
    faces.settle_edges();
    faces
}

/// Adds part `part`'s triangles to `out`, stood at `at` turned `turn_deg` about it, x toward z,
/// wearing picture `layer`, which spans `feet`, its corners pointed at their light faces' spots
/// in the placed lights' atlas when `lit` gives its placement's id.
pub fn place(
    part: &Part,
    at: [f64; 3],
    turn_deg: f64,
    layer: u32,
    feet: f64,
    lit: Option<&str>,
    out: &mut Vec<SlabVertex>,
) {
    let (s, c) = turn_deg.to_radians().sin_cos();
    let turn = |x: f64, z: f64| (x * c - z * s, x * s + z * c);
    for v in &part.corners {
        let (x, z) = turn(v.at[0] as f64, v.at[2] as f64);
        let (nx, nz) = turn(v.normal[0] as f64, v.normal[2] as f64);
        out.push(SlabVertex {
            at: [
                (at[0] + x) as f32,
                (at[1] + v.at[1] as f64) as f32,
                (at[2] + z) as f32,
            ],
            layer,
            normal: [nx as f32, v.normal[1], nz as f32],
            uv: [(v.uv[0] as f64 / feet) as f32, (v.uv[1] as f64 / feet) as f32],
            light: match lit {
                Some(id) if v.light > 0 => structure_face_key(id, v.light as i32 - 1),
                _ => 0,
            },
            spot: v.spot,
            day: v.day,
            edge: v.edge,
            edge_on: v.edge_on,
        });
    }
}

//! Structures (the old client's `render/structureMeshes.js`): a structure's floors, walls and roofs,
//! flat or sloped with their end walls,
//! as triangles in the surfaces its themes give them, made once in its own feet, then stood where
//! each placement puts it, turned about its anchor.

pub mod faces;
pub mod roofs;
pub mod shapes;
pub mod themes;
pub mod walls;

#[cfg(test)]
mod tests;

use wanderdelve_ground::{Structure, grown_points, outline_points, roof_shape};

use crate::slabs::mesh::SlabVertex;
use crate::structures::faces::{Faces, Part};
use crate::structures::roofs::sloped_roof_faces;
use crate::structures::shapes::{difference, prism};
use crate::structures::themes::theme_of;
use crate::structures::walls::{WallContext, wall_faces, wall_joins};

/// A structure's triangles, by surface, in its own feet.
pub fn build(structure: &Structure) -> Faces {
    let mut faces = Faces::default();
    let outside = theme_of(&structure.theme);
    for floor in &structure.floors {
        let inside = theme_of(if floor.theme.is_empty() {
            &structure.theme
        } else {
            &floor.theme
        });
        let areas: Vec<Vec<[f64; 2]>> = floor.areas.iter().map(|a| outline_points(a)).collect();
        // Its holes: its own, a courtyard's or a stairwell's, and its drops'.
        let mut holes: Vec<Vec<[f64; 2]>> = floor.holes.iter().map(|h| outline_points(h)).collect();
        for c in &structure.connections {
            if c.kind == "drop" && c.floor == floor.id {
                holes.push(outline_points(&c.outline));
            }
        }
        let polygons = difference(&areas, &holes);
        prism(
            &mut faces,
            &inside.floor,
            &polygons,
            floor.y,
            structure.floor_thickness(floor),
        );
        let walls: Vec<_> = floor.walls.iter().filter(|w| !w.rail).collect();
        let (lines, joins) = wall_joins(&walls, structure);
        let cx = WallContext {
            structure,
            floor,
            outside,
            inside,
            areas: &areas,
        };
        for (k, wall) in walls.iter().enumerate() {
            wall_faces(&mut faces, &cx, wall, &lines[k], &joins[k]);
        }
    }
    // An end wall's inside wears the top floor's theme.
    let top = structure.floors.iter().max_by(|a, b| a.y.total_cmp(&b.y));
    let top_theme = theme_of(match top {
        Some(f) if !f.theme.is_empty() => &f.theme,
        _ => &structure.theme,
    });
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
            prism(
                &mut faces,
                surface,
                &[vec![ring]],
                roof.y + shape.thickness,
                shape.thickness,
            );
        } else {
            sloped_roof_faces(
                &mut faces,
                &shape,
                roof.y,
                roof.surface.as_ref().unwrap_or(&outside.roof),
                &outside.walls.outside,
                &top_theme.walls.inside,
            );
        }
    }
    faces
}

/// Adds part `part`'s triangles to `out`, stood at `at` turned `turn_deg` about it, x toward z,
/// wearing picture `layer`, which spans `feet`.
pub fn place(part: &Part, at: [f64; 3], turn_deg: f64, layer: u32, feet: f64, out: &mut Vec<SlabVertex>) {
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
            ..Default::default()
        });
    }
}

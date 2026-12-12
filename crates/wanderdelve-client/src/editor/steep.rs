//! The overlay over ground too steep to walk: each such cell near where the camera looks, as a red
//! quad laid just over it, drawn as a shape.

use std::sync::Arc;

use glam::Vec3;
use wanderdelve_edit::terrain::Terrain;
use wanderdelve_ground::{CELL_FT, splits_down};
use wanderdelve_render::shapes::{Mesh, Shape, ShapeVertex, area};

/// The steepest ground characters walk, degrees.
pub const LIMIT: f64 = 50.0;
/// How far round where the camera looks the overlay reaches, feet.
pub const REACH_FT: f64 = 1500.0;
/// How far over the ground it lies, feet.
const LIFT_FT: f32 = 0.3;
const COLOR: [f32; 3] = [0.9, 0.15, 0.1];
const OPACITY: f32 = 0.55;

/// The overlay round (x, z), or None where nothing there is too steep.
pub fn overlay(terrain: &Terrain, x: f64, z: f64) -> Option<Shape> {
    let cell = |v: f64| (v / CELL_FT).floor() as i64;
    let reach = (REACH_FT / CELL_FT) as i64;
    let (cx, cz) = (cell(x), cell(z));
    let steep = terrain.too_steep(cx - reach, cz - reach, cx + reach, cz + reach, LIMIT);
    if steep.is_empty() {
        return None;
    }
    let origin = Vec3::new((cx as f64 * CELL_FT) as f32, 0.0, (cz as f64 * CELL_FT) as f32);
    let mut mesh = Mesh::default();
    for ((gx, gz), [nw, ne, sw, se]) in steep {
        let first = mesh.corners.len() as u32;
        for (di, dj, h) in [(0, 0, nw), (1, 0, ne), (0, 1, sw), (1, 1, se)] {
            mesh.corners.push(ShapeVertex {
                place: [
                    ((gx - cx + di) as f64 * CELL_FT) as f32,
                    h as f32 + LIFT_FT,
                    ((gz - cz + dj) as f64 * CELL_FT) as f32,
                ],
                normal: [0.0, 1.0, 0.0],
                uv: [0.5, 0.5],
            });
        }
        // Split as the ground's cell is, so it lies over both its faces.
        let [nw, ne, sw, se] = [first, first + 1, first + 2, first + 3];
        if splits_down(gx, gz) {
            mesh.triangles.extend_from_slice(&[nw, se, ne, nw, sw, se]);
        } else {
            mesh.triangles.extend_from_slice(&[nw, sw, ne, ne, sw, se]);
        }
    }
    Some(area(Arc::new(mesh), origin, 0.0, COLOR, OPACITY))
}

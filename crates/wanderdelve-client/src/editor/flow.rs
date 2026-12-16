//! The Flow tool's overlay: where water runs near where the camera looks, laid over the ground as
//! shapes. Each big basin's ground is tinted its own colour, streams are blue ribbons wider the
//! more drains through them, and pits are red spots. The flow itself is `wanderdelve_edit`'s.

use std::sync::Arc;

use glam::Vec3;
use wanderdelve_edit::erosion::flow::{Flow, hue};
use wanderdelve_edit::terrain::Terrain;
use wanderdelve_render::shapes::{Mesh, Shape, ShapeVertex, area};

/// How far round where the camera looks the overlay reaches, feet.
pub const REACH_FT: f64 = 4000.0;
/// Basins are tinted on every this many of the flow's cells each way.
const EVERY: usize = 2;
/// How many colours basins share, and how see-through their tint is.
const HUES: u32 = 12;
const TINT_OPACITY: f32 = 0.3;
/// How wide the narrowest stream is, feet, and how far over the ground streams and tints lie.
const STREAM_FT: f64 = 6.0;
const STREAM_LIFT_FT: f32 = 1.5;
const TINT_LIFT_FT: f32 = 0.8;
const PIT_FT: f64 = 30.0;

/// The overlay round (x, z): a shape for each colour of basin, then the streams, then the pits.
pub fn overlay(flow: &Flow, terrain: &Terrain, x: f64, z: f64) -> Vec<Shape> {
    let near = flow.near(x, z, REACH_FT, EVERY);
    let origin = Vec3::new(x as f32, 0.0, z as f32);
    let height = |at: [f64; 2]| terrain.height_at(at[0], at[1]).unwrap_or(0.0) as f32;
    let mut tints = vec![Mesh::default(); HUES as usize];
    let half = flow.cell_ft() * EVERY as f64 / 2.0;
    for &(at, basin) in &near.basins {
        let corners = [[-half, -half], [half, -half], [-half, half], [half, half]].map(|[dx, dz]| {
            let p = [at[0] + dx, at[1] + dz];
            (p, height(p) + TINT_LIFT_FT)
        });
        quad(&mut tints[(basin % HUES) as usize], origin, corners);
    }
    let mut shapes: Vec<Shape> = tints
        .into_iter()
        .enumerate()
        .filter(|(_, mesh)| !mesh.triangles.is_empty())
        .map(|(i, mesh)| {
            let [r, g, b] = hue(i as u32).map(|c| (c / 255.0) as f32);
            area(Arc::new(mesh), origin, 0.0, [r, g, b], TINT_OPACITY)
        })
        .collect();
    let mut streams = Mesh::default();
    for &(from, to, width) in &near.streams {
        let half = STREAM_FT * width / 2.0;
        let (dx, dz) = (to[0] - from[0], to[1] - from[1]);
        let length = dx.hypot(dz).max(1e-6);
        // Across the stream, and a little past each end so its pieces join.
        let (ax, az) = (-dz / length * half, dx / length * half);
        let (ex, ez) = (dx / length * half, dz / length * half);
        let ends = [
            [from[0] - ex + ax, from[1] - ez + az],
            [from[0] - ex - ax, from[1] - ez - az],
            [to[0] + ex + ax, to[1] + ez + az],
            [to[0] + ex - ax, to[1] + ez - az],
        ];
        quad(
            &mut streams,
            origin,
            ends.map(|p| (p, height(p) + STREAM_LIFT_FT)),
        );
    }
    if !streams.triangles.is_empty() {
        shapes.push(area(Arc::new(streams), origin, 0.0, [0.16, 0.35, 0.9], 0.9));
    }
    let mut pits = Mesh::default();
    for &at in &near.pits {
        let r = PIT_FT / 2.0;
        let corners = [[-r, -r], [r, -r], [-r, r], [r, r]].map(|[dx, dz]| {
            let p = [at[0] + dx, at[1] + dz];
            (p, height(at) + STREAM_LIFT_FT * 2.0)
        });
        quad(&mut pits, origin, corners);
    }
    if !pits.triangles.is_empty() {
        shapes.push(area(Arc::new(pits), origin, 0.0, [0.86, 0.12, 0.12], 0.9));
    }
    shapes
}

/// Adds a quad to `mesh`, its corners (x, z in feet, and height) in the order a, b, c, d where a
/// and d are opposite, placed from `origin`.
pub(super) fn quad(mesh: &mut Mesh, origin: Vec3, corners: [([f64; 2], f32); 4]) {
    let first = mesh.corners.len() as u32;
    for (p, y) in corners {
        mesh.corners.push(ShapeVertex {
            place: [p[0] as f32 - origin.x, y, p[1] as f32 - origin.z],
            normal: [0.0, 1.0, 0.0],
            uv: [0.5, 0.5],
        });
    }
    mesh.triangles
        .extend_from_slice(&[first, first + 2, first + 1, first + 1, first + 2, first + 3]);
}

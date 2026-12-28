//! A dungeon's masses as they're seen: their floors are slabs of the ground, and here are their
//! walls and ceilings, see-through so you can look across the whole rough, their edges drawn
//! stronger, and the markings between them as coloured lines. Where masses overlap they make one
//! space, so a wall inside another mass isn't drawn.

use std::sync::Arc;

use glam::Vec3;
use wanderdelve_world::masses::{Mark, MarkKind, Mass, ROUND_SIDES, Shape as Footprint, TOUCHING_FT};

use crate::shapes::{Mesh, Shape, ShapeVertex, area};

/// The walls' and ceilings' colour and how opaque they are.
pub const WALL_COLOR: [f32; 3] = [0.78, 0.85, 0.94];
pub const WALL_OPACITY: f32 = 0.16;
/// The edges' colour and how opaque they are, and how thick, ft.
pub const EDGE_COLOR: [f32; 3] = [0.92, 0.95, 1.0];
pub const EDGE_OPACITY: f32 = 0.75;
pub const EDGE_FT: f32 = 0.3;
/// How many edges go up a round's side.
pub const ROUND_EDGES: usize = 8;
/// How long a piece of wall is at most, ft: each piece is left out where it's inside another mass.
pub const PIECE_FT: f64 = 2.0;
/// How wide a surface mass's outline is, ft, how far over the ground it's drawn, and its colour.
pub const OUTLINE_FT: f32 = 1.0;
pub const OUTLINE_OVER_FT: f64 = 0.3;
pub const OUTLINE_COLOR: [f32; 3] = [0.55, 0.9, 0.95];
/// How wide a marking's line is, ft, and how opaque.
pub const MARK_FT: f32 = 1.2;
pub const MARK_OPACITY: f32 = 0.9;

/// A marking's colour, by its kind.
pub fn mark_color(kind: MarkKind) -> [f32; 3] {
    match kind {
        MarkKind::Door => [0.98, 0.82, 0.22],
        MarkKind::Stairs => [0.96, 0.5, 0.16],
        MarkKind::Ladder => [0.72, 0.45, 0.95],
        MarkKind::Hole => [0.9, 0.2, 0.2],
        MarkKind::Gap => [0.35, 0.82, 0.4],
    }
}

/// The shapes `masses` and `marks` are drawn with: their walls and ceilings, their edges, and a line
/// for each marking. A surface mass has no walls: `outlines` draws it.
pub fn shapes(masses: &[Mass], marks: &[Mark]) -> Vec<Shape> {
    let mut walls = Mesh::default();
    let mut edges = Mesh::default();
    for (n, m) in masses.iter().enumerate() {
        if m.is_surface() {
            continue;
        }
        let others: Vec<&Mass> = masses
            .iter()
            .enumerate()
            .filter(|(o, _)| *o != n)
            .map(|(_, o)| o)
            .collect();
        add_mass(&mut walls, &mut edges, m, &others);
    }
    let mut out = Vec::new();
    if !walls.triangles.is_empty() {
        out.push(area(Arc::new(walls), Vec3::ZERO, 0.0, WALL_COLOR, WALL_OPACITY));
    }
    if !edges.triangles.is_empty() {
        out.push(area(Arc::new(edges), Vec3::ZERO, 0.0, EDGE_COLOR, EDGE_OPACITY));
    }
    for k in marks {
        let mut line = Mesh::default();
        add_line(&mut line, v3(k.from.at), v3(k.to.at), MARK_FT);
        out.push(area(
            Arc::new(line),
            Vec3::ZERO,
            0.0,
            mark_color(k.kind),
            MARK_OPACITY,
        ));
    }
    out
}

/// The outline of each surface mass among `masses`, an edge round it: on the ground, as
/// `ground` gives its height at x, z, or where it's lifted to.
pub fn outlines(masses: &[Mass], ground: impl Fn(f64, f64) -> Option<f64>) -> Vec<Shape> {
    let mut edges = Mesh::default();
    for m in masses.iter().filter(|m| m.is_surface()) {
        let corners = m.outline();
        let y_at = |x: f64, z: f64| match m.lifted {
            true => m.at[1],
            false => ground(x, z).unwrap_or(m.at[1]) + OUTLINE_OVER_FT,
        };
        for (i, &a) in corners.iter().enumerate() {
            let b = corners[(i + 1) % corners.len()];
            let pieces = ((b[0] - a[0]).hypot(b[1] - a[1]) / PIECE_FT).ceil().max(1.0) as usize;
            let at = |t: f64| {
                let [x, z] = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                Vec3::new(x as f32, y_at(x, z) as f32, z as f32)
            };
            for p in 0..pieces {
                let (s, e) = (p as f64 / pieces as f64, (p + 1) as f64 / pieces as f64);
                add_line(&mut edges, at(s), at(e), OUTLINE_FT);
            }
        }
    }
    if edges.triangles.is_empty() {
        return Vec::new();
    }
    vec![area(
        Arc::new(edges),
        Vec3::ZERO,
        0.0,
        OUTLINE_COLOR,
        EDGE_OPACITY,
    )]
}

fn v3([x, y, z]: [f64; 3]) -> Vec3 {
    Vec3::new(x as f32, y as f32, z as f32)
}

/// Whether point `p` is inside any of `others`, not merely touching it.
fn inside_another(others: &[&Mass], [x, y, z]: [f64; 3], out: [f64; 2]) -> bool {
    let reach = TOUCHING_FT + 0.1;
    let p = [x + out[0] * reach, y, z + out[1] * reach];
    others.iter().any(|o| o.holds(p))
}

/// Mass `m`'s walls, those not inside one of `others`, and its ceiling, into `walls`, and the edges
/// round its floor and ceiling and up its corners into `edges`.
fn add_mass(walls: &mut Mesh, edges: &mut Mesh, m: &Mass, others: &[&Mass]) {
    let corners = m.outline();
    let (floor, top) = (m.at[1], m.at[1] + m.height);
    let mid = (floor + top) / 2.0;
    for (i, &a) in corners.iter().enumerate() {
        let b = corners[(i + 1) % corners.len()];
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let long = dx.hypot(dz);
        if long <= 0.0 {
            continue;
        }
        // Outward, for an outline going round either way: away from its middle.
        let mut out = [dz / long, -dx / long];
        let half = [(a[0] + b[0]) / 2.0 - m.at[0], (a[1] + b[1]) / 2.0 - m.at[2]];
        if out[0] * half[0] + out[1] * half[1] < 0.0 {
            out = [-out[0], -out[1]];
        }
        let pieces = (long / PIECE_FT).ceil().max(1.0) as usize;
        for p in 0..pieces {
            let (s, e) = (p as f64 / pieces as f64, (p + 1) as f64 / pieces as f64);
            let at = |t: f64| [a[0] + dx * t, a[1] + dz * t];
            let (pa, pb) = (at(s), at(e));
            let middle = at((s + e) / 2.0);
            if inside_another(others, [middle[0], mid, middle[1]], out) {
                continue;
            }
            let normal = [out[0] as f32, 0.0, out[1] as f32];
            quad(
                walls,
                [
                    Vec3::new(pa[0] as f32, floor as f32, pa[1] as f32),
                    Vec3::new(pb[0] as f32, floor as f32, pb[1] as f32),
                    Vec3::new(pb[0] as f32, top as f32, pb[1] as f32),
                    Vec3::new(pa[0] as f32, top as f32, pa[1] as f32),
                ],
                normal,
            );
            for y in [floor, top] {
                let lo = Vec3::new(pa[0] as f32, y as f32, pa[1] as f32);
                let hi = Vec3::new(pb[0] as f32, y as f32, pb[1] as f32);
                add_line(edges, lo, hi, EDGE_FT);
            }
        }
        // A round's edges up its side are a few of its corners', not every one.
        let upright = m.shape == Footprint::Box || i % (ROUND_SIDES / ROUND_EDGES) == 0;
        if upright && !inside_another(others, [a[0], mid, a[1]], out) {
            let lo = Vec3::new(a[0] as f32, floor as f32, a[1] as f32);
            let hi = Vec3::new(a[0] as f32, top as f32, a[1] as f32);
            add_line(edges, lo, hi, EDGE_FT);
        }
    }
    // The ceiling, a fan round its middle.
    let first = walls.corners.len() as u32;
    let centre = [m.at[0] as f32, top as f32, m.at[2] as f32];
    walls.corners.push(vertex(centre, [0.0, -1.0, 0.0]));
    for c in &corners {
        walls
            .corners
            .push(vertex([c[0] as f32, top as f32, c[1] as f32], [0.0, -1.0, 0.0]));
    }
    let n = corners.len() as u32;
    for i in 0..n {
        walls
            .triangles
            .extend_from_slice(&[first, first + 1 + i, first + 1 + (i + 1) % n]);
    }
}

pub(crate) fn vertex(place: [f32; 3], normal: [f32; 3]) -> ShapeVertex {
    ShapeVertex {
        place,
        normal,
        uv: [0.5, 0.5],
    }
}

/// A four-cornered piece into `mesh`, its corners going round.
pub(crate) fn quad(mesh: &mut Mesh, corners: [Vec3; 4], normal: [f32; 3]) {
    let first = mesh.corners.len() as u32;
    for c in corners {
        mesh.corners.push(vertex(c.to_array(), normal));
    }
    mesh.triangles
        .extend_from_slice(&[first, first + 1, first + 2, first, first + 2, first + 3]);
}

/// A line from `a` to `b`, `wide` feet across, into `mesh`: two strips crossed along it, so it's
/// seen from any side.
pub(crate) fn add_line(mesh: &mut Mesh, a: Vec3, b: Vec3, wide: f32) {
    let along = b - a;
    if along.length_squared() <= 0.0 {
        return;
    }
    let dir = along.normalize();
    let first = if dir.y.abs() > 0.99 {
        Vec3::X
    } else {
        dir.cross(Vec3::Y).normalize()
    };
    let second = dir.cross(first).normalize();
    for side in [first, second] {
        let h = side * (wide / 2.0);
        quad(mesh, [a - h, b - h, b + h, a + h], side.cross(dir).to_array());
    }
}

#[cfg(test)]
#[path = "masses_tests.rs"]
mod tests;

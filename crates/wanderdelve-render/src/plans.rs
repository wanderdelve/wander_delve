//! A dungeon's floor plans as the floor plan view draws them: each floor's plan at its height, see
//! through, its walls low and bright with gaps where their openings are, and simple stepped ribbons
//! for its stairs.

use std::sync::Arc;

use glam::Vec3;

use crate::masses::{add_line, quad, vertex};
use crate::shapes::{Mesh, Shape, area};

/// How high a wall stands in the view, ft.
pub const WALL_FT: f32 = 4.0;
/// The floors', walls' and stairs' colours, and how opaque each is.
pub const FLOOR_COLOR: [f32; 3] = [0.67, 0.69, 0.75];
pub const FLOOR_OPACITY: f32 = 0.3;
pub const WALL_COLOR: [f32; 3] = [0.9, 0.92, 0.96];
pub const WALL_OPACITY: f32 = 0.7;
pub const STAIRS_COLOR: [f32; 3] = [0.96, 0.63, 0.29];
pub const STAIRS_OPACITY: f32 = 0.9;

/// What the view draws of a dungeon's structures, in the dungeon's feet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plans {
    pub floors: Vec<PlanFloor>,
    pub stairs: Vec<PlanStair>,
}

/// One floor of a placed structure.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlanFloor {
    /// The structure's name, and the floor's.
    pub structure: String,
    pub name: String,
    pub y: f64,
    /// Its outlines, [x, z] ft.
    pub areas: Vec<Vec<[f64; 2]>>,
    /// Its walls, each stretch between openings from one end to the other.
    pub walls: Vec<[[f64; 2]; 2]>,
    pub rooms: Vec<PlanRoom>,
}

/// A room drawn on a floor, and the mass it was drafted from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlanRoom {
    pub name: String,
    pub outline: Vec<[f64; 2]>,
    pub mass: Option<String>,
    /// The hue it's coloured, degrees: one for each space its masses make. None draws it plain.
    pub hue: Option<f64>,
}

/// How opaque a room's colour is.
pub const ROOM_OPACITY: f32 = 0.35;

/// The colour of `hue` degrees, middling bright and soft.
pub fn room_color(hue: f64) -> [f32; 3] {
    let (s, l) = (0.45f32, 0.55f32);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let h = (hue.rem_euclid(360.0) / 60.0) as f32;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let [r, g, b] = match h as u32 {
        0 => [c, x, 0.0],
        1 => [x, c, 0.0],
        2 => [0.0, c, x],
        3 => [0.0, x, c],
        4 => [x, 0.0, c],
        _ => [c, 0.0, x],
    };
    let m = l - c / 2.0;
    [r + m, g + m, b + m]
}

/// Stairs or a ramp from its foot to its head, [x, y, z] ft, `width` ft across.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlanStair {
    pub foot: [f64; 3],
    pub head: [f64; 3],
    pub width: f64,
}

/// The shapes `plans` are drawn with.
pub fn shapes(plans: &Plans) -> Vec<Shape> {
    let (mut floors, mut walls, mut stairs) = (Mesh::default(), Mesh::default(), Mesh::default());
    let mut rooms: Vec<(u64, Mesh)> = Vec::new();
    for f in &plans.floors {
        let y = f.y as f32;
        for ring in &f.areas {
            fill(&mut floors, ring, y);
        }
        for r in &f.rooms {
            let Some(hue) = r.hue else { continue };
            let key = hue.to_bits();
            let at = match rooms.iter().position(|(k, _)| *k == key) {
                Some(at) => at,
                None => {
                    rooms.push((key, Mesh::default()));
                    rooms.len() - 1
                }
            };
            fill(&mut rooms[at].1, &r.outline, y + 0.15);
        }
        for [a, b] in &f.walls {
            let (dx, dz) = ((b[0] - a[0]) as f32, (b[1] - a[1]) as f32);
            let long = dx.hypot(dz).max(1e-4);
            let corners = [
                Vec3::new(a[0] as f32, y, a[1] as f32),
                Vec3::new(b[0] as f32, y, b[1] as f32),
                Vec3::new(b[0] as f32, y + WALL_FT, b[1] as f32),
                Vec3::new(a[0] as f32, y + WALL_FT, a[1] as f32),
            ];
            quad(&mut walls, corners, [dz / long, 0.0, -dx / long]);
        }
    }
    for s in &plans.stairs {
        let v = |p: [f64; 3]| Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
        let (foot, head) = (v(s.foot), v(s.head));
        let flat = Vec3::new(head.x - foot.x, 0.0, head.z - foot.z);
        let side = match flat.length() > 1e-4 {
            true => Vec3::new(-flat.z, 0.0, flat.x).normalize() * (s.width as f32 / 2.0),
            false => Vec3::X * (s.width as f32 / 2.0),
        };
        add_line(&mut stairs, foot - side, head - side, 0.6);
        add_line(&mut stairs, foot + side, head + side, 0.6);
        let treads = ((head.y - foot.y).abs() / 2.0).ceil().max(1.0) as usize;
        for i in 0..=treads {
            let at = foot.lerp(head, i as f32 / treads as f32);
            add_line(&mut stairs, at - side, at + side, 0.4);
        }
    }
    let mut out = Vec::new();
    for (key, mesh) in rooms {
        out.push(area(
            Arc::new(mesh),
            Vec3::ZERO,
            0.0,
            room_color(f64::from_bits(key)),
            ROOM_OPACITY,
        ));
    }
    for (mesh, color, opacity) in [
        (floors, FLOOR_COLOR, FLOOR_OPACITY),
        (walls, WALL_COLOR, WALL_OPACITY),
        (stairs, STAIRS_COLOR, STAIRS_OPACITY),
    ] {
        if !mesh.triangles.is_empty() {
            out.push(area(Arc::new(mesh), Vec3::ZERO, 0.0, color, opacity));
        }
    }
    out
}

/// `ring` filled flat at height `y`, concave or not.
fn fill(mesh: &mut Mesh, ring: &[[f64; 2]], y: f32) {
    let coords: Vec<f64> = ring.iter().flat_map(|p| [p[0], p[1]]).collect();
    let first = mesh.corners.len() as u32;
    for &[x, z] in ring {
        mesh.corners
            .push(vertex([x as f32, y, z as f32], [0.0, 1.0, 0.0]));
    }
    let triangles = earcutr::earcut(&coords, &[], 2).unwrap_or_default();
    mesh.triangles
        .extend(triangles.into_iter().map(|t| first + t as u32));
}

#[cfg(test)]
#[path = "plans_tests.rs"]
mod tests;

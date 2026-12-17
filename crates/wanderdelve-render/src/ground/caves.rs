//! Caves' rock, from their networks' bakes, as players see it (the old client's
//! `create/caveBakeMesh.js`). Inside a mouth, which the ground leaves out, the bake's triangles
//! that lie along the ground, facing up near its height, are drawn as the ground. The rest is rock:
//! its network's cave theme's colours, textures and grain, its floors' where a character can walk,
//! and near the ground the day's light and the ground's colour on it, fading `DAY_FT` down.

use bytemuck::{Pod, Zeroable};
use wanderdelve_ground::cave_themes::CaveTheme;

use crate::looks::LOOKS;

/// How far under the ground the day's light and the ground's colour reach the rock.
const DAY_FT: f64 = 12.0;
/// How near the ground a triangle in a mouth is, and how much it faces up, to be drawn as the
/// ground.
const ALONG_FT: f64 = 2.0;
const ALONG_UP: f64 = 0.5;
/// The steepest a character walks up, degrees.
const WALK_DEG: f64 = 50.0;

/// A corner of a cave's mesh, as the cave shader reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct CaveVertex {
    pub at: [f32; 3],
    /// Its stone's grain, its number among `cave_themes::GRAINS`.
    pub theme: f32,
    pub normal: [f32; 3],
    /// How much of the day reaches it, 0 to 1: 1 at the ground, 0 `DAY_FT` under.
    pub day: f32,
    /// The rock's own colour, 0 to 1 as the old client takes it, or the ground's, linear, where
    /// it's drawn as the ground.
    pub color: [f32; 3],
    /// 1 where it's drawn as the ground, in a mouth, else 0.
    pub ground: f32,
    /// The ground's colour near it, sRGB.
    pub ground_color: [f32; 3],
    /// Looks with the textures of its rock and its floors, by id, or -1 for none.
    pub looks: [f32; 2],
}

/// What a cave's mesh needs of the ground round it.
pub trait CaveGround {
    /// The ground's height at (x, z), or None where there's none.
    fn height_at(&self, x: f64, z: f64) -> Option<f64>;
    /// Whether (x, z) is in a cave mouth, where the ground's left out.
    fn in_mouth(&self, x: f64, z: f64) -> bool;
    /// The ground's colour at (x, z), sRGB.
    fn color_at(&self, x: f64, z: f64) -> [f32; 3];
}

/// Looks with the textures of `theme`'s rock and its floors, by id, or -1 for none.
pub(crate) fn looks_of(theme: &CaveTheme) -> [f32; 2] {
    theme.textures().map(|names| {
        let look = names.into_iter().flatten().find_map(|n| LOOKS.with_texture(n));
        look.map_or(-1.0, |id| id as f32)
    })
}

/// A network's mesh, its sections each given as positions (three numbers a corner, continent
/// feet) and triangles' indices, drawn in cave theme `theme`: a triangle list.
pub fn cave_mesh<'a>(
    sections: impl Iterator<Item = (&'a [f64], &'a [u32])>,
    theme: &CaveTheme,
    ground: &dyn CaveGround,
) -> Vec<CaveVertex> {
    let walk_up = WALK_DEG.to_radians().cos();
    let (rock, floor, grain) = (theme.rock, theme.floor, theme.grain_number());
    let looks = looks_of(theme);
    let unit = |c: [u8; 3]| c.map(|v| f32::from(v) / 255.0);
    let linear = |c: [f32; 3]| {
        c.map(|v| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        })
    };
    let mut out = Vec::new();
    for (p, indices) in sections {
        let count = p.len() / 3;
        let at = |v: usize| [p[v * 3], p[v * 3 + 1], p[v * 3 + 2]];
        let normals = vertex_normals(p, indices, count);
        let under: Vec<f64> = (0..count)
            .map(|v| {
                let [x, y, z] = at(v);
                ground.height_at(x, z).map_or(f64::INFINITY, |g| g - y)
            })
            .collect();
        for t in indices.as_chunks::<3>().0 {
            let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
            let mid: [f64; 3] = std::array::from_fn(|k| (at(a)[k] + at(b)[k] + at(c)[k]) / 3.0);
            let along = ground.in_mouth(mid[0], mid[2])
                && ground
                    .height_at(mid[0], mid[2])
                    .is_some_and(|g| (g - mid[1]).abs() <= ALONG_FT)
                && face_up(p, a, b, c) >= ALONG_UP;
            for v in [a, b, c] {
                let [x, y, z] = at(v);
                let normal = normals[v];
                let day = (1.0 - under[v] / DAY_FT).clamp(0.0, 1.0) as f32;
                let near = if day > 0.0 || along {
                    ground.color_at(x, z)
                } else {
                    [0.0; 3]
                };
                let color = if along {
                    linear(near)
                } else if f64::from(normal[1]) >= walk_up {
                    unit(floor)
                } else {
                    unit(rock)
                };
                out.push(CaveVertex {
                    at: [x as f32, y as f32, z as f32],
                    theme: grain as f32,
                    normal,
                    day,
                    color,
                    ground: if along { 1.0 } else { 0.0 },
                    ground_color: near,
                    looks,
                });
            }
        }
    }
    out
}

/// How much triangle a, b, c faces up: its unit normal's y.
fn face_up(p: &[f64], a: usize, b: usize, c: usize) -> f64 {
    let n = cross(p, a, b, c);
    n[1] / n[0].hypot(n[1]).hypot(n[2]).max(1e-12)
}

fn cross(p: &[f64], a: usize, b: usize, c: usize) -> [f64; 3] {
    let u = [
        p[b * 3] - p[a * 3],
        p[b * 3 + 1] - p[a * 3 + 1],
        p[b * 3 + 2] - p[a * 3 + 2],
    ];
    let w = [
        p[c * 3] - p[a * 3],
        p[c * 3 + 1] - p[a * 3 + 1],
        p[c * 3 + 2] - p[a * 3 + 2],
    ];
    [
        u[1] * w[2] - u[2] * w[1],
        u[2] * w[0] - u[0] * w[2],
        u[0] * w[1] - u[1] * w[0],
    ]
}

/// Each corner's normal: the sum of its triangles' normals, weighted by their areas, made unit.
fn vertex_normals(p: &[f64], indices: &[u32], count: usize) -> Vec<[f32; 3]> {
    let mut sum = vec![[0.0f64; 3]; count];
    for t in indices.as_chunks::<3>().0 {
        let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
        let n = cross(p, a, b, c);
        for v in [a, b, c] {
            for k in 0..3 {
                sum[v][k] += n[k];
            }
        }
    }
    sum.iter()
        .map(|n| {
            let l = n[0].hypot(n[1]).hypot(n[2]);
            let l = if l > 0.0 { l } else { 1.0 };
            [(n[0] / l) as f32, (n[1] / l) as f32, (n[2] / l) as f32]
        })
        .collect()
}

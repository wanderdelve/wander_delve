//! The lips in a Land's caves: the edges of the floors a character walks where they can step or
//! drop off but not walk back up, judged on the floors the game bakes, by the game's own moves. A
//! way back that needs a jump doesn't count. The floor view (#595) draws them red over the floors.

use std::collections::HashMap;
use std::sync::Arc;

use glam::Vec3;
use wanderdelve_ground::{Ground, Result, STEP_FT, max_climb};
use wanderdelve_nav::{NavGround, reaches, standing_on};
use wanderdelve_render::shapes::{Mesh, Shape, ShapeVertex, area};

/// How long a stretch of edge is judged at once, ft.
const STRETCH_FT: f64 = 1.0;
/// How far in from an edge a walker starts, and how far out past it they go, ft.
const IN_FT: f64 = 0.5;
const OUT_FT: f64 = 1.5;
/// How far under an edge the ground past it has to be for it to count as a drop, ft.
const DROP_FT: f64 = 0.5;
/// The red, sRGB, how wide it lies along the floor, and how far over it, ft.
pub const RED: [f32; 3] = [0.9, 0.12, 0.1];
const WIDE_FT: f32 = 1.0;
const LIFT_FT: f32 = 0.3;

/// A stretch of a lip: its ends, at the floor's height, and the way out over the drop, in x-z.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lip {
    pub from: [f64; 3],
    pub to: [f64; 3],
    pub out: [f64; 2],
}

/// A triangle, its corners in continent feet, wound to face the air.
pub type Triangle = [[f64; 3]; 3];

/// The triangles of the Land's caves' bakes and their joins, as the game walks them.
pub fn cave_triangles(g: &Ground) -> Result<Vec<Triangle>> {
    let mut out = Vec::new();
    let mut take = |p: &[f64], indices: &[u32]| {
        let at = |v: u32| [p[v as usize * 3], p[v as usize * 3 + 1], p[v as usize * 3 + 2]];
        for t in indices.as_chunks::<3>().0 {
            out.push([at(t[0]), at(t[1]), at(t[2])]);
        }
    };
    for b in g.cave_boxes()?.iter() {
        if let Some(bake) = g.cave_cut_of(&b.slug)? {
            for (p, indices) in bake.meshes() {
                take(p, indices);
            }
        }
    }
    for piece in g.cave_joins()? {
        let (p, indices) = piece.mesh();
        take(&p, &indices);
    }
    Ok(out)
}

/// The Land's caves' lips, on ground `g`.
pub fn cave_lips(g: &Ground) -> Result<Vec<Lip>> {
    Ok(lips(g, &cave_triangles(g)?))
}

/// Triangle t's normal, made unit, or None for one with no area.
fn normal(t: &Triangle) -> Option<[f64; 3]> {
    let u: [f64; 3] = std::array::from_fn(|k| t[1][k] - t[0][k]);
    let w: [f64; 3] = std::array::from_fn(|k| t[2][k] - t[0][k]);
    let n = [
        u[1] * w[2] - u[2] * w[1],
        u[2] * w[0] - u[0] * w[2],
        u[0] * w[1] - u[1] * w[0],
    ];
    let l = n[0].hypot(n[1]).hypot(n[2]);
    (l > 1e-9).then(|| n.map(|v| v / l))
}

/// The lips among `triangles`, on ground `g`: the stretches of the edges of the floors a character
/// walks on, those no other such floor shares, where a walker goes out over the edge but can't walk
/// back.
pub fn lips(g: &dyn NavGround, triangles: &[Triangle]) -> Vec<Lip> {
    let walk_up = max_climb().atan().cos();
    let floors: Vec<&Triangle> = triangles
        .iter()
        .filter(|t| normal(t).is_some_and(|n| n[1] >= walk_up))
        .collect();
    let key = |p: [f64; 3]| p.map(|v| (v * 100.0).round() as i64);
    let mut shared: HashMap<([i64; 3], [i64; 3]), usize> = HashMap::new();
    for t in &floors {
        for k in 0..3 {
            let (a, b) = (key(t[k]), key(t[(k + 1) % 3]));
            *shared.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    let edges: Vec<(Triangle, usize)> = floors
        .iter()
        .flat_map(|t| (0..3).map(move |k| (**t, k)))
        .filter(|(t, k)| {
            let (a, b) = (key(t[*k]), key(t[(k + 1) % 3]));
            shared[&(a.min(b), a.max(b))] == 1
        })
        .collect();
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let part = edges.len().div_ceil(threads).max(1);
    let mut out: Vec<Lip> = std::thread::scope(|scope| {
        let parts: Vec<_> = edges
            .chunks(part)
            .map(|edges| {
                scope.spawn(|| {
                    edges
                        .iter()
                        .flat_map(|&(t, k)| edge_lips(g, &t, k))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        parts
            .into_iter()
            .flat_map(|p| p.join().expect("a lip's thread"))
            .collect()
    });
    out.sort_by(|a, b| a.from.partial_cmp(&b.from).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// The lips along triangle t's kth edge.
fn edge_lips(g: &dyn NavGround, t: &Triangle, k: usize) -> Vec<Lip> {
    let (a, b) = (t[k], t[(k + 1) % 3]);
    let middle = [0, 2].map(|d| (t[0][d] + t[1][d] + t[2][d]) / 3.0);
    let along = [b[0] - a[0], b[2] - a[2]];
    let long = along[0].hypot(along[1]);
    if long < 1e-6 {
        return Vec::new();
    }
    // Square to the edge, away from the triangle's middle.
    let mut out = [along[1] / long, -along[0] / long];
    if (a[0] - middle[0]) * out[0] + (a[2] - middle[1]) * out[1] < 0.0 {
        out = [-out[0], -out[1]];
    }
    let stretches = (long / STRETCH_FT).ceil().max(1.0) as usize;
    let at = |f: f64| -> [f64; 3] { std::array::from_fn(|d| a[d] + (b[d] - a[d]) * f) };
    let mut found = Vec::new();
    for s in 0..stretches {
        let (f0, f1) = (s as f64 / stretches as f64, (s + 1) as f64 / stretches as f64);
        let m = at((f0 + f1) / 2.0);
        if drops_without_way_back(g, m, out) {
            found.push(Lip {
                from: at(f0),
                to: at(f1),
                out,
            });
        }
    }
    found
}

/// Whether a walker at the edge at `m` going `out` drops off it and can't walk back.
fn drops_without_way_back(g: &dyn NavGround, m: [f64; 3], out: [f64; 2]) -> bool {
    let stand = |x: f64, z: f64, feet: f64| -> Option<[f64; 3]> {
        let s = g.at(x, z).ok()??;
        Some([x, standing_on(g, &s, feet), z])
    };
    let Some(inner) = stand(m[0] - out[0] * IN_FT, m[2] - out[1] * IN_FT, m[1] + STEP_FT) else {
        return false;
    };
    let Some(outer) = stand(m[0] + out[0] * OUT_FT, m[2] + out[1] * OUT_FT, inner[1]) else {
        return false;
    };
    outer[1] < inner[1] - DROP_FT && reaches(g, inner, outer) && !reaches(g, outer, inner)
}

/// Lips drawn red, lying along the floor on the side you'd walk back to, a little over it.
pub fn lip_shapes(lips: &[Lip]) -> Vec<Shape> {
    let Some(first) = lips.first() else {
        return Vec::new();
    };
    let origin = Vec3::new(first.from[0] as f32, 0.0, first.from[2] as f32);
    let mut mesh = Mesh::default();
    let corner = |p: [f64; 3], back: f32, out: [f64; 2]| ShapeVertex {
        place: [
            p[0] as f32 - origin.x - out[0] as f32 * back,
            p[1] as f32 + LIFT_FT,
            p[2] as f32 - origin.z - out[1] as f32 * back,
        ],
        normal: [0.0, 1.0, 0.0],
        uv: [0.5, 0.5],
    };
    for lip in lips {
        let n = mesh.corners.len() as u32;
        mesh.corners.extend([
            corner(lip.from, 0.0, lip.out),
            corner(lip.to, 0.0, lip.out),
            corner(lip.from, WIDE_FT, lip.out),
            corner(lip.to, WIDE_FT, lip.out),
        ]);
        // Both ways round, so it's seen from over it whichever way the edge ran.
        mesh.triangles.extend_from_slice(&[
            n,
            n + 1,
            n + 2,
            n + 1,
            n + 3,
            n + 2,
            n,
            n + 2,
            n + 1,
            n + 1,
            n + 2,
            n + 3,
        ]);
    }
    vec![area(Arc::new(mesh), origin, 0.0, RED, 0.95)]
}

#[cfg(test)]
#[path = "cave_lips_tests.rs"]
mod tests;

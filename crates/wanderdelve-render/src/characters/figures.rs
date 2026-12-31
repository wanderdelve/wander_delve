//! Characters as the renderer draws them (`passes/characters.rs`): each look's body as a mesh
//! made once, and each frame's figures, a mesh with its bones posed and placed in the world.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3};

use super::math::cross;
use super::weapons::Item;
use wanderdelve_models::body::BodyMesh;

/// One corner of a body: where it rests, its color (linear), the bones it follows and how much
/// each carries, whether it's chain mail, and its normal smoothed across the faces meeting there,
/// which the rim light follows.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable, PartialEq)]
pub struct FigureVertex {
    pub at: [f32; 3],
    pub color: [f32; 3],
    /// 32-bit, as 16-bit vertex integers read wrong on some phones' GPUs.
    pub bones: [u32; 4],
    pub weights: [f32; 4],
    /// 1 on chain mail, then 1 where it shines by itself, its color the same in any light.
    pub flags: [f32; 2],
    pub normal: [f32; 3],
    /// Two marks the shader draws over it, packed (style 0 for none).
    pub marks: [[u32; 4]; 2],
    /// Where its marks are drawn from: where it rests, or a serpent's body laid out straight.
    pub pattern_at: [f32; 3],
}

/// A body's mesh, made once for every figure of its look, and an id the renderer keeps it by.
#[derive(Debug)]
pub struct FigureMesh {
    pub id: u64,
    pub vertices: Vec<FigureVertex>,
    /// How many bones it has.
    pub bones: usize,
    /// The middle of the box round its body at rest, which it's lit from.
    pub middle: [f32; 3],
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

impl FigureMesh {
    /// The mesh of a body, its colors made linear, as lighting works.
    pub fn of(body: &BodyMesh) -> FigureMesh {
        let n = body.positions.len() / 3;
        let normals = smooth_normals(&body.positions);
        let vertices = (0..n)
            .map(|i| FigureVertex {
                at: [0, 1, 2].map(|k| body.positions[i * 3 + k]),
                color: [0, 1, 2].map(|k| linear(body.colors[i * 3 + k])),
                bones: [0, 1, 2, 3].map(|k| u32::from(body.skin_index[i * 4 + k])),
                weights: [0, 1, 2, 3].map(|k| body.skin_weight[i * 4 + k]),
                flags: [
                    body.mail[i],
                    f32::from(u8::from(body.glow || body.glows.get(i).copied().unwrap_or(false))),
                ],
                normal: normals[i],
                marks: body.patterns.get(i).copied().unwrap_or([[0; 4]; 2]),
                pattern_at: [0, 1, 2].map(|k| {
                    body.pattern_at
                        .get(i * 3 + k)
                        .copied()
                        .unwrap_or(body.positions[i * 3 + k])
                }),
            })
            .enumerate()
            .map(|(i, mut v)| {
                // A flowing corner: its surface past glow's 1, where it is on its pattern where
                // its marks would be drawn from, and its sway and seed in its second mark.
                if let Some(f) = body.flows.get(i).filter(|f| f[0] > 0.0) {
                    v.flags[1] = 1.0 + f[0];
                    v.pattern_at = [f[1], f[2], f[3]];
                    v.marks = [[0; 4], [f[4].to_bits(), f[5] as u32, 0, 0]];
                }
                v
            })
            .collect();
        let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for p in body.positions.chunks(3) {
            for k in 0..3 {
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            }
        }
        let middle = if n == 0 {
            [0.0; 3]
        } else {
            [0, 1, 2].map(|k| (low[k] + high[k]) / 2.0)
        };
        FigureMesh {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            vertices,
            bones: body.bones.len(),
            middle,
        }
    }
}

impl FigureMesh {
    /// The mesh of a body holding `items`, in its hands or put away, each riding its bone as
    /// characterMesh.js hangs it. Items aren't chain mail, and their normals are their own.
    pub fn holding(body: &BodyMesh, items: &[Item], in_hand: bool) -> FigureMesh {
        let mut mesh = FigureMesh::of(body);
        for item in items {
            let place = if in_hand { &item.in_hand } else { &item.away };
            let Some(bone) = body.bones.iter().position(|b| b.name == place.bone) else {
                continue;
            };
            let rest = Vec3::from_array(body.bones[bone].at.map(|v| v as f32));
            let [x, y, z, w] = place.turn.map(|v| v as f32);
            let turn = Quat::from_xyzw(x, y, z, w);
            let at = rest + Vec3::from_array(place.at.map(|v| v as f32));
            let positions: Vec<f32> = item
                .positions
                .chunks(3)
                .flat_map(|p| (at + turn * Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32)).to_array())
                .collect();
            let normals = smooth_normals(&positions);
            mesh.vertices
                .extend((0..positions.len() / 3).map(|i| FigureVertex {
                    at: [0, 1, 2].map(|k| positions[i * 3 + k]),
                    color: [0, 1, 2].map(|k| linear(item.colors[i * 3 + k] as f32)),
                    bones: [bone as u32, 0, 0, 0],
                    weights: [1.0, 0.0, 0.0, 0.0],
                    flags: [0.0, 0.0],
                    normal: normals[i],
                    marks: [[0; 4]; 2],
                    pattern_at: [0, 1, 2].map(|k| positions[i * 3 + k]),
                }));
        }
        mesh
    }
}

/// How sharply two faces can meet and still be shaded as one smooth surface, in degrees. Sharper
/// edges stay hard, as a crease.
pub const CREASE_DEGREES: f64 = 60.0;

/// Each corner's normal: the average of the faces meeting where it is that turn less than
/// CREASE_DEGREES from its own face, weighted by their areas, corners nearer than a thousandth of
/// a foot being one. So gentle curves shade smooth and sharp edges stay hard.
pub(super) fn smooth_normals(positions: &[f32]) -> Vec<[f32; 3]> {
    let corners = positions.len() / 3;
    let mut places: std::collections::HashMap<[i64; 3], usize> = std::collections::HashMap::new();
    let which: Vec<usize> = (0..corners)
        .map(|c| {
            let key = [0, 1, 2].map(|k| (f64::from(positions[c * 3 + k]) * 1000.0).round() as i64);
            let next = places.len();
            *places.entry(key).or_insert(next)
        })
        .collect();
    let mut faces = vec![[0.0f64; 3]; corners / 3];
    for (f, n) in faces.iter_mut().enumerate() {
        let p = |c: usize, k: usize| f64::from(positions[(f * 3 + c) * 3 + k]);
        let a = [0, 1, 2].map(|k| p(1, k) - p(0, k));
        let b = [0, 1, 2].map(|k| p(2, k) - p(0, k));
        *n = cross(a, b);
    }
    let length = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let unit = |v: [f64; 3]| {
        let l = length(v);
        if l > 1e-12 { v.map(|x| x / l) } else { [0.0; 3] }
    };
    let units: Vec<[f64; 3]> = faces.iter().map(|&n| unit(n)).collect();
    // The faces with a corner at each place.
    let mut at_place: Vec<Vec<usize>> = vec![Vec::new(); places.len()];
    for c in 0..corners {
        at_place[which[c]].push(c / 3);
    }
    let least = CREASE_DEGREES.to_radians().cos();
    (0..corners)
        .map(|c| {
            let own = units[c / 3];
            let mut s = [0.0f64; 3];
            for &f in &at_place[which[c]] {
                let u = units[f];
                if own[0] * u[0] + own[1] * u[1] + own[2] * u[2] >= least {
                    for k in 0..3 {
                        s[k] += faces[f][k];
                    }
                }
            }
            // A face with no size is turned up.
            let n = if length(s) > 1e-12 {
                unit(s)
            } else if length(own) > 0.5 {
                own
            } else {
                [0.0, 1.0, 0.0]
            };
            n.map(|v| v as f32)
        })
        .collect()
}

/// An sRGB channel as linear light.
fn linear(v: f32) -> f32 {
    if v < 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// A figure to draw: its mesh, and each of its bones' skinning matrix, column by column, in the
/// world.
#[derive(Debug, Clone)]
pub struct Figure {
    pub mesh: Arc<FigureMesh>,
    pub matrices: Vec<[f32; 16]>,
    /// Where it stands, and its middle, in the world.
    pub foot: [f32; 3],
    pub middle: [f32; 3],
    /// Drawn see-through.
    pub stealthed: bool,
    /// Where the shader's marks fall on it, under MARK_SEEDS: its own for each unit, so two mobs
    /// of a look wear their spots, stripes and tattoos differently. 0 draws them as the look does.
    pub seed: u32,
}

/// How many places a figure's marks may fall.
pub const MARK_SEEDS: u32 = 997;

impl Figure {
    /// A figure of `mesh` posed by `pose` (clips.rs's Rig::pose), standing at `at` turned `yaw`
    /// radians about up, as three.js turns an object.
    pub fn placed(mesh: Arc<FigureMesh>, pose: &[[f32; 16]], at: [f32; 3], yaw: f32) -> Figure {
        let place = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), Vec3::from(at));
        let matrices = pose
            .iter()
            .map(|m| (place * Mat4::from_cols_array(m)).to_cols_array())
            .collect();
        let middle = (place * Vec3::from(mesh.middle).extend(1.0))
            .truncate()
            .to_array();
        Figure {
            mesh,
            matrices,
            foot: at,
            middle,
            stealthed: false,
            seed: 0,
        }
    }
}

/// What the characters pass draws this frame.
pub type SharedFigures = Arc<Mutex<Vec<Figure>>>;

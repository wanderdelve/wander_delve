//! A structure's triangles as they're made, kept by the surface each wears, in the structure's own
//! feet, each facing out with its own flat normal and its picture laid in feet (`slabs::mesh`'s
//! `triangle`, with a picture a foot across).

use serde_json::Value;

use crate::slabs::mesh::{SlabVertex, V3, add, cross, dot, sub, triangle};

/// The triangles wearing one surface.
#[derive(Debug, Clone)]
pub struct Part {
    pub surface: Value,
    pub corners: Vec<SlabVertex>,
}

/// Triangles kept by surface.
#[derive(Debug, Default)]
pub struct Faces {
    pub parts: Vec<Part>,
}

impl Faces {
    fn into(&mut self, surface: &Value) -> &mut Vec<SlabVertex> {
        let k = match self.parts.iter().position(|p| p.surface == *surface) {
            Some(k) => k,
            None => {
                self.parts.push(Part {
                    surface: surface.clone(),
                    corners: Vec::new(),
                });
                self.parts.len() - 1
            }
        };
        &mut self.parts[k].corners
    }

    /// A triangle facing about `facing`, `flat` its corners' places across its picture in feet.
    pub fn tri(&mut self, surface: &Value, corners: [V3; 3], flat: [[f64; 2]; 3], facing: V3) {
        triangle(self.into(surface), corners, flat, facing, 0, 1.0);
    }

    /// A triangle lit smooth, each corner with its own unit normal, wound to face where they point.
    pub fn smooth_tri(&mut self, surface: &Value, corners: [V3; 3], flat: [[f64; 2]; 3], normals: [V3; 3]) {
        let face = cross(sub(corners[1], corners[0]), sub(corners[2], corners[0]));
        if dot(face, face) < 1e-18 {
            return;
        }
        let mean = add(add(normals[0], normals[1]), normals[2]);
        let order = if dot(face, mean) >= 0.0 {
            [0, 1, 2]
        } else {
            [0, 2, 1]
        };
        let into = self.into(surface);
        for i in order {
            into.push(SlabVertex {
                at: corners[i].map(|v| v as f32),
                normal: normals[i].map(|v| v as f32),
                uv: flat[i].map(|v| v as f32),
                ..Default::default()
            });
        }
    }

    /// A flat four-cornered piece facing about `facing`, as its two triangles.
    pub fn quad(&mut self, surface: &Value, c: [V3; 4], flat: [[f64; 2]; 4], facing: V3) {
        self.tri(surface, [c[0], c[1], c[2]], [flat[0], flat[1], flat[2]], facing);
        self.tri(surface, [c[0], c[2], c[3]], [flat[0], flat[2], flat[3]], facing);
    }

    /// How many triangles there are.
    pub fn triangles(&self) -> usize {
        self.parts.iter().map(|p| p.corners.len() / 3).sum()
    }
}

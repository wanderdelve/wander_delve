//! A structure's triangles as they're made, kept by the surface each wears, in the structure's own
//! feet, each facing out with its own flat normal and its picture laid in feet (`slabs::mesh`'s
//! `triangle`, with a picture a foot across).

use serde_json::Value;

use crate::slabs::mesh::{SlabVertex, V3, triangle};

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

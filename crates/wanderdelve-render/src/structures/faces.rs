//! A structure's triangles as they're made, kept by the surface each wears, in the structure's own
//! feet, each facing out with its own flat normal and its picture laid in feet (`slabs::mesh`'s
//! `triangle`, with a picture a foot across).
//!
//! Each flat piece is a light face too, lit by placed lights as a slab's faces are
//! (`lighting/records.rs`), as the old client's `render/structureMeshes.js` has them: a quad is
//! one, a polygon's top or bottom drawn between `face` and `end_face` is one, and any other
//! triangle is its own. Each corner keeps its face, counted from 1 in `light`, and where it is
//! along the face's axes in `spot`, till `settle_spots` turns that into its place on the face's
//! grid of spots.

use serde_json::Value;

use crate::lighting::faces::Face;
use crate::slabs::mesh::{SlabVertex, V3, add, cross, dot, edge_planes, scale, sub, triangle};
use crate::structures::ambient::Ambient;
use crate::structures::daylight::{Daylight, day_at};

/// The triangles wearing one surface.
#[derive(Debug, Clone)]
pub struct Part {
    pub surface: Value,
    pub corners: Vec<SlabVertex>,
}

/// A flat light face: through `origin`, with unit axes `u` and `v` along it and `normal` out of
/// it, and how far its corners reach along u and v.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightFace {
    pub origin: V3,
    pub u: V3,
    pub v: V3,
    pub normal: V3,
    pub u0: f64,
    pub u1: f64,
    pub v0: f64,
    pub v1: f64,
    /// Whether it's under the open sky wherever it is, as a hull's outside is, where the day's
    /// cells are too coarse to tell.
    pub sky: bool,
}

impl LightFace {
    /// It as lights see it, numbered `id`, through `point` (a point) and `way` (a way): where a
    /// placement stands it.
    pub fn face(&self, id: i32, point: &dyn Fn(V3) -> V3, way: &dyn Fn(V3) -> V3) -> Face {
        Face::flat(
            id,
            point(self.origin),
            way(self.u),
            way(self.v),
            way(self.normal),
            [self.u0, self.u1, self.v0, self.v1],
        )
    }
}

/// Triangles kept by surface, and their light faces.
#[derive(Debug, Default)]
pub struct Faces {
    pub parts: Vec<Part>,
    pub lights: Vec<LightFace>,
    /// The light face being drawn into.
    current: Option<usize>,
}

fn unit(a: V3) -> Option<V3> {
    let l = dot(a, a).sqrt();
    (l > 1e-12).then(|| scale(a, 1.0 / l))
}

impl Faces {
    fn into(&mut self, surface: &Value) -> usize {
        match self.parts.iter().position(|p| p.surface == *surface) {
            Some(k) => k,
            None => {
                self.parts.push(Part {
                    surface: surface.clone(),
                    corners: Vec::new(),
                });
                self.parts.len() - 1
            }
        }
    }

    /// Starts a light face through `origin`, with unit axes `u` and `v` along it and `normal` out
    /// of it. What's drawn till `end_face` is in it.
    pub fn face(&mut self, origin: V3, u: V3, v: V3, normal: V3) {
        self.lights.push(LightFace {
            origin,
            u,
            v,
            normal,
            u0: f64::INFINITY,
            u1: f64::NEG_INFINITY,
            v0: f64::INFINITY,
            v1: f64::NEG_INFINITY,
            sky: false,
        });
        self.current = Some(self.lights.len() - 1);
    }

    pub fn end_face(&mut self) {
        self.current = None;
    }

    /// Marks the light face being drawn as under the open sky wherever it is, as a face drawn off
    /// the plane the day's found on is.
    pub fn under_sky(&mut self) {
        if let Some(k) = self.current {
            self.lights[k].sky = true;
        }
    }

    /// Puts part `k`'s corners from `from` on, all of one triangle, in the light face being
    /// drawn, or one of their own, facing their normal.
    fn light_corners(&mut self, k: usize, from: usize) {
        let corners = &self.parts[k].corners;
        if corners.len() == from {
            return;
        }
        let alone = self.current.is_none();
        if alone {
            let a = corners[from].at.map(f64::from);
            let b = corners[from + 1].at.map(f64::from);
            let n = corners[from].normal.map(f64::from);
            let (Some(u), Some(n)) = (unit(sub(b, a)), unit(n)) else {
                return;
            };
            self.face(a, u, cross(n, u), n);
        }
        let id = self.current.expect("just started");
        let f = &mut self.lights[id];
        for corner in &mut self.parts[k].corners[from..] {
            let d = sub(corner.at.map(f64::from), f.origin);
            let (pu, pv) = (dot(d, f.u), dot(d, f.v));
            f.u0 = f.u0.min(pu);
            f.u1 = f.u1.max(pu);
            f.v0 = f.v0.min(pv);
            f.v1 = f.v1.max(pv);
            corner.light = id as u32 + 1;
            corner.spot = [pu as f32, pv as f32];
        }
        if alone {
            self.end_face();
        }
    }

    /// A triangle facing about `facing`, `flat` its corners' places across its picture in feet.
    pub fn tri(&mut self, surface: &Value, corners: [V3; 3], flat: [[f64; 2]; 3], facing: V3) {
        let k = self.into(surface);
        let from = self.parts[k].corners.len();
        triangle(&mut self.parts[k].corners, corners, flat, facing, 0, 1.0);
        self.light_corners(k, from);
    }

    /// A triangle lit smooth, each corner with its own unit normal, wound to face where they
    /// point. It's its own light face.
    pub fn smooth_tri(
        &mut self,
        surface: &Value,
        corners: [V3; 3],
        flat: [[f64; 2]; 3],
        normals: [V3; 3],
        sky: bool,
    ) {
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
        let sign = if order[1] == 1 { 1.0 } else { -1.0 };
        let k = self.into(surface);
        let from = self.parts[k].corners.len();
        for i in order {
            self.parts[k].corners.push(SlabVertex {
                at: corners[i].map(|v| v as f32),
                normal: normals[i].map(|v| v as f32),
                uv: flat[i].map(|v| v as f32),
                ..Default::default()
            });
        }
        let (Some(u), Some(n)) = (unit(sub(corners[1], corners[0])), unit(scale(face, sign))) else {
            return;
        };
        let inside = self.current.take();
        self.face(corners[0], u, cross(n, u), n);
        if let Some(face) = self.lights.last_mut() {
            face.sky = sky;
        }
        self.light_corners(k, from);
        self.end_face();
        self.current = inside;
    }

    /// A flat four-cornered piece facing about `facing`, as its two triangles, one light face
    /// unless it's drawn into one.
    pub fn quad(&mut self, surface: &Value, c: [V3; 4], flat: [[f64; 2]; 4], facing: V3) {
        let opened = self.current.is_none();
        if opened {
            let n = cross(sub(c[1], c[0]), sub(c[3], c[0]));
            let flip = if dot(n, facing) < 0.0 { -1.0 } else { 1.0 };
            if let (Some(u), Some(n)) = (unit(sub(c[1], c[0])), unit(scale(n, flip))) {
                self.face(c[0], u, cross(n, u), n);
            }
        }
        self.tri(surface, [c[0], c[1], c[2]], [flat[0], flat[1], flat[2]], facing);
        self.tri(surface, [c[0], c[2], c[3]], [flat[0], flat[2], flat[3]], facing);
        if opened {
            self.end_face();
        }
    }

    /// How many triangles there are.
    pub fn triangles(&self) -> usize {
        self.parts.iter().map(|p| p.corners.len() / 3).sum()
    }

    /// Turns each corner's place along its light face's axes into its place on the face's grid
    /// of spots, as `Face::spot_of` has it.
    /// Puts on each corner how much of `day` reaches it and the share of the sky's light
    /// `ambient` says its space keeps, each looked for the way its light face faces. A face under
    /// the open sky takes all the day.
    pub fn settle_day(&mut self, day: Option<&Daylight>, ambient: &Ambient<'_>) {
        for part in &mut self.parts {
            for corner in &mut part.corners {
                let face = (corner.light > 0).then(|| &self.lights[corner.light as usize - 1]);
                let way = face.map_or(corner.normal.map(f64::from), |f| f.normal);
                let at = corner.at.map(f64::from);
                let sun = if face.is_some_and(|f| f.sky) {
                    1.0
                } else {
                    day_at(day, at, way)
                };
                corner.day = [sun as f32, ambient.at(at, way) as f32];
            }
        }
    }

    pub fn settle_edges(&mut self) {
        let mut all: Vec<SlabVertex> = self
            .parts
            .iter()
            .flat_map(|p| p.corners.iter().copied())
            .collect();
        edge_planes(&mut all);
        let mut from = all.into_iter();
        for part in &mut self.parts {
            for corner in &mut part.corners {
                *corner = from.next().expect("as many corners");
            }
        }
    }

    /// Turns each corner's place along its light face's axes into its place on the face's grid
    /// of spots, as `Face::spot_of` has it.
    pub fn settle_spots(&mut self) {
        let grids: Vec<Face> = self.lights.iter().map(|f| f.face(0, &|p| p, &|w| w)).collect();
        for part in &mut self.parts {
            for corner in &mut part.corners {
                if corner.light == 0 {
                    continue;
                }
                let [u, v] = corner.spot.map(f64::from);
                corner.spot = grids[corner.light as usize - 1].spot_of(u, v).map(|s| s as f32);
            }
        }
    }
}

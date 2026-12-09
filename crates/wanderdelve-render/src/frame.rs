//! What every pass of a frame shares: the camera, the fog and the sky, as one uniform buffer.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec4};

use crate::Camera;
use crate::sky::Sky;

/// Fog fades what's drawn into the sky's color behind it, evenly with straight-line distance from
/// the camera, so turning doesn't move it: none at `start_ft`, solid by `end_ft`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fog {
    pub start_ft: f32,
    pub end_ft: f32,
}

impl Fog {
    /// What play sees through while walking.
    pub const PLAY: Fog = Fog {
        start_ft: 375.0,
        end_ft: 1500.0,
    };

    /// No fog at all.
    pub const NONE: Fog = Fog {
        start_ft: f32::MAX / 4.0,
        end_ft: f32::MAX / 2.0,
    };

    /// How fogged something `ft` away is, 0 to 1.
    pub fn at(&self, ft: f32) -> f32 {
        ((ft - self.start_ft) / (self.end_ft - self.start_ft)).clamp(0.0, 1.0)
    }
}

/// The frame's uniforms, as the shaders read them (`frame.wgsl`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct FrameUniforms {
    pub view_projection: Mat4,
    pub sky_from_clip: Mat4,
    /// The camera's place, w unused.
    pub camera: Vec4,
    /// x where fog starts, y where it's solid, in feet.
    pub fog: Vec4,
    /// The sky's colors from the horizon up, in sRGB, w unused.
    pub bands: [Vec4; 5],
}

impl FrameUniforms {
    pub fn new(camera: &Camera, fog: Fog, sky: &Sky) -> FrameUniforms {
        FrameUniforms {
            view_projection: camera.view_projection(),
            sky_from_clip: camera.sky_from_clip(),
            camera: camera.at.extend(1.0),
            fog: Vec4::new(fog.start_ft, fog.end_ft, 0.0, 0.0),
            bands: sky.bands.map(|band| band.extend(1.0)),
        }
    }
}

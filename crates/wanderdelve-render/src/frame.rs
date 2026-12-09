//! What every pass of a frame shares: the camera, the fog and the sky, as one uniform buffer.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};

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
    /// The way toward the sun, w unused.
    pub sun_dir: Vec4,
    /// The sun's light, linear and times its brightness, w unused.
    pub sun: Vec4,
    /// The sky's light from above and from below, linear and times its brightness, w unused.
    pub sky_above: Vec4,
    pub sky_below: Vec4,
}

impl FrameUniforms {
    pub fn new(camera: &Camera, fog: Fog, sky: &Sky) -> FrameUniforms {
        FrameUniforms {
            view_projection: camera.view_projection(),
            sky_from_clip: camera.sky_from_clip(),
            camera: camera.at.extend(1.0),
            fog: Vec4::new(fog.start_ft, fog.end_ft, 0.0, 0.0),
            bands: sky.bands.map(|band| band.extend(1.0)),
            sun_dir: sky.sun_dir.extend(0.0),
            sun: (linear(sky.sun.0) * sky.sun.1).extend(0.0),
            sky_above: (linear(sky.sky_light.0) * sky.sky_light.1).extend(0.0),
            sky_below: (linear(sky.ground_light) * sky.sky_light.1).extend(0.0),
        }
    }
}

/// An sRGB colour as linear light.
pub fn linear(srgb: Vec3) -> Vec3 {
    let channel = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    Vec3::new(channel(srgb.x), channel(srgb.y), channel(srgb.z))
}

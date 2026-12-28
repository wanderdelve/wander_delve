//! What every pass of a frame shares: the camera, the fog and the sky, as one uniform buffer.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3, Vec4};

use crate::Camera;
use crate::day_night::PATH_TILT;
use crate::sky::{CLOUD_WIND, Sky, rgb};
use wanderdelve_world::atmospheres::{Tint, Whole};

/// Fog fades what's drawn into the sky's color behind it, evenly with straight-line distance from
/// the camera, so turning doesn't move it: none at `start_ft`, as thick as it gets by `end_ft`. It
/// stops at `cap`, short of solid, so far land's outlines show through it (`passes/skyline.rs`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fog {
    pub start_ft: f32,
    pub end_ft: f32,
    pub cap: f32,
}

/// What the camera's in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Within {
    /// The open air, or a cave's.
    #[default]
    Air,
    /// Water: murky close in.
    Water,
    /// The rock under the ground, as only an editor's camera can be: dark, with only the ground
    /// overhead and the caves' shapes in it.
    Rock,
}

/// What's seen past a place with no outside, a dungeon: the dark.
pub const NOWHERE: Vec3 = Vec3::new(0.02, 0.022, 0.03);

impl Within {
    /// What's seen past everything else, sRGB, where it's not the sky.
    pub fn murk(self) -> Option<Vec3> {
        match self {
            Within::Air => None,
            Within::Water => Some(rgb(0x1d4f5c)),
            Within::Rock => Some(Vec3::ZERO),
        }
    }
}

impl Fog {
    /// What there is under water.
    pub const WATER: Fog = Fog {
        start_ft: -10.0,
        end_ft: 70.0,
        cap: 1.0,
    };

    /// What play sees through while walking.
    pub const PLAY: Fog = Fog {
        start_ft: 375.0,
        end_ft: 1500.0,
        cap: Fog::CAP,
    };

    /// No fog at all.
    pub const NONE: Fog = Fog {
        start_ft: f32::MAX / 4.0,
        end_ft: f32::MAX / 2.0,
        cap: 1.0,
    };

    /// How thick play's fog gets, at most.
    pub const CAP: f32 = 0.85;

    /// How fogged something `ft` away is, 0 to 1.
    pub fn at(&self, ft: f32) -> f32 {
        ((ft - self.start_ft) / (self.end_ft - self.start_ft)).clamp(0.0, 1.0) * self.cap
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
    /// x where fog starts, y where it's thickest, in feet, and z how thick that is.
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
    /// The way toward the moon, w unused, and its light, linear and times its brightness.
    pub moon_dir: Vec4,
    pub moon: Vec4,
    /// The glow round the sun, sRGB, and how much: x right round it, y near it, z along the
    /// horizon.
    pub glow: Vec4,
    pub glow_amount: Vec4,
    /// x how far up the sun's disc is, y how bright the stars are, z how far colors go toward
    /// moonlit blue-grey.
    pub sky_misc: Vec4,
    /// From the sky's way to the stars' places on it, turned round the pole with the day.
    pub star_turn: Mat4,
    /// The clouds' light, sRGB, and in w how much of the sky they cover.
    pub clouds: Vec4,
    /// How far the clouds have drifted across their noise, xy, and the seconds the water's
    /// ripples have run, z.
    pub drift: Vec4,
    /// What's seen in place of the sky, sRGB, w 1 where there's any.
    pub murk: Vec4,
    /// x how far colors go grey and pale, as a ghost sees them, y 1 where characters are drawn
    /// faceted; zw unused.
    pub look: Vec4,
    /// The light in caves, linear and times its strength, w unused.
    pub cave_light: Vec4,
    /// How much of it falls on what faces down, x, and up, y, and where caves' fog starts, z, and
    /// ends, w, in feet.
    pub cave_air: Vec4,
    /// The fog in caves, sRGB, w unused.
    pub cave_fog: Vec4,
    /// The colour the surface's fog takes, sRGB, and in w how much it takes it.
    pub fog_tint: Vec4,
}

/// The atmospheres a frame is drawn in (`wanderdelve_world::atmospheres`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Air {
    /// In caves.
    pub cave: Whole,
    /// Over the surface.
    pub tint: Tint,
    /// Where it's dark, under a black sky, in place of the dark's steady cold light; None where no
    /// place says.
    pub dark: Option<Whole>,
}

impl Air {
    /// `sky`, with its light tinted as the surface's atmosphere says: the light's colour taking its
    /// share of the sky's colour while keeping its brightness, so day and night still turn, and the
    /// whole times its strength.
    pub fn tinted(&self, sky: &Sky) -> Sky {
        let t = &self.tint;
        let mut sky = *sky;
        if t.light_share > 0.0 {
            let tint = linear_to_srgb(Vec3::from(t.light));
            let toward = |c: Vec3| {
                let to = tint * (luma(c) / luma(tint).max(0.001));
                c.lerp(to, t.light_share)
            };
            sky.sky_light.0 = toward(sky.sky_light.0);
            sky.ground_light = toward(sky.ground_light);
        }
        sky.sky_light.1 *= t.strength;
        sky
    }

    /// `fog`, as the surface's atmosphere moves its distances, no further than it was.
    pub fn fog(&self, fog: Fog) -> Fog {
        let t = &self.tint;
        if t.fog_ft_share <= 0.0 || fog.end_ft <= 0.0 {
            return fog;
        }
        let mix = |a: f32, b: f32| a + (b - a) * t.fog_ft_share;
        let end_ft = mix(fog.end_ft, t.fog_ft[1]).min(fog.end_ft);
        Fog {
            start_ft: mix(fog.start_ft, t.fog_ft[0]).min(end_ft - 1.0).max(0.0),
            end_ft,
            cap: fog.cap,
        }
    }

    /// A frame's fog from `fog`, the settings' or the water's, for a camera `within` and drawing
    /// `fogged`: where it's `dark`, the dark's own fog if it has one; in the open air, moved as the
    /// surface's atmosphere says.
    pub fn frame_fog(&self, fog: Fog, dark: bool, within: Within, fogged: bool) -> Fog {
        if within != Within::Air || !fogged {
            return fog;
        }
        match self.dark.filter(|_| dark) {
            Some(a) => Fog {
                start_ft: a.fog_ft[0],
                end_ft: a.fog_ft[1].min(fog.end_ft.max(a.fog_ft[0] + 1.0)),
                cap: 1.0,
            },
            None if dark => fog,
            None => self.fog(fog),
        }
    }
}

fn luma(c: Vec3) -> f32 {
    c.dot(Vec3::new(0.3, 0.59, 0.11))
}

/// Linear light as sRGB.
pub fn linear_to_srgb(c: Vec3) -> Vec3 {
    let one = |c: f32| {
        if c <= 0.003_130_8 {
            c * 12.92
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        }
    };
    Vec3::new(one(c.x), one(c.y), one(c.z))
}

impl FrameUniforms {
    /// The frame's uniforms, with `murk` seen in place of the sky where there's any, `seconds` since
    /// the clouds started drifting.
    pub fn new(
        camera: &Camera,
        murk: Option<Vec3>,
        fog: Fog,
        sky: &Sky,
        air: &Air,
        seconds: f32,
    ) -> FrameUniforms {
        let cave = &air.cave;
        FrameUniforms {
            view_projection: camera.view_projection(),
            sky_from_clip: camera.sky_from_clip(),
            camera: camera.at.extend(1.0),
            fog: Vec4::new(fog.start_ft, fog.end_ft, fog.cap, 0.0),
            bands: sky.bands.map(|band| band.extend(1.0)),
            sun_dir: sky.sun_dir.extend(0.0),
            sun: (linear(sky.sun.0) * sky.sun.1).extend(0.0),
            sky_above: (linear(sky.sky_light.0) * sky.sky_light.1).extend(0.0),
            sky_below: (linear(sky.ground_light) * sky.sky_light.1).extend(0.0),
            moon_dir: sky.moon_dir.extend(0.0),
            moon: (linear(sky.moon.0) * sky.moon.1).extend(0.0),
            glow: sky.glow.extend(0.0),
            glow_amount: sky.glow_amount.extend(0.0),
            sky_misc: Vec4::new(sky.sun_up, sky.stars, sky.grade, sky.darkness),
            star_turn: star_turn(sky.turn),
            clouds: sky.clouds.extend(sky.cover),
            drift: Vec4::new(CLOUD_WIND[0] * seconds, CLOUD_WIND[1] * seconds, seconds, 0.0),
            murk: murk.map_or(Vec4::ZERO, |c| c.extend(1.0)),
            look: Vec4::new(sky.ghost, 0.0, 0.0, 0.0),
            cave_light: Vec3::from(cave.light).extend(0.0),
            cave_air: Vec4::new(cave.shade[0], cave.shade[1], cave.fog_ft[0], cave.fog_ft[1]),
            cave_fog: Vec3::from(cave.fog).extend(0.0),
            fog_tint: Vec3::from(air.tint.fog).extend(air.tint.fog_share),
        }
    }
}

/// The stars turn round the pole the sun's path circles, the way the sun does.
fn star_turn(turn: f32) -> Mat4 {
    let tilt = PATH_TILT as f32;
    let pole = Vec3::new(0.0, -tilt.sin(), tilt.cos());
    Mat4::from_quat(Quat::from_axis_angle(pole, -turn))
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

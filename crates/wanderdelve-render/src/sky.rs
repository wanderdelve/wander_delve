//! The sky's colors, as the old client works them out (`render/sky.js`).

use glam::Vec3;

use crate::day_night::{MIDDAY, SkyAt, sky_at};

/// The heights the bands of color sit at, as the sine of the angle above the horizon.
pub const BAND_STOPS: [f32; 5] = [0.0, 0.06, 0.25, 0.6, 1.0];

/// Each band's color by day, at sunrise and sunset, and by night.
const DAY: [u32; 5] = [0xc4d8e6, 0xaecbe6, 0x7eaee6, 0x5290dc, 0x3f7bd2];
const TWILIGHT: [u32; 5] = [0xf2a36b, 0xd9988a, 0x8f86b5, 0x4f5f9e, 0x2f3f7a];
const NIGHT: [u32; 5] = [0x34466a, 0x2c3d60, 0x223252, 0x1a2844, 0x152138];

/// The sky's colors at a moment, in sRGB, as the screen shows them: fog is mixed in sRGB, as the
/// old client mixes it, so far land fades into exactly the sky behind it. And the light it gives,
/// as the old client's sun, moon and sky lights give it (`render/sky.js`, `skyLook`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    pub bands: [Vec3; 5],
    /// The way toward the sun and the moon, unit vectors.
    pub sun_dir: Vec3,
    pub moon_dir: Vec3,
    /// The glow round the sun, sRGB, and how much of it there is: right round the sun, near it,
    /// and spread wide along the horizon at sunrise and sunset.
    pub glow: Vec3,
    pub glow_amount: Vec3,
    /// How far up the sun's disc is, 0 to 1, and how bright the stars are.
    pub sun_up: f32,
    pub stars: f32,
    /// The clouds' light, sRGB.
    pub clouds: Vec3,
    /// The sun's and moon's light, sRGB, and how bright each is.
    pub sun: (Vec3, f32),
    pub moon: (Vec3, f32),
    /// The sky's light from above, sRGB, and how bright it is: it lights from the ground's colour
    /// below to the sky's above, by which way a face looks.
    pub sky_light: (Vec3, f32),
    /// The light from below, sRGB, at the sky light's brightness.
    pub ground_light: Vec3,
    /// How far colors go toward moonlit blue-grey: eyes lose color in the dark.
    pub grade: f32,
    /// How far the stars have wheeled round the pole, radians.
    pub turn: f32,
}

impl Sky {
    /// The sky at midday on the first day.
    pub fn day() -> Sky {
        Sky::at(&sky_at(MIDDAY))
    }

    /// The sky at a moment.
    pub fn at(at: &SkyAt) -> Sky {
        let sun_y = at.sun_dir.y;
        let daylight = smoothstep(-0.12, 0.15, sun_y);
        let twilight = 1.0 - smoothstep(0.0, 0.3, (sun_y + 0.02).abs());
        let sun_up = smoothstep(-0.03, 0.12, sun_y);
        let moon_up = smoothstep(-0.03, 0.12, at.moon_dir.y);
        let fullness = ((1.0 - (std::f64::consts::TAU * at.moon_age).cos()) / 2.0) as f32;
        // Every night is lit about the same: the moon's share of the light, and the sky's glow
        // making up the rest. Near full, the moon lights it brighter still.
        let moon_share = moon_up * (0.3 + 0.7 * fullness);
        let near_full = moon_up * smoothstep(0.75, 1.0, fullness);
        let bands = std::array::from_fn(|i| {
            let night = rgb(NIGHT[i]) * (1.0 + 0.45 * near_full);
            night
                .lerp(rgb(DAY[i]), daylight)
                .lerp(rgb(TWILIGHT[i]), twilight * 0.75)
        });
        let warm = smoothstep(0.05, 0.4, sun_y);
        Sky {
            bands,
            sun_dir: at.sun_dir,
            moon_dir: at.moon_dir,
            glow: rgb(0xff8a4a).lerp(rgb(0xfff0c8), warm),
            glow_amount: Vec3::new(
                0.35 * smoothstep(-0.15, 0.02, sun_y),
                0.25 * sun_up,
                0.3 * twilight,
            ),
            sun_up,
            stars: 1.0 - smoothstep(-0.2, -0.02, sun_y),
            clouds: Vec3::new(0.13, 0.15, 0.21)
                .lerp(Vec3::ONE, daylight)
                .lerp(Vec3::new(1.0, 0.72, 0.6), twilight * 0.6),
            sun: (rgb(0xff9a5c).lerp(rgb(0xfff6e8), warm), 1.6 * sun_up),
            moon: (
                rgb(0xc4d4f4),
                (0.6 * moon_share + 1.1 * near_full) * (1.0 - daylight),
            ),
            sky_light: (
                rgb(0x7a8cc0)
                    .lerp(rgb(0xdde8ff), daylight)
                    .lerp(rgb(0xe8b8a0), twilight * 0.4),
                1.1 * daylight + (0.7 + 0.95 * (1.0 - moon_share) + 0.15 * near_full) * (1.0 - daylight),
            ),
            ground_light: rgb(0x2a3448).lerp(rgb(0x445533), daylight),
            grade: (0.65 - 0.12 * near_full) * (1.0 - daylight),
            turn: at.turn as f32,
        }
    }

    /// The color at the horizon, which the sky starts from.
    pub fn horizon(&self) -> Vec3 {
        self.bands[0]
    }

    /// The color looking along `dir`, a unit vector, as the sky shader works it out.
    pub fn color(&self, dir: Vec3) -> Vec3 {
        let up = dir.y.max(0.0);
        let mut color = self.bands[0];
        for i in 1..BAND_STOPS.len() {
            let t = smoothstep(BAND_STOPS[i - 1], BAND_STOPS[i], up);
            color = color.lerp(self.bands[i], t);
        }
        let to_sun = dir.dot(self.sun_dir).max(0.0);
        let g = self.glow_amount;
        let glow = g.x * to_sun.powf(24.0)
            + g.y * to_sun.powf(300.0)
            + g.z * to_sun.powf(3.0) * (1.0 - smoothstep(0.0, 0.4, up));
        color.lerp(self.glow, glow.min(1.0))
    }
}

/// A 0xRRGGBB color as 0 to 1 channels.
pub fn rgb(hex: u32) -> Vec3 {
    Vec3::new(
        ((hex >> 16) & 255) as f32 / 255.0,
        ((hex >> 8) & 255) as f32 / 255.0,
        (hex & 255) as f32 / 255.0,
    )
}

fn smoothstep(low: f32, high: f32, v: f32) -> f32 {
    let t = ((v - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

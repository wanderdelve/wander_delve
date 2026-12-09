//! The sky's colors, as the old client works them out (`render/sky.js`).

use glam::Vec3;

/// The heights the bands of color sit at, as the sine of the angle above the horizon.
pub const BAND_STOPS: [f32; 5] = [0.0, 0.06, 0.25, 0.6, 1.0];

/// Each band's color by day, from the horizon up.
const DAY: [u32; 5] = [0xc4d8e6, 0xaecbe6, 0x7eaee6, 0x5290dc, 0x3f7bd2];

/// The sky's colors at a moment, in sRGB, as the screen shows them: fog is mixed in sRGB, as the
/// old client mixes it, so far land fades into exactly the sky behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    pub bands: [Vec3; 5],
}

impl Sky {
    /// The sky at midday. Day and night come with the sky's own work.
    pub fn day() -> Sky {
        Sky { bands: DAY.map(rgb) }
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
        color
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

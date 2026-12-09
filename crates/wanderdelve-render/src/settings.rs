//! The graphics settings the renderer reads, as Options sets them.

use serde::{Deserialize, Serialize};

use crate::Fog;

/// How much the renderer draws, and how finely.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// How far you see, in feet: the fog is solid there, and nothing past it is drawn.
    pub sight_ft: f32,
    /// The most placed lights lit at once round you.
    pub lights: u32,
    /// The sun's shadow map's size, in pixels a side.
    pub shadow_px: u32,
    /// How finely far things are drawn, as a share of the usual: more is finer and slower.
    pub detail: f32,
    /// The share of the window's pixels drawn, stretched to fill it: less is quicker and softer.
    pub render_scale: f32,
}

impl Settings {
    pub const LOW: Settings = Settings {
        sight_ft: 750.0,
        lights: 16,
        shadow_px: 1024,
        detail: 0.5,
        render_scale: 0.75,
    };
    pub const MEDIUM: Settings = Settings {
        sight_ft: 1000.0,
        lights: 32,
        shadow_px: 2048,
        detail: 0.75,
        render_scale: 1.0,
    };
    pub const HIGH: Settings = Settings {
        sight_ft: 1500.0,
        lights: 64,
        shadow_px: 2048,
        detail: 1.0,
        render_scale: 1.0,
    };
    pub const ULTRA: Settings = Settings {
        sight_ft: 2500.0,
        lights: 128,
        shadow_px: 4096,
        detail: 1.5,
        render_scale: 1.0,
    };

    /// The sight distances on offer, in feet.
    pub const SIGHTS: [f32; 4] = [750.0, 1000.0, 1500.0, 2500.0];
    /// The light counts on offer.
    pub const LIGHTS: [u32; 4] = [16, 32, 64, 128];
    /// The shadow sizes on offer.
    pub const SHADOWS: [u32; 3] = [1024, 2048, 4096];
    /// The render scales on offer.
    pub const SCALES: [f32; 3] = [0.5, 0.75, 1.0];
    /// The least and most detail.
    pub const DETAIL: (f32, f32) = (0.5, 2.0);

    /// The fog for this sight: starting a quarter of the way out, as play's does.
    pub fn fog(&self) -> Fog {
        Fog {
            start_ft: self.sight_ft * 0.25,
            end_ft: self.sight_ft,
            cap: Fog::CAP,
        }
    }

    /// The pixels drawn for a target of `size`, at least one each way.
    pub fn drawn(&self, (width, height): (u32, u32)) -> (u32, u32) {
        let scale = |v: u32| ((v as f32 * self.render_scale).round() as u32).max(1);
        (scale(width), scale(height))
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings::HIGH
    }
}

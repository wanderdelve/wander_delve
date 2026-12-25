//! The graphics settings the renderer reads, as Options sets them.

use serde::{Deserialize, Serialize};

use crate::Fog;

/// How much the renderer draws, and how finely.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// How far you see, in feet: the fog is solid there, and nothing past it is drawn.
    pub sight_ft: f32,
    /// The sun's shadow map's size, in pixels a side.
    pub shadow_px: u32,
    /// How finely far things are drawn, as a share of the usual: more is finer and slower.
    pub detail: f32,
    /// The share of the window's pixels drawn, stretched to fill it: less is quicker and softer.
    pub render_scale: f32,
    /// The ground near you drawn as far ground is, a colour a cell, with no textures.
    pub flat_ground: bool,
    /// The ground near you in detail, read from images of it drawn as you come to it, not worked out
    /// each frame: quicker, and softer on steep ground. Flat ground has no detail to draw.
    pub baked_ground: bool,
    /// Lamps' and fires' light on flat or baked ground worked out for each of its corners, not each
    /// pixel.
    pub baked_light: bool,
    /// Grass and the small things scattered over the ground.
    pub clutter: bool,
    /// Lamps, fires and the rest lighting what's near them. Without them, night and caves are
    /// lit a little everywhere instead.
    pub placed_lights: bool,
    /// Several samples a pixel, for smooth edges.
    pub smooth_edges: bool,
    /// Objects drawn past the fog's end, where they show faintly through it.
    pub objects_past_fog: bool,
    /// Characters drawn faceted, every face flat, rather than smoothed where their faces meet at
    /// a shallow angle. It's a look, not a cost, so a quality keeps whatever it was.
    pub faceted: bool,
}

impl Settings {
    /// What a phone's GPU can draw at 30 frames a second, by measurement on the oldest phones we
    /// aim for.
    pub const PHONE: Settings = Settings {
        sight_ft: 750.0,
        shadow_px: 1024,
        detail: 0.5,
        render_scale: 0.35,
        flat_ground: false,
        baked_ground: true,
        baked_light: false,
        clutter: false,
        placed_lights: false,
        smooth_edges: false,
        objects_past_fog: false,
        faceted: false,
    };
    pub const LOW: Settings = Settings {
        sight_ft: 750.0,
        shadow_px: 1024,
        detail: 0.5,
        render_scale: 0.75,
        flat_ground: false,
        baked_ground: false,
        baked_light: false,
        clutter: true,
        placed_lights: true,
        smooth_edges: true,
        objects_past_fog: true,
        faceted: false,
    };
    pub const MEDIUM: Settings = Settings {
        sight_ft: 1000.0,
        shadow_px: 2048,
        detail: 0.75,
        render_scale: 1.0,
        flat_ground: false,
        baked_ground: false,
        baked_light: false,
        clutter: true,
        placed_lights: true,
        smooth_edges: true,
        objects_past_fog: true,
        faceted: false,
    };
    pub const HIGH: Settings = Settings {
        sight_ft: 1500.0,
        shadow_px: 2048,
        detail: 1.0,
        render_scale: 1.0,
        flat_ground: false,
        baked_ground: false,
        baked_light: false,
        clutter: true,
        placed_lights: true,
        smooth_edges: true,
        objects_past_fog: true,
        faceted: false,
    };
    pub const ULTRA: Settings = Settings {
        sight_ft: 2500.0,
        shadow_px: 4096,
        detail: 1.5,
        render_scale: 1.0,
        flat_ground: false,
        baked_ground: false,
        baked_light: false,
        clutter: true,
        placed_lights: true,
        smooth_edges: true,
        objects_past_fog: true,
        faceted: false,
    };

    /// The sight distances on offer, in feet.
    pub const SIGHTS: [f32; 4] = [750.0, 1000.0, 1500.0, 2500.0];
    /// The shadow sizes on offer.
    pub const SHADOWS: [u32; 3] = [1024, 2048, 4096];
    /// The render scales on offer.
    pub const SCALES: [f32; 4] = [0.35, 0.5, 0.75, 1.0];
    /// The least and most detail.
    pub const DETAIL: (f32, f32) = (0.5, 2.0);

    /// The same, seeing no farther than `most` feet, where a place says how far you see in it.
    pub fn seeing(mut self, most: Option<f64>) -> Settings {
        if let Some(most) = most {
            self.sight_ft = self.sight_ft.min(most as f32);
        }
        self
    }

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

//! Atmospheres: a place's ambient light and fog. A cave theme, a cave network, a location or its
//! region, a zone, a biome, a Land and the World can each name one. In a cave, and under a black
//! sky, it's all the light there is but placed lights, a cave's cool dark filling in what it leaves
//! out. On the surface it tints only what it names of the day's light and fog, by its share, so day
//! and night still turn.

use serde::{Deserialize, Serialize};

/// A cave's light where nothing says, sRGB.
pub const CAVE_LIGHT: [f32; 3] = [88.0 / 255.0, 93.0 / 255.0, 114.0 / 255.0];
/// A cave's fog where nothing says, sRGB.
pub const CAVE_FOG: [f32; 3] = [12.0 / 255.0, 13.0 / 255.0, 18.0 / 255.0];
/// How much of a cave's light falls on what faces down, and on what faces up, where nothing says.
pub const CAVE_SHADE: [f32; 2] = [0.5, 1.2];
/// Where a cave's fog starts, and where nothing shows through it, ft, where nothing says.
pub const CAVE_FOG_FT: [f32; 2] = [20.0, 160.0];
/// How much an atmosphere tints the surface's light and fog where it doesn't say.
pub const SHARE: f32 = 0.5;

/// An atmosphere, as a place names it: each part None where it doesn't say.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Atmosphere {
    /// Its ambient light's colour, sRGB as #rrggbb.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<String>,
    /// How bright its ambient light is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strength: Option<f64>,
    /// How much of its light falls on what faces down, and on what faces up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shade: Option<[f64; 2]>,
    /// Its fog's colour, sRGB as #rrggbb.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fog: Option<String>,
    /// Where its fog starts, and where nothing shows through it, ft.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fog_ft: Option<[f64; 2]>,
    /// On the surface, how much it tints the day's light and fog.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<f64>,
}

/// A colour #rrggbb as sRGB in [0, 1], or None for one that isn't.
pub fn srgb(hex: &str) -> Option<[f32; 3]> {
    let hex = hex.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii())?;
    let byte = |i: usize| {
        u8::from_str_radix(&hex[i..i + 2], 16)
            .ok()
            .map(|b| f32::from(b) / 255.0)
    };
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// An sRGB colour as linear light.
pub fn linear(c: [f32; 3]) -> [f32; 3] {
    c.map(|c| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    })
}

/// An atmosphere as a cave or a black sky has it, every part filled in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Whole {
    /// Its light, linear, times its strength.
    pub light: [f32; 3],
    pub shade: [f32; 2],
    /// Its fog, sRGB.
    pub fog: [f32; 3],
    pub fog_ft: [f32; 2],
}

impl Default for Whole {
    /// A cave's cool dark, as every cave was before they could say.
    fn default() -> Self {
        Atmosphere::default().whole()
    }
}

impl Whole {
    /// Partway from `self` to `to`, by `t` in [0, 1], each part in step.
    pub fn toward(&self, to: &Whole, t: f32) -> Whole {
        let t = t.clamp(0.0, 1.0);
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let three = |a: [f32; 3], b: [f32; 3]| [mix(a[0], b[0]), mix(a[1], b[1]), mix(a[2], b[2])];
        let two = |a: [f32; 2], b: [f32; 2]| [mix(a[0], b[0]), mix(a[1], b[1])];
        Whole {
            light: three(self.light, to.light),
            shade: two(self.shade, to.shade),
            fog: three(self.fog, to.fog),
            fog_ft: two(self.fog_ft, to.fog_ft),
        }
    }
}

/// An atmosphere as it tints the surface: each part with the share it tints by, 0 where it doesn't
/// say.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tint {
    /// The light's colour, linear, and how much it takes the sky's light's place.
    pub light: [f32; 3],
    pub light_share: f32,
    /// What the sky's light is times, after the light's colour.
    pub strength: f32,
    /// The fog's colour, sRGB, and how much it takes the sky's place in the fog.
    pub fog: [f32; 3],
    pub fog_share: f32,
    /// Where the fog starts and ends, ft, and how much it takes the sight's place.
    pub fog_ft: [f32; 2],
    pub fog_ft_share: f32,
}

impl Default for Tint {
    fn default() -> Self {
        Tint::NONE
    }
}

impl Tint {
    /// No tint at all.
    pub const NONE: Tint = Tint {
        light: [0.0; 3],
        light_share: 0.0,
        strength: 1.0,
        fog: [0.0; 3],
        fog_share: 0.0,
        fog_ft: [0.0; 2],
        fog_ft_share: 0.0,
    };

    /// Partway from `self` to `to`, by `t` in [0, 1], each part in step.
    pub fn toward(&self, to: &Tint, t: f32) -> Tint {
        let t = t.clamp(0.0, 1.0);
        let mix = |a: f32, b: f32| a + (b - a) * t;
        // A part one side doesn't tint takes the other's value, so it only fades in or out.
        let part = |a: &[f32], wa: f32, b: &[f32], wb: f32| -> Vec<f32> {
            let (a, b) = match (wa > 0.0, wb > 0.0) {
                (false, true) => (b, b),
                (true, false) => (a, a),
                _ => (a, b),
            };
            a.iter().zip(b).map(|(a, b)| mix(*a, *b)).collect()
        };
        let light = part(&self.light, self.light_share, &to.light, to.light_share);
        let fog = part(&self.fog, self.fog_share, &to.fog, to.fog_share);
        let ft = part(&self.fog_ft, self.fog_ft_share, &to.fog_ft, to.fog_ft_share);
        Tint {
            light: [light[0], light[1], light[2]],
            light_share: mix(self.light_share, to.light_share),
            strength: mix(self.strength, to.strength),
            fog: [fog[0], fog[1], fog[2]],
            fog_share: mix(self.fog_share, to.fog_share),
            fog_ft: [ft[0], ft[1]],
            fog_ft_share: mix(self.fog_ft_share, to.fog_ft_share),
        }
    }
}

impl Atmosphere {
    /// What `v`, a place's `atmosphere`, says, or None for none or one that doesn't read.
    pub fn of(v: Option<&serde_json::Value>) -> Option<Atmosphere> {
        v.and_then(|v| serde_json::from_value(v.clone()).ok())
    }

    fn light_srgb(&self) -> Option<[f32; 3]> {
        self.light.as_deref().and_then(srgb)
    }

    fn fog_srgb(&self) -> Option<[f32; 3]> {
        self.fog.as_deref().and_then(srgb)
    }

    /// It in a cave or under a black sky, a cave's cool dark filling in what it leaves out.
    pub fn whole(&self) -> Whole {
        let strength = self.strength.unwrap_or(1.0) as f32;
        Whole {
            light: linear(self.light_srgb().unwrap_or(CAVE_LIGHT)).map(|c| c * strength),
            shade: self.shade.map_or(CAVE_SHADE, |s| s.map(|v| v as f32)),
            fog: self.fog_srgb().unwrap_or(CAVE_FOG),
            fog_ft: self.fog_ft.map_or(CAVE_FOG_FT, |f| f.map(|v| v as f32)),
        }
    }

    /// It on the surface, tinting only what it names.
    pub fn tint(&self) -> Tint {
        let share = self.share.map_or(SHARE, |s| s as f32).clamp(0.0, 1.0);
        let light = self.light_srgb();
        let fog = self.fog_srgb();
        let by = |named: bool| if named { share } else { 0.0 };
        Tint {
            light: light.map(linear).unwrap_or([0.0; 3]),
            light_share: by(light.is_some()),
            strength: 1.0 + (self.strength.unwrap_or(1.0) as f32 - 1.0) * share,
            fog: fog.unwrap_or([0.0; 3]),
            fog_share: by(fog.is_some()),
            fog_ft: self.fog_ft.map_or([0.0; 2], |f| f.map(|v| v as f32)),
            fog_ft_share: by(self.fog_ft.is_some()),
        }
    }

    /// Why it's wrong, if it is: a colour that isn't #rrggbb, or fog that ends before it starts.
    pub fn problem(&self) -> Option<String> {
        if let Some(light) = self.light.as_deref().filter(|l| srgb(l).is_none()) {
            return Some(format!("its light {light} isn't a colour #rrggbb"));
        }
        if let Some(fog) = self.fog.as_deref().filter(|f| srgb(f).is_none()) {
            return Some(format!("its fog {fog} isn't a colour #rrggbb"));
        }
        if self.fog_ft.is_some_and(|[from, to]| to <= from) {
            return Some("its fog has to end further off than it starts".into());
        }
        None
    }
}

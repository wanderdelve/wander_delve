//! Which placed objects shine, and from where, as the old client's `lighting/sources.js` has it:
//! those whose kind has a light, with a placement's own night setting in place of its kind's,
//! shining from each of its kind's points, turned by the object's yaw and scaled with it.

use serde::Deserialize;

use crate::ground::tiles::PlacedObject;

/// How a light's brightness moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Motion {
    #[default]
    Steady,
    /// A fire's brightness patterns.
    Flicker,
    /// A slow swell.
    Pulse,
}

impl Motion {
    fn name(self) -> &'static str {
        match self {
            Motion::Steady => "steady",
            Motion::Flicker => "flicker",
            Motion::Pulse => "pulse",
        }
    }
}

/// How a kind of object shines: its colour, motion, whether only at night, how far it reaches in
/// feet at scale 1, how bright (1 for a lamp), and where it shines from, in feet from the
/// object's centre, `at` and any `also`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Light {
    pub color: String,
    #[serde(default)]
    pub motion: Motion,
    #[serde(default)]
    pub night: bool,
    pub radius: f64,
    pub strength: f64,
    pub at: [f64; 3],
    #[serde(default)]
    pub also: Vec<[f64; 3]>,
}

/// How many flicker patterns there are, out of step with each other.
pub const FLICKERS: i64 = 3;

/// A point a placed light shines from: where, in continent feet, how far it reaches, how bright,
/// and the settings it shines with.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub at: [f64; 3],
    pub radius: f64,
    pub strength: f64,
    pub color: String,
    pub motion: Motion,
    pub night: bool,
    /// Which flicker pattern it plays, by where it stands, so neighbours don't pulse together; 0
    /// for one that doesn't flicker.
    pub variant: i64,
}

impl Source {
    /// What lights alike share: their colour, motion, night and flicker pattern.
    pub fn key(&self) -> String {
        format!(
            "{}|{}|{}|{}",
            self.color,
            self.motion.name(),
            u8::from(self.night),
            self.variant
        )
    }
}

/// Where a point `at` of an object's light is, in continent feet, for the object at (x, z) turned
/// by `yaw` radians and scaled by `scale`, standing at height y.
pub fn light_point(at: [f64; 3], x: f64, z: f64, yaw: f64, scale: f64, y: f64) -> [f64; 3] {
    let [px, py, pz] = at.map(|v| v * scale);
    let (c, s) = (yaw.cos(), yaw.sin());
    [x + px * c + pz * s, y + py, z - px * s + pz * c]
}

/// Which flicker pattern a light at (x, z) plays.
pub fn variant_at(motion: Motion, x: f64, z: f64) -> i64 {
    if motion != Motion::Flicker {
        return 0;
    }
    ((x * 7.3).floor() as i64 + (z * 13.1).floor() as i64).abs() % FLICKERS
}

/// The points `object`, a kind with `light`, shines from, its light's reach scaled by `reach` (the
/// lights setting, 1 as built).
pub fn sources_of(object: &PlacedObject, light: &Light, reach: f64) -> Vec<Source> {
    let night = object.night.unwrap_or(light.night);
    let [x, y, z] = object.at;
    std::iter::once(&light.at)
        .chain(&light.also)
        .map(|&p| {
            let at = light_point(p, x, z, object.yaw, object.scale, y);
            Source {
                at,
                radius: light.radius * object.scale * reach,
                strength: light.strength,
                color: light.color.clone(),
                motion: light.motion,
                night,
                variant: variant_at(light.motion, at[0], at[2]),
            }
        })
        .collect()
}

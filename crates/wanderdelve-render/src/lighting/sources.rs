//! Which placed objects shine, and from where, as the old client's `lighting/sources.js` has it:
//! those whose kind has a light, with a placement's own night setting in place of its kind's,
//! shining from each of its kind's points, turned by the object's yaw and scaled with it.

use serde::Deserialize;

use crate::ground::tiles::PlacedObject;
use crate::structures::ambient;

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
    /// Brighter and dimmer patches rolling slowly over what it lights, as lava's glow does.
    Shift,
    /// With the day, as the sky's light spilling into a structure's darker spaces does: full by
    /// day, out at night, and never dimmed by the day as other lights are.
    Day,
}

impl Motion {
    fn name(self) -> &'static str {
        match self {
            Motion::Steady => "steady",
            Motion::Flicker => "flicker",
            Motion::Pulse => "pulse",
            Motion::Shift => "shift",
            Motion::Day => "day",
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

/// Where a point `at` of an object's light is, in continent feet, for `object` standing where it
/// does, turned and scaled as it is.
pub fn light_point(at: [f64; 3], object: &PlacedObject) -> [f64; 3] {
    let [px, py, pz] = wanderdelve_ground::turned(at, object.yaw, object.tilt, object.spin);
    let [x, y, z] = object.at;
    let s = object.scale;
    [x + px * s, y + py * s, z + pz * s]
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
    std::iter::once(&light.at)
        .chain(&light.also)
        .map(|&p| {
            let at = light_point(p, object);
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

/// How each kind of structure light fixture shines, as the old client's
/// `world/structures/fixtures.js` has it: color, motion, radius and strength.
const FIXTURES: [(&str, &str, Motion, f64, f64); 5] = [
    ("sconce", "#ffb46b", Motion::Flicker, 24.0, 1.0),
    ("chandelier", "#ffc98a", Motion::Flicker, 38.0, 1.3),
    ("brazier", "#ff9a4a", Motion::Flicker, 30.0, 1.4),
    ("candle", "#ffcf8a", Motion::Flicker, 14.0, 0.7),
    ("lamp", "#ffd9a0", Motion::Steady, 26.0, 1.0),
];

/// A fixture's light: its kind's, in its theme's `fire` colour where it has one, with what its
/// own `light` sets over that; None for a kind there's no such fixture of.
pub fn fixture_light(fixture: &wanderdelve_ground::StructureLight, fire: Option<&str>) -> Option<Light> {
    let &(_, color, motion, radius, strength) = FIXTURES.iter().find(|f| f.0 == fixture.kind)?;
    let mut light = Light {
        color: fire.unwrap_or(color).into(),
        motion,
        night: false,
        radius,
        strength,
        at: [0.0; 3],
        also: Vec::new(),
    };
    if let Some(own) = fixture.light.as_ref().and_then(|v| v.as_object()) {
        if let Some(c) = own.get("color").and_then(|v| v.as_str()) {
            light.color = c.into();
        }
        if let Some(m) = own.get("motion").and_then(|v| Motion::deserialize(v).ok()) {
            light.motion = m;
        }
        if let Some(n) = own.get("night").and_then(|v| v.as_bool()) {
            light.night = n;
        }
        if let Some(r) = own.get("radius").and_then(|v| v.as_f64()) {
            light.radius = r;
        }
        if let Some(s) = own.get("strength").and_then(|v| v.as_f64()) {
            light.strength = s;
        }
    }
    Some(light)
}

/// The light fixtures of `structure`, placed by `placement`, as lights, reaching `reach` times as
/// far as they would.
pub fn fixture_sources(
    placement: &wanderdelve_ground::Placement,
    structure: &wanderdelve_ground::Structure,
    reach: f64,
) -> Vec<Source> {
    let (s, c) = placement.turn.to_radians().sin_cos();
    let mut out = Vec::new();
    for floor in &structure.floors {
        let theme = if floor.theme.is_empty() {
            &structure.theme
        } else {
            &floor.theme
        };
        let inside = crate::structures::themes::theme_in(structure.looks, theme);
        let rooms = crate::structures::walls::rooms_of(floor, structure.looks);
        for fixture in &floor.lights {
            let fire = crate::structures::walls::theme_at(&rooms, inside, fixture.at)
                .fire
                .as_deref();
            let Some(light) = fixture_light(fixture, fire) else {
                continue;
            };
            let [x, y, z] = crate::structures::fixtures::fixture_point(fixture, floor);
            let p = placement.at;
            let at = [p[0] + x * c - z * s, p[1] + y, p[2] + x * s + z * c];
            out.push(Source {
                at,
                radius: light.radius * reach,
                strength: light.strength,
                color: light.color,
                motion: light.motion,
                night: light.night,
                variant: variant_at(light.motion, at[0], at[2]),
            });
        }
    }
    let mut give = |[x, y, z]: [f64; 3], radius: f64, strength: f64, color: String, motion: Motion| {
        let p = placement.at;
        out.push(Source {
            at: [p[0] + x * c - z * s, p[1] + y, p[2] + x * s + z * c],
            radius: radius * reach,
            strength,
            color,
            motion,
            night: false,
            variant: 0,
        });
    };
    // The sky's light spilling between its spaces, and its windows' own (structures/ambient.rs).
    for spill in ambient::spills(structure) {
        let color = ambient::SPILL_COLOR.into();
        give(spill.point, spill.radius, spill.strength, color, Motion::Day);
    }
    for shine in ambient::shines(structure) {
        give(
            shine.point,
            shine.radius,
            shine.strength,
            shine.color,
            Motion::Steady,
        );
    }
    out
}

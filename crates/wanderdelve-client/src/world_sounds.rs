//! The sounds a World names in its settings for what's played without an ability asking: a
//! footstep, a splash for one in water, and a plain swing at someone. Each is a sound's name as its records name one, and
//! one the World doesn't name is stock-audio'.

use serde::Deserialize;
use wanderdelve_world::source::Source;

/// The sounds a World plays for footsteps and plain swings.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct WorldSounds {
    pub footstep: String,
    /// A foot coming down in water, in place of the footstep.
    pub splash: String,
    pub swing: String,
}

impl Default for WorldSounds {
    fn default() -> WorldSounds {
        WorldSounds {
            footstep: "stock-audio:footstep".into(),
            splash: "stock-audio:splash".into(),
            swing: "stock-audio:whoosh".into(),
        }
    }
}

impl WorldSounds {
    /// The sounds the World `source` names, each the stock one where it names none, or every
    /// one stock without a World.
    pub fn of(source: Option<&Source>) -> WorldSounds {
        source
            .and_then(|s| s.settings().get("sounds").cloned())
            .and_then(|v| {
                serde_json::from_value(v)
                    .inspect_err(|e| tracing::warn!("the World's sounds don't read: {e}"))
                    .ok()
            })
            .unwrap_or_default()
    }
}

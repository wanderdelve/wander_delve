//! Dying, as the old client's `play/death.js` shows it: lying dead with a button to let go of
//! your body, then a ghost who finds its way back to it or asks a graveyard's spirit healer. The
//! server decides all of it; this shows it and asks.

use crate::scene::Scene;

/// Nearer than the server's limits, so asking from here works.
pub const CORPSE_REACH_FT: f64 = 115.0;
pub const HEALER_REACH_FT: f64 = 25.0;

/// "m:ss" for a count of seconds.
pub fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0).ceil() as i64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// What the death panel shows: its line, and which buttons show and work.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Panel {
    pub line: String,
    pub release: bool,
    pub resurrect: bool,
    pub can_resurrect: bool,
    pub healer: bool,
    /// The line for an offer to bring you back, while one stands.
    pub offer: Option<String>,
}

/// The death panel for you standing at `at`, or None while you're alive.
pub fn panel(scene: &Scene, at: [f64; 3]) -> Option<Panel> {
    let (death, _) = scene.death.as_ref()?;
    if death.state == "alive" {
        return None;
    }
    let flat = |p: [f64; 3]| (p[0] - at[0]).hypot(p[2] - at[2]);
    let mut out = Panel {
        release: death.state == "dead",
        resurrect: death.state == "ghost",
        offer: scene
            .offer
            .as_ref()
            .filter(|(_, until)| *until > scene.now())
            .map(|(name, until)| {
                format!(
                    "{name} wants to bring you back to life ({}).",
                    clock(until - scene.now())
                )
            }),
        ..Default::default()
    };
    if death.state == "dead" {
        out.line = format!(
            "You died. You'll release your spirit in {}.",
            clock(scene.release_in().unwrap_or(0.0))
        );
    } else if death.state == "ghost" {
        let away = death.corpse.as_ref().map_or(f64::INFINITY, |c| flat(c.at));
        out.can_resurrect = away <= CORPSE_REACH_FT;
        out.healer = scene.graveyards.iter().any(|g| flat(g.at) <= HEALER_REACH_FT);
        out.line = if out.can_resurrect {
            "You're near your body: you can come back to life here.".into()
        } else if away.is_finite() {
            format!("Your body is {} ft away.", away.round())
        } else {
            "You're a ghost.".into()
        };
    }
    Some(out)
}

//! Dying, as the old client's `play/death.js` shows it: lying dead with a button to let go of
//! your body, then a ghost who finds its way back to it or asks a graveyard's spirit healer. The
//! server decides all of it; this shows it and asks.

use wanderdelve_nav::distance;
use wanderdelve_world::dungeons::place_of;

use crate::portals::Portal;
use crate::scene::Scene;

/// Nearer than the server's limits, so asking from here works.
pub const CORPSE_REACH_FT: f64 = 115.0;
pub const HEALER_REACH_FT: f64 = 25.0;
/// How far above or below you your body has to be for the line to say so.
const WELL_OFF_FT: f64 = 30.0;

/// "m:ss" for a count of seconds.
pub fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0).ceil() as i64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// Where a ghost finds its body.
#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    /// Here, at this place.
    Here([f64; 3]),
    /// Through a portal, its end here at `door`, in the place named `name`.
    Through { door: [f64; 3], name: String },
    /// Somewhere no portal here goes.
    Away,
}

/// Where your body is while you're a ghost, with you at `at` in the place `key`, whose portals are
/// `portals`.
pub fn body(scene: &Scene, key: &str, portals: &[Portal], at: [f64; 3]) -> Option<Body> {
    let (death, _) = scene.death.as_ref().filter(|(d, _)| d.state == "ghost")?;
    let corpse = death.corpse.as_ref()?;
    if corpse.continent == key {
        return Some(Body::Here(corpse.at));
    }
    let away = |p: &Portal| flat(p.end.at, at);
    let door = portals
        .iter()
        .filter(|p| p.place == place_of(&corpse.continent))
        .min_by(|a, b| away(a).total_cmp(&away(b)));
    Some(door.map_or(Body::Away, |p| Body::Through {
        door: p.end.at,
        name: p.to.clone(),
    }))
}

fn flat(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

/// Where a body at `body` lies from `at`: how far across the ground, and how far above or below
/// when that's a lot, since the map can't show it.
fn lies(body: [f64; 3], at: [f64; 3]) -> String {
    let (across, up) = (flat(body, at).round(), body[1] - at[1]);
    if up.abs() < WELL_OFF_FT {
        return format!("Your body is {across} ft away.");
    }
    let off = format!(
        "{} ft {} you",
        up.abs().round(),
        if up > 0.0 { "above" } else { "below" }
    );
    if across < WELL_OFF_FT {
        return format!("Your body is {off}.");
    }
    format!("Your body is {across} ft away and {off}.")
}

/// What the death panel shows: its line, and which buttons show.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Panel {
    pub line: String,
    pub release: bool,
    /// Near your body, as a ghost, so you can come back to life there.
    pub can_resurrect: bool,
    pub healer: bool,
    /// The line for an offer to bring you back, while one stands.
    pub offer: Option<String>,
}

impl Panel {
    /// Whether there's nothing to do in it, as for a ghost away from its body and any healer:
    /// then it's only a line saying where your body is.
    pub fn quiet(&self) -> bool {
        !self.release && !self.can_resurrect && !self.healer && self.offer.is_none()
    }
}

/// The death panel for you standing at `at`, your body being at `body`, or None while you're alive.
pub fn panel(scene: &Scene, at: [f64; 3], body: Option<&Body>) -> Option<Panel> {
    let (death, _) = scene.death.as_ref()?;
    if death.state == "alive" {
        return None;
    }
    let mut out = Panel {
        release: death.state == "dead",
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
        out.can_resurrect = matches!(body, Some(Body::Here(b)) if distance(*b, at) <= CORPSE_REACH_FT);
        out.healer = scene.graveyards.iter().any(|g| flat(g.at, at) <= HEALER_REACH_FT);
        out.line = if out.can_resurrect {
            "You're near your body: you can come back to life here.".into()
        } else {
            match body {
                Some(Body::Here(b)) => lies(*b, at),
                Some(Body::Through { door, name }) => format!(
                    "Your body is in {name}. Walk into its portal, {} ft away, to come back to life.",
                    flat(*door, at).round()
                ),
                Some(Body::Away) => "Your body is far away.".into(),
                None => "You're a ghost.".into(),
            }
        };
    }
    Some(out)
}

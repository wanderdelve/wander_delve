//! The secrets on your continent, as the server says them, and the shimmer over those you haven't
//! found, as the old client's `play/secretShimmer.js` has it: faint purple motes rising off each
//! as you come within 30 ft, brightening as you near it, with no sound, so a secret shows only to
//! someone looking round its scene. Once found it shimmers no more.

use wanderdelve_protocol::messages::{SecretSpot, ServerMessage};
use wanderdelve_render::Camera;
use wanderdelve_render::shapes::Shape;

/// Farther off than this, flat, a secret doesn't shimmer, in feet.
pub const SHIMMER_FT: f64 = 30.0;
/// It fades in over the last of that.
const FADE_FT: f64 = 10.0;
const PURPLE: [f32; 3] = [0.72, 0.42, 1.0];

#[derive(Debug, Default)]
pub struct Secrets {
    pub spots: Vec<SecretSpot>,
}

impl Secrets {
    pub fn hear(&mut self, message: &ServerMessage) {
        match message {
            ServerMessage::Welcome(_) => self.spots.clear(),
            ServerMessage::Secrets(m) => self.spots = m.secrets.clone(),
            ServerMessage::SecretFound(m) => {
                for s in self.spots.iter_mut().filter(|s| s.id == m.id) {
                    s.found = true;
                }
            }
            _ => {}
        }
    }

    /// The shimmer over each secret you haven't found near `you`, standing at its height, or else
    /// on the ground `ground` gives at its (x, z), seen from `camera` at `now` seconds.
    pub fn shimmer(
        &self,
        you: [f64; 3],
        ground: impl Fn(f64, f64) -> Option<f64>,
        camera: &Camera,
        now: f64,
    ) -> Vec<Shape> {
        let mut out = Vec::new();
        for s in self.spots.iter().filter(|s| !s.found) {
            let [x, z] = s.at;
            let glow = glow((x - you[0]).hypot(z - you[2]));
            if glow <= 0.0 {
                continue;
            }
            if let Some(y) = s.y.or_else(|| ground(x, z)) {
                out.extend(crate::motes::rising_in([x, y, z], PURPLE, glow, camera, now));
            }
        }
        out
    }
}

/// How bright a secret's shimmer is `distance` ft off, flat, 0 to 1.
pub fn glow(distance: f64) -> f32 {
    ((SHIMMER_FT - distance) / FADE_FT).clamp(0.0, 1.0) as f32
}

#[cfg(test)]
#[path = "secrets_tests.rs"]
mod tests;

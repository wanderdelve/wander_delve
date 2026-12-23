//! Falling damage. A player who lands after a fall of more than 40 ft takes a share of their most
//! health that grows evenly with the distance, all of it at 200 ft, so the fall kills. Absorbs and
//! armor don't stop it. Landing in deep water isn't a landing, so it costs nothing. Mobs don't
//! take it.

use crate::combat::{Combat, hit};
use crate::state::CombatState;
use crate::time::Time;

/// How far a player can fall for nothing.
pub const SAFE_FALL_FT: f64 = 40.0;
/// How far a fall has to be to take all of a player's most health.
pub const DEADLY_FALL_FT: f64 = 200.0;

/// The share of most health a fall of `ft` takes.
pub fn fall_share(ft: f64) -> f64 {
    ((ft - SAFE_FALL_FT) / (DEADLY_FALL_FT - SAFE_FALL_FT)).clamp(0.0, 1.0)
}

impl<S: CombatState> Combat<S> {
    /// Hurts a player who just landed after falling `ft`.
    pub fn fell(&mut self, u: i64, ft: f64, now: Time) {
        let share = fall_share(ft);
        if share <= 0.0 || !self.present(u) || self.dead(u) {
            return;
        }
        let most = self.units[&u].max_health;
        let mut h = hit(u, u, "damage");
        h.environment = "falling".to_string();
        self.harm(None, u, most * share, &mut h, None, now);
        self.show_hit(u, u, h);
    }
}

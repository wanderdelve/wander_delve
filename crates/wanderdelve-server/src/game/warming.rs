//! Having the ground made ahead of where players are, so mobs near them find paths without
//! waiting on it: the spawns when the server starts, and then near each player once a second.

use wanderdelve_combat::{SECOND, Time};

use super::Game;

/// How far round a player the ground is made ahead of them, in feet.
pub const WARM_FT: f64 = 600.0;

impl Game {
    /// Starts each continent's ground warmer, and has it make the ground at the spawns.
    pub fn with_warming(mut self) -> Game {
        for g in self.grounds().values() {
            g.start_warming();
        }
        for origin in &self.world.origins {
            for s in &origin.spawns {
                if let Some(g) = self.grounds().get(&s.continent) {
                    g.warm(s.at[0], s.at[1], WARM_FT);
                }
            }
        }
        self.warming = true;
        self
    }

    /// Has the ground near each player made, once a second.
    pub(super) fn warm_near_players(&mut self, now: Time) {
        if !self.warming || now.before(self.warmed_at.add(SECOND)) {
            return;
        }
        self.warmed_at = now;
        let state = &self.combat.state;
        for p in state.ecs.query::<&super::Player>().iter() {
            if let Some(g) = state.grounds.get(&p.continent) {
                g.warm(p.at[0], p.at[2], WARM_FT);
            }
        }
    }
}

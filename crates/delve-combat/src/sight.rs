//! Whether abilities can see what they're on (combatSight.go).

use tracing::warn;

use crate::combat::{Combat, facing};
use crate::state::CombatState;

impl<S: CombatState> Combat<S> {
    /// Whether someone with their feet at `from` can see what has its feet at `to`. With no
    /// ground to go by, or trouble reading it, nothing's in the way.
    pub fn sees(&self, continent: &str, from: [f64; 3], to: [f64; 3]) -> bool {
        let Some(g) = self.state.ground(continent) else {
            return true;
        };
        match g.sees(from, to) {
            Ok(clear) => clear,
            Err(err) => {
                warn!("line of sight on {continent}: {err}");
                true
            }
        }
    }

    /// Where a unit's feet are, if it's here.
    pub(crate) fn feet_of(&self, id: i64) -> Option<[f64; 3]> {
        self.unit(id, "").map(|u| u.body.at)
    }

    /// Whether the caster can still see what a cast is on.
    pub(crate) fn sees_cast(&self, u: i64, cast: u64) -> bool {
        let (Some(c), Some(me)) = (self.casts.get(&cast), self.units.get(&u)) else {
            return true;
        };
        if let Some(spot) = c.spot {
            return self.sees(&me.body.continent, me.body.at, spot);
        }
        if c.target == 0 || c.target == u {
            return true;
        }
        match self.feet_of(c.target) {
            None => true,
            Some(at) => self.sees(&me.body.continent, me.body.at, at),
        }
    }

    /// Whether a unit is facing what's at `from`.
    pub(crate) fn sees_from_front(&self, on: i64, from: [f64; 3]) -> bool {
        match self.units.get(&on) {
            None => true,
            Some(v) => facing(v.body.at, v.body.yaw, from),
        }
    }
}

//! Whether abilities can see what they're on (combatSight.go).

use std::sync::Arc;

use tracing::warn;
use wanderdelve_nav::{NavGround, SeenBy};

use crate::combat::{Combat, facing};
use crate::state::CombatState;

impl<S: CombatState> Combat<S> {
    /// Whether someone with their feet at `from` can see what has its feet at `to`. With no
    /// ground to go by, or trouble reading it, nothing's in the way.
    pub fn sees(&self, continent: &str, from: [f64; 3], to: [f64; 3]) -> bool {
        self.seen(self.state.ground(continent), continent, from, to)
    }

    /// Whether `u` can see what has its feet at `to`, from where it is. A character's sight is
    /// blocked by the placed objects there for it.
    pub(crate) fn sees_to(&self, u: i64, to: [f64; 3]) -> bool {
        let Some(me) = self.units.get(&u) else {
            return true;
        };
        self.seen(self.ground_seen_by(u), &me.body.continent, me.body.at, to)
    }

    /// The ground `u` is on as it finds it: for a character, with the placed objects there for it.
    pub(crate) fn ground_seen_by(&self, u: i64) -> Option<SeenBy<Arc<dyn NavGround>>> {
        Some(SeenBy {
            ground: self.state.ground(&self.units.get(&u)?.body.continent)?,
            flags: self.lore.players.contains_key(&u).then(|| self.flags(u)),
        })
    }

    /// Whether placed object `id`, standing at `at`, is there for character `u`.
    pub fn object_there(&self, u: i64, id: &str, at: [f64; 2]) -> bool {
        let here = self.units.get(&u).map(|u| u.body.continent.as_str());
        let Some(g) = here.and_then(|c| self.state.ground(c)).filter(|_| !id.is_empty()) else {
            return true;
        };
        g.has_for(id, at, &self.flags(u)).unwrap_or_else(|err| {
            warn!("object {id}: {err}");
            true
        })
    }

    fn seen(&self, g: Option<impl NavGround>, continent: &str, from: [f64; 3], to: [f64; 3]) -> bool {
        let Some(g) = g else {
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
        let Some(c) = self.casts.get(&cast) else {
            return true;
        };
        if let Some(spot) = c.spot {
            return self.sees_to(u, spot);
        }
        if c.target == 0 || c.target == u {
            return true;
        }
        match self.feet_of(c.target) {
            None => true,
            Some(at) => self.sees_to(u, at),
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

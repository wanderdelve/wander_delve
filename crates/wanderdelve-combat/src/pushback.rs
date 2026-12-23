//! Pushback. A hit that does damage to someone casting lets the cast go half a second later, and
//! one on someone channelling ends the channel half a second sooner, for the first two hits of a
//! cast. Ticks of damage over time, harm the world does and a unit's own damage don't push back,
//! and a status that's immune to `pushback` stops it.

use wanderdelve_protocol::messages::{PushedBackFromServer, ServerMessage};

use crate::combat::{Combat, cast_of};
use crate::state::CombatState;
use crate::time::{Time, seconds};

/// How much each push moves a cast's release, or takes off a channel.
pub const PUSHBACK_S: f64 = 0.5;
/// How many hits of one cast push it back.
pub const PUSHBACKS: u32 = 2;

impl<S: CombatState> Combat<S> {
    /// Pushes back what `on` is casting, as a hit lands on it.
    pub(crate) fn push_back(&mut self, on: i64, now: Time) {
        let Some(key) = self
            .units
            .get(&on)
            .and_then(|v| v.fighter.as_ref())
            .and_then(|f| f.cast)
        else {
            return;
        };
        if self.immune_to(on, "pushback", now) {
            return;
        }
        let Some(c) = self.casts.get_mut(&key) else {
            return;
        };
        if c.stopped || c.pushed >= PUSHBACKS {
            return;
        }
        let by = seconds(PUSHBACK_S);
        if !c.released {
            c.release = c.release.add(by);
            c.ends = c.ends.add(by);
        } else if c.channel && now.before(c.ends) {
            c.ends = c.ends.add(-by).max(now);
            c.cut = true;
        } else {
            return;
        }
        c.pushed += 1;
        self.tell_of(
            on,
            &ServerMessage::PushedBack(PushedBackFromServer {
                id: on,
                seconds: PUSHBACK_S,
            }),
        );
    }

    /// Ends a channel hits have cut short, once its shortened end comes: it ends as a channel does,
    /// and its ticks still to come never land.
    pub(crate) fn end_cut_channel(&mut self, u: i64, key: u64, now: Time) {
        let Some(c) = self.casts.get(&key) else {
            return;
        };
        let (target, ability) = (c.target, c.ability.clone());
        let ctx = cast_of(&ability);
        self.fire(
            crate::triggers::Event::new("channelEnd", u, target).ctx(&ctx),
            now,
        );
        self.stop_cast(u);
    }
}

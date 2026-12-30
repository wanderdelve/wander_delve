//! When a dead mob comes back: after its placing's respawn, give or take JITTER, so mobs killed
//! together don't all come back together. A mob of a spawn area that refills comes back sooner the
//! fewer of its area's mobs are alive: each dead one's time left runs REFILL_PACE times faster
//! with none alive, and at its own pace with all of them, worked out again each time one of the
//! area's mobs dies or comes back.

use crate::combat::Combat;
use crate::mobs::RESPAWN_SECONDS;
use crate::state::CombatState;
use crate::time::{Time, seconds, secs};

/// How far a respawn strays from its placing's, as a share either way.
pub const JITTER: f64 = 0.1;
/// How much faster a refilling area's dead come back with none of its mobs alive.
pub const REFILL_PACE: f64 = 10.0;

/// A share from 1 - JITTER to 1 + JITTER, the same each time for mob `id` dying at `now`, from a
/// hash so the dice the rest of combat rolls stay as they were.
pub fn jitter(id: i64, now: Time) -> f64 {
    let mut z = (id as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ now.0 as u64;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    let unit = (z >> 11) as f64 / (1u64 << 53) as f64;
    1.0 + JITTER * (2.0 * unit - 1.0)
}

/// How many times faster a refilling area's dead come back with `alive` of its `total` mobs alive.
pub fn refill_pace(alive: usize, total: usize) -> f64 {
    if total == 0 {
        return 1.0;
    }
    let share = alive as f64 / total as f64;
    1.0 / (1.0 / REFILL_PACE + (1.0 - 1.0 / REFILL_PACE) * share)
}

impl<S: CombatState> Combat<S> {
    /// The mobs of mob `m`'s refilling spawn area, `m` among them, or none when it's in no area
    /// that refills.
    fn refill_mates(&self, m: i64) -> Vec<i64> {
        let Some(d) = self.units.get(&m).and_then(|u| u.mob.as_ref()) else {
            return Vec::new();
        };
        if !d.placing.refill || d.placing.spawn_area.is_empty() {
            return Vec::new();
        }
        let (area, continent) = (&d.placing.spawn_area, &d.placing.continent);
        let mut mates: Vec<i64> = self
            .units
            .iter()
            .filter(|(_, u)| {
                u.mob.as_ref().is_some_and(|o| {
                    o.summon.is_none() && &o.placing.spawn_area == area && &o.placing.continent == continent
                })
            })
            .map(|(id, _)| *id)
            .collect();
        mates.sort_unstable();
        mates
    }

    /// How many of `mates` are alive.
    fn alive_of(&self, mates: &[i64]) -> usize {
        mates
            .iter()
            .filter(|id| self.units.get(id).is_some_and(|u| !u.body.dead))
            .count()
    }

    /// Shortens or stretches the time left for the dead among `mates`, but `skip`, as the area's
    /// pace goes from `was` to `now_pace`.
    fn repace(&mut self, mates: &[i64], skip: i64, was: f64, now_pace: f64, now: Time) {
        for id in mates.iter().filter(|id| **id != skip) {
            let Some(u) = self.units.get_mut(id) else {
                continue;
            };
            if !u.body.dead {
                continue;
            }
            if let Some(d) = u.mob.as_mut()
                && !d.placing.stays_dead
                && d.back_at.after(now)
            {
                let left = secs(d.back_at.sub(now)) * was / now_pace;
                d.back_at = now.add(seconds(left));
            }
        }
    }

    /// When mob `m`, dead at `now`, comes back, never for one that stays dead, and with it dead,
    /// the rest of its refilling area's dead come back sooner.
    pub(crate) fn back_at_after_death(&mut self, m: i64, now: Time) -> Time {
        let Some(d) = self.units.get(&m).and_then(|u| u.mob.as_ref()) else {
            return now;
        };
        let stays_dead = d.placing.stays_dead;
        let respawn = if d.placing.respawn <= 0.0 {
            RESPAWN_SECONDS
        } else {
            d.placing.respawn
        };
        let mut after = respawn * jitter(m, now);
        let mates = self.refill_mates(m);
        if !mates.is_empty() {
            let others: Vec<i64> = mates.iter().copied().filter(|id| *id != m).collect();
            let alive = self.alive_of(&others);
            let (was, pace) = (
                refill_pace(alive + 1, mates.len()),
                refill_pace(alive, mates.len()),
            );
            self.repace(&mates, m, was, pace, now);
            after /= pace;
        }
        if stays_dead {
            return Time::NEVER;
        }
        now.add(seconds(after))
    }

    /// Mob `m` is back at `now`: the rest of its refilling area's dead take longer again.
    pub(crate) fn refill_on_return(&mut self, m: i64, now: Time) {
        let mates = self.refill_mates(m);
        if mates.is_empty() {
            return;
        }
        let alive = self.alive_of(&mates);
        let (was, pace) = (
            refill_pace(alive.saturating_sub(1), mates.len()),
            refill_pace(alive, mates.len()),
        );
        self.repace(&mates, m, was, pace, now);
    }
}

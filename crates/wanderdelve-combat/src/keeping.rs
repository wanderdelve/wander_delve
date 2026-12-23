//! What's kept of a player between visits (game/leaving.go's keep, keptNow and restore): its
//! health, its cooldowns and the statuses it put on itself, and while it's been gone only a little
//! while, its resources and lockouts too. Statuses, cooldowns and lockouts run on while it's gone,
//! but nothing ticks.

use std::collections::BTreeMap;

use wanderdelve_rules::combat::{GHOST_ID, RESTING_ID, SOLO_IDS};

use crate::combat::{Combat, live};
use crate::state::CombatState;
use crate::time::Time;
use crate::unit::{Held, StatusKey};

/// What's kept of a player as it leaves: always its health, live cooldowns and own statuses, by
/// id; and for a short keep, its resources and lockouts.
#[derive(Debug, Clone, Default)]
pub struct Keeping {
    pub health: f64,
    pub cooldowns: BTreeMap<String, Vec<Time>>,
    pub statuses: Vec<(String, Held)>,
    pub resources: BTreeMap<String, f64>,
    pub lockouts: BTreeMap<String, Time>,
}

/// Whether a status goes with a player that leaves. What a class gives for good comes back with
/// it, what others put on goes when they do, and what an effect area keeps on goes with the
/// effect area. Resting comes from where it is, so it isn't kept either.
pub fn keeps(id: i64, key: &StatusKey, held: &Held) -> bool {
    !held.granted
        && key.from == id
        && key.id != RESTING_ID
        && key.id != GHOST_ID
        && !SOLO_IDS.contains(&key.id.as_str())
        && held.effect_area.is_none()
        && held.effect_areas.is_empty()
}

impl<S: CombatState> Combat<S> {
    /// What to keep of a player now, or None for one not in combat.
    pub fn keeping(&self, id: i64, now: Time) -> Option<Keeping> {
        let u = self.units.get(&id)?;
        let f = u.fighter.as_ref()?;
        let mut statuses: Vec<(String, Held)> = u
            .statuses
            .iter()
            .filter(|(key, held)| keeps(id, key, held))
            .map(|(key, held)| (key.id.clone(), held.clone()))
            .collect();
        statuses.sort_by_key(|(_, h)| h.serial);
        Some(Keeping {
            health: u.health,
            cooldowns: f
                .cooldowns
                .iter()
                .map(|(k, spent)| (k.clone(), live(spent, now)))
                .filter(|(_, left)| !left.is_empty())
                .collect(),
            statuses,
            resources: f.resources.clone(),
            lockouts: f.lockouts.clone(),
        })
    }

    /// Gives a player entering again what was kept of it, as it left at `left`: its health, its
    /// cooldowns and statuses, and with `all`, its resources and lockouts. Statuses that ran out
    /// meanwhile stay gone. The rest have run on, but nothing ticked: each periodic effect next
    /// ticks as long after now as it was going to after it left.
    pub fn restore_kept(&mut self, id: i64, k: Keeping, left: Time, all: bool, now: Time) {
        let serials: Vec<u64> = k.statuses.iter().map(|_| self.serial()).collect();
        let Some(u) = self.units.get_mut(&id) else { return };
        if k.health > 0.0 {
            u.health = k.health.min(u.max_health);
        }
        for (n, (status, mut held)) in k.statuses.into_iter().enumerate() {
            if held.until != Time::default() && !held.until.after(now) {
                continue;
            }
            for next in held.ticks.values_mut() {
                *next = now.add(next.sub(left).max(0));
            }
            held.serial = serials[n];
            u.statuses.insert(StatusKey::new(&status, id), held);
        }
        let Some(f) = u.fighter.as_mut() else { return };
        for (key, spent) in k.cooldowns {
            let left = live(&spent, now);
            if !left.is_empty() {
                f.cooldowns.insert(key, left);
            }
        }
        if all {
            for (key, v) in k.resources {
                if let Some(r) = f.resources.get_mut(&key) {
                    *r = v;
                }
            }
            f.lockouts = k.lockouts;
            f.res_changed = true;
        }
    }
}

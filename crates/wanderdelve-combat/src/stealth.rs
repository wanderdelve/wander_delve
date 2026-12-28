//! Stealth: who holds it, who sees through it and what ends it (stealth.go). What each player is
//! shown of it, as units come into view, is the server's.

use wanderdelve_rules::combat::{Status, StatusEffect};

use crate::combat::{Combat, distance, facing};
use crate::state::CombatState;
use crate::time::{Duration, SECOND, Time, seconds};
use crate::unit::{Held, StatusKey, Unit};

/// How near a watcher spots a hider of its own level in front of it.
pub const DETECT_FT: f64 = 25.0;
/// Feet less for each level the hider's stealth has over the watcher's detection.
pub const DETECT_PER_LEVEL: f64 = 2.5;
/// The least that is.
pub const DETECT_MIN_FT: f64 = 5.0;
/// And the most.
pub const DETECT_MAX_FT: f64 = 60.0;
/// Of that, for a hider behind the watcher.
pub const DETECT_BEHIND: f64 = 1.0 / 3.0;
/// How much further off a watcher keeps seeing a hider it's spotted.
pub const KEEP_SIGHT_FT: f64 = 8.0;
/// How long a mob that spawns stealthed stays out of it at peace.
pub const RESTEALTH_AFTER: Duration = 10 * SECOND;

/// How a watcher sees someone stealthed. Someone who isn't is "".
pub const SHADE_HIDDEN: &str = "hidden";
pub const SHADE_SEEN: &str = "seen";

/// The first of a status's effects of a type.
pub fn effect_of<'a>(s: &'a Status, kind: &str) -> Option<&'a StatusEffect> {
    s.effects.iter().find(|e| e.r#type == kind).map(|e| &**e)
}

/// The stealth a unit holds.
pub(crate) fn stealth_of(u: &Unit) -> Option<(&StatusKey, &Held)> {
    u.statuses
        .iter()
        .find(|(_, h)| effect_of(&h.def, "stealth").is_some())
}

/// Whether a mob's creature sees through stealth.
pub fn sees_stealth(u: &Unit) -> bool {
    u.mob
        .as_ref()
        .and_then(|m| m.creature.as_deref())
        .is_some_and(|c| c.sees_stealth)
}

pub(crate) fn stealthed(u: &Unit) -> bool {
    stealth_of(u).is_some()
}

/// The level a unit fights at.
pub(crate) fn level_of(u: &Unit) -> i64 {
    if u.player {
        return u.fighter.as_ref().map_or(0, |f| f.level);
    }
    u.base.level
}

/// Whether abilities and conditions treat a unit as stealthed: in stealth, with a status that
/// counts as it, or a little after stealth ends with one that makes it linger.
pub(crate) fn counts_as_stealthed(u: &Unit, now: Time) -> bool {
    if stealthed(u) {
        return true;
    }
    for held in u.statuses.values() {
        if effect_of(&held.def, "countsAsStealthed").is_some() {
            return true;
        }
        if let Some(e) = effect_of(&held.def, "stealthLinger")
            && let Some(f) = &u.fighter
            && let Some(ended) = f.since.get("stealth")
            && now.sub(*ended) < seconds(e.seconds)
        {
            return true;
        }
    }
    false
}

impl<S: CombatState> Combat<S> {
    /// How a watcher sees a unit. Players see stealthed players, and mobs mobs, and a mob whose
    /// creature sees stealth sees everyone; but a player sees
    /// a stealthed mob, and a mob a stealthed player, only near enough: nearer by each level the
    /// hider's level and stealth have over the watcher's level and detection, and nearer still
    /// behind the watcher. A watcher that sees it already (`seeing`) keeps seeing it
    /// KEEP_SIGHT_FT further.
    pub fn shade(&self, watcher: i64, hider: i64, seeing: bool, now: Time) -> &'static str {
        let (Some(w), Some(h)) = (self.units.get(&watcher), self.units.get(&hider)) else {
            return "";
        };
        if !stealthed(h) {
            return "";
        }
        if watcher == hider || w.foe() == h.foe() {
            return SHADE_SEEN;
        }
        if w.body.continent != h.body.continent {
            return SHADE_HIDDEN;
        }
        if sees_stealth(w) {
            return SHADE_SEEN;
        }
        let other = |u: i64, stat: &str| self.stats_of(u, None, now).other(stat);
        let gap = (level_of(h) - level_of(w)) as f64 + other(hider, "stealth") - other(watcher, "detection");
        let mut reach = (DETECT_FT - DETECT_PER_LEVEL * gap).clamp(DETECT_MIN_FT, DETECT_MAX_FT);
        if !facing(w.body.at, w.body.yaw, h.body.at) {
            reach *= DETECT_BEHIND;
        }
        if seeing {
            reach += KEEP_SIGHT_FT;
        }
        if distance(w.body.at, h.body.at) <= reach {
            return SHADE_SEEN;
        }
        SHADE_HIDDEN
    }

    /// Takes a unit out of stealth, as `why` ends it: damage, an action, combat or a reveal. A
    /// status that protects stealth keeps damage from ending it for a while.
    pub(crate) fn unstealth(&mut self, u: i64, why: &str, now: Time) {
        let Some(unit) = self.units.get(&u) else {
            return;
        };
        let Some((key, _)) = stealth_of(unit) else {
            return;
        };
        let key = key.clone();
        if why == "damage" {
            for each in unit.statuses.values() {
                if let Some(e) = effect_of(&each.def, "stealthProtected")
                    && now.sub(each.since) < seconds(e.seconds)
                {
                    return;
                }
            }
        }
        self.take_off(u, &key);
    }

    /// Whether a unit is in combat: a player on any mob's table, or a mob that's fighting.
    pub(crate) fn in_combat_now(&self, u: i64, now: Time) -> bool {
        let Some(unit) = self.units.get(&u) else {
            return false;
        };
        if unit.mob.is_some() {
            return self.mob_fighting(u, now);
        }
        unit.fighter.is_some() && self.in_combat(u, now)
    }

    /// Takes players in combat out of stealth, and those a mob's fighting, and puts mobs that
    /// spawn stealthed back in it once they've been at peace a while.
    pub(crate) fn stealth_combat(&mut self, now: Time) {
        for v in self.unit_ids() {
            let Some(unit) = self.units.get(&v) else {
                continue;
            };
            if unit.mob.is_none() && self.in_combat_now(v, now) {
                self.unstealth(v, "combat", now);
            }
            let Some(unit) = self.units.get(&v) else {
                continue;
            };
            let Some(m) = &unit.mob else {
                continue;
            };
            if unit.body.dead {
                continue;
            }
            if m.mind.mode == "fight" {
                let continent = unit.body.continent.clone();
                let table: Vec<i64> = m.mind.threat.keys().copied().collect();
                for id in table {
                    if self.unit(id, &continent).is_some() {
                        self.unstealth(id, "combat", now);
                    }
                }
            }
            if self
                .units
                .get(&v)
                .and_then(|u| u.mob.as_ref())
                .is_some_and(|m| m.mind.mode.is_empty())
            {
                self.restealth(v, now);
            }
        }
    }

    /// Puts a mob that spawns stealthed back in stealth, once it's been out of it a while.
    fn restealth(&mut self, m: i64, now: Time) {
        let Some(held) = self.stealth_at_peace(m, now) else {
            return;
        };
        let Some(unit) = self.units.get(&m) else {
            return;
        };
        if stealthed(unit) {
            return;
        }
        if let Some(ended) = unit.fighter.as_ref().and_then(|f| f.since.get("stealth"))
            && now.sub(*ended) < RESTEALTH_AFTER
        {
            return;
        }
        let key = StatusKey::new(&held.def.id, m);
        self.add_status(m, key, held, now);
    }

    /// The stealth a mob's creature spawns with, to put on it.
    pub(crate) fn stealth_at_peace(&self, m: i64, now: Time) -> Option<Held> {
        let unit = self.units.get(&m)?;
        let creature = unit.mob.as_ref()?.creature.as_ref()?;
        if creature.stealthed.is_empty() {
            return None;
        }
        let class = unit.fighter.as_ref()?.class.clone()?;
        let s = class.status(&creature.stealthed)?;
        Some(Held::new(
            std::sync::Arc::new(s.clone()),
            &class.id,
            Some(class.clone()),
            now,
        ))
    }
}

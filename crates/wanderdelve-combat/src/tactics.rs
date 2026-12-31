//! Tactics: how a fighting mob picks which of its abilities to use, by its creature's `tactics`.
//!   - random (the default): any it can use now.
//!   - priority: the first in its list it can use now.
//!   - rotation: the next in its list, in turn, waiting for that one to be ready.
//!
//! It chases and swings while none is. Its onDeath ability is only for dying: it uses that as it
//! dies, from where it fell, with no cost or cast time (tactics.go).

use std::sync::Arc;

use wanderdelve_protocol::messages::{Move, ServerMessage, UsedFromServer};

use crate::combat::Combat;
use crate::minds::still;
use crate::state::CombatState;
use crate::time::Time;
use crate::unit::{Casting, Use};

impl<S: CombatState> Combat<S> {
    /// Has a fighting mob use an ability on its target now, as its tactics pick, and says whether
    /// it did (tactics.go's useAbility).
    pub(crate) fn use_tactics(&mut self, m: i64, t: i64, now: Time) -> bool {
        let Some(d) = self.mob_of(m) else {
            return false;
        };
        let Some(c) = d.creature.clone() else {
            return false;
        };
        let tactics = d.mind.phasing.tactics(&c).clone();
        match tactics.r#type.as_str() {
            "priority" => {
                return tactics.abilities.iter().any(|id| self.try_ability(m, t, id, now));
            }
            "rotation" => {
                if tactics.abilities.is_empty() {
                    return false;
                }
                let turn = self.mob_of(m).map_or(0, |d| d.mind.turn);
                let id = &tactics.abilities[turn % tactics.abilities.len()];
                if !self.try_ability(m, t, id, now) {
                    return false;
                }
                if let Some(d) = self.mob_mut(m) {
                    d.mind.turn += 1;
                }
                return true;
            }
            _ => {}
        }
        let ids: Vec<String> = self
            .units
            .get(&m)
            .and_then(|u| u.fighter.as_ref())
            .and_then(|f| f.class.as_ref())
            .map(|class| {
                class
                    .abilities
                    .iter()
                    .map(|a| a.id.clone())
                    .filter(|id| self.in_phase_pool(m, id))
                    .collect()
            })
            .unwrap_or_default();
        let ready: Vec<String> = ids
            .into_iter()
            .filter(|id| *id != c.on_death && self.can_use(m, t, id, now))
            .collect();
        if ready.is_empty() {
            return false;
        }
        let pick = ((self.roll)() * ready.len() as f64) as usize;
        let id = ready[pick.min(ready.len() - 1)].clone();
        self.try_ability(m, t, &id, now)
    }

    /// Whether a mob could use an ability on its target now, standing and facing it, as it would
    /// to cast.
    pub(crate) fn can_use(&mut self, m: i64, t: i64, id: &str, now: Time) -> bool {
        let Some(c) = self.mob_of(m).and_then(|d| d.creature.clone()) else {
            return false;
        };
        let ability = self
            .units
            .get(&m)
            .and_then(|u| u.fighter.as_ref())
            .and_then(|f| f.class.as_ref())
            .and_then(|class| class.ability(id).cloned());
        let Some(ability) = ability else {
            return false;
        };
        // A summon whose creatures came this fight is left for the next.
        let known = !self.summons_spent(m, &ability);
        let built = self.mob_of(m).map_or(1, |d| d.built);
        if id == c.on_death || !known || !c.has_for(id, built) {
            return false;
        }
        let Some(t_at) = self.units.get(&t).map(|u| u.body.at) else {
            return false;
        };
        let u = self.units.get_mut(&m).expect("a mob");
        let face = (t_at[0] - u.body.at[0]).atan2(t_at[2] - u.body.at[2]);
        let (moving, yaw) = (u.body.mv.clone(), u.body.yaw);
        u.body.mv = Move {
            gait: moving.gait.clone(),
            ..Move::default()
        };
        u.body.yaw = face;
        let ok = self
            .check(
                m,
                &Use {
                    ability: id.to_string(),
                    target: t,
                    spot: None,
                },
                now,
            )
            .is_ok();
        if let Some(u) = self.units.get_mut(&m) {
            (u.body.mv, u.body.yaw) = (moving, yaw);
        }
        ok
    }

    /// Has a mob stop, turn to its target and use an ability if it can, and says whether it did.
    pub(crate) fn try_ability(&mut self, m: i64, t: i64, id: &str, now: Time) -> bool {
        if !self.can_use(m, t, id, now) {
            return false;
        }
        let (at, t_at) = (self.units[&m].body.at, self.units[&t].body.at);
        let face = (t_at[0] - at[0]).atan2(t_at[2] - at[2]);
        self.say(m, at, face, still(), now);
        self.use_ability(
            m,
            &Use {
                ability: id.to_string(),
                target: t,
                spot: None,
            },
        );
        true
    }

    /// Has a dying mob use its onDeath ability, from where it fell, at whoever it was fighting,
    /// with no cost or cast time. A channel can't be one: the world's reader leaves it out.
    pub(crate) fn last_act(&mut self, m: i64, now: Time) {
        let Some(u) = self.units.get(&m) else {
            return;
        };
        let (Some(f), Some(d)) = (u.fighter.as_ref(), u.mob.as_ref()) else {
            return;
        };
        let Some(c) = d.creature.as_ref() else {
            return;
        };
        if c.on_death.is_empty() {
            return;
        }
        let Some(class) = f.class.as_ref() else {
            return;
        };
        let Some(found) = class.ability(&c.on_death) else {
            return;
        };
        if found.channel.is_some() {
            return;
        }
        let mut a = found.clone();
        (a.cost, a.cast_time) = (Vec::new(), 0.0);
        let mut target = 0;
        if a.target == "enemy" || a.target == "ally" || a.target == "any" {
            target = d.mind.target;
            if self.unit(target, &u.body.continent).is_none() {
                return; // it needs someone to aim at
            }
        }
        let class_id = class.id.clone();
        self.tell_of(
            m,
            &ServerMessage::Used(UsedFromServer {
                id: m,
                class: class_id,
                ability: a.id.clone(),
                target,
                school: a.school.clone(),
                schools: a.schools.clone(),
                animation: a.animation.clone(),
                ..UsedFromServer::default()
            }),
        );
        let mut cast = Casting::new(Arc::new(a), target, None);
        (cast.release, cast.ends, cast.last) = (now, now, true);
        let key = self.keep_cast(cast);
        self.release(m, key, now);
    }
}

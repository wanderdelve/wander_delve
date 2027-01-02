//! Threat: each placed mob in a fight keeps how much each unit fighting it has made it want to hit
//! that one, and fights whoever has the most. Damage done to a mob makes that much threat on it,
//! and healing makes half the healing that lands, split among the mobs fighting the healer or the
//! one healed. The `threat` stat multiplies both. A mob changes target only when someone passes its
//! target's threat by a tenth, from within its melee reach, or by three tenths from further off. A
//! taunt puts you level with its top and makes it fight you for a while. Going home or dying clears
//! it (threat.go). A spirit's threat goes on its summoner (spirits.go's forMobs).

use wanderdelve_protocol::messages::{AggroFromServer, ServerMessage};
use wanderdelve_rules::combat::{Effect, HitContext};

use crate::combat::{Combat, distance};
use crate::facts::{melee_reach, range_reach};
use crate::state::CombatState;
use crate::time::{Time, seconds};

/// Threat for each point of healing that lands.
pub const HEAL_THREAT: f64 = 0.5;
/// How far past the target's threat, from within melee reach, to pull a mob, and from further off.
pub const MELEE_SWITCH: f64 = 1.1;
pub const RANGE_SWITCH: f64 = 1.3;

impl<S: CombatState> Combat<S> {
    /// A unit's `threat` stat, for a hit or heal.
    pub(crate) fn threat_multiplier(&self, u: Option<i64>, ctx: Option<&HitContext>, now: Time) -> f64 {
        let Some(u) = u.filter(|u| self.units.get(u).is_some_and(|v| !v.foe())) else {
            return 1.0;
        };
        match self.stats_of(u, ctx, now).others.get("threat") {
            Some(p) => p.max(0.0),
            None => 1.0,
        }
    }

    /// Whether a unit is on the players' side and there to fight with them: a player, or a summon
    /// out, or an NPC alive (summons.go's sides).
    pub(crate) fn sides(&self, u: i64) -> bool {
        self.present(u)
            || self.units.get(&u).is_some_and(|v| {
                v.mob.as_ref().is_some_and(|m| m.summon.is_some() || m.npc()) && !v.body.dead
            })
    }

    /// Who gets the threat a unit makes: someone a `redirectThreat` of its sends it to, while that
    /// holds, or the unit itself.
    pub(crate) fn redirected(&self, from: i64, now: Time) -> i64 {
        let Some(u) = self.units.get(&from) else {
            return from;
        };
        for (key, held) in &u.statuses {
            for e in &held.def.effects {
                if e.r#type != "redirectThreat"
                    || (e.seconds > 0.0 && now.sub(held.since) > seconds(e.seconds))
                {
                    continue;
                }
                let id = if e.to == "caster" { key.from } else { held.aimed_at };
                if let Some(to) = self.unit(id, &u.body.continent)
                    && to.id != from
                    && self.sides(to.id)
                    && to.health > 0.0
                {
                    return to.id;
                }
            }
        }
        from
    }

    /// Has a unit make threat on a placed mob, which fights it if it was at peace. An NPC takes
    /// threat from the mobs that hurt it, and a mob from NPCs as from players.
    pub(crate) fn add_threat(&mut self, m: i64, from: Option<i64>, n: f64, now: Time) {
        let Some(from) = from.map(|f| self.for_mobs(f)) else {
            return;
        };
        if !self.fightable(m, from) || !self.placed_alive(m) || self.mode_of(m) == "home" {
            return;
        }
        self.engage(m, from, now);
        if self.mode_of(m) != "fight" {
            return;
        }
        let to = self.redirected(from, now);
        if let Some(d) = self.units.get_mut(&m).and_then(|u| u.mob.as_mut()) {
            d.mind.threat.entry(from).or_insert(0.0); // whoever hits it is on its table, whoever gets the threat
            *d.mind.threat.entry(to).or_insert(0.0) += n.max(0.0);
        }
        self.faces(from, m);
        self.faces(to, m);
    }

    /// Whether a mob was placed and is alive: one that can fight, unlike a training dummy.
    pub(crate) fn placed_alive(&self, m: i64) -> bool {
        self.units.get(&m).is_some_and(|u| {
            u.mob
                .as_ref()
                .is_some_and(|d| !d.training && d.creature.is_some())
                && !u.body.dead
        })
    }

    /// What a mob's mind is doing: "", fight or home.
    pub(crate) fn mode_of(&self, m: i64) -> &str {
        self.units
            .get(&m)
            .and_then(|u| u.mob.as_ref())
            .map_or("", |d| d.mind.mode.as_str())
    }

    /// Puts whoever landed the blow that killed a mob on its table, if it wasn't: a mob killed with
    /// one hit, before it fought anyone, is still that one's kill.
    pub(crate) fn credit_kill(&mut self, m: i64, from: Option<i64>) {
        let Some(from) = from.map(|f| self.for_mobs(f)) else {
            return;
        };
        if !self.fightable(m, from) {
            return;
        }
        if let Some(d) = self.units.get_mut(&m).and_then(|u| u.mob.as_mut()) {
            d.mind.threat.entry(from).or_insert(0.0);
        }
        self.faces(from, m);
    }

    /// Has a heal that landed on a unit make threat on the mobs fighting the healer or the one
    /// healed, split evenly among them.
    pub(crate) fn heal_threat_of(&mut self, healer: i64, on: i64, n: f64, ctx: &HitContext, now: Time) {
        let (Some(h), Some(o)) = (self.units.get(&healer), self.units.get(&on)) else {
            return;
        };
        if h.foe() || o.foe() || n <= 0.0 {
            return;
        }
        let seen: Vec<i64> = self
            .mob_ids()
            .into_iter()
            .filter(|m| {
                self.units.get(m).and_then(|u| u.mob.as_ref()).is_some_and(|d| {
                    (d.mind.threat.contains_key(&on) || d.mind.threat.contains_key(&healer))
                        && d.mind.mode == "fight"
                })
            })
            .collect();
        if seen.is_empty() {
            return;
        }
        let each = n * HEAL_THREAT * self.threat_multiplier(Some(healer), Some(ctx), now) / seen.len() as f64;
        for m in seen {
            self.add_threat(m, Some(healer), each, now);
        }
    }

    /// Puts a unit level with the top of a mob's threat, and has the mob fight it for `duration`.
    pub(crate) fn taunt(&mut self, u: i64, e: &Effect, on: i64, now: Time) -> bool {
        let u = self.for_mobs(u);
        if self.units.get(&on).is_none_or(|v| v.mob.is_none()) {
            return false;
        }
        if self.units.get(&u).is_none_or(|v| v.foe()) || !self.enemies(u, on) {
            return false;
        }
        self.add_threat(on, Some(u), 0.0, now);
        let Some(d) = self.units.get_mut(&on).and_then(|v| v.mob.as_mut()) else {
            return false;
        };
        if d.mind.mode != "fight" {
            return false;
        }
        let top = d.mind.threat.values().fold(0.0_f64, |top, &n| top.max(n));
        let mine = d.mind.threat.entry(u).or_insert(0.0);
        *mine = mine.max(top);
        d.mind.target = u;
        d.mind.taunt_by = u;
        d.mind.taunt_to = now.add(seconds(e.duration));
        true
    }

    /// A `threat` effect: `clear` takes you off a mob's table, and `multiply` scales what you have
    /// on it. A mob's on itself works on its whole table: `clear` wipes everyone's threat to
    /// nothing, keeping them on it, and `multiply` scales everyone's.
    pub(crate) fn change_threat(&mut self, u: i64, e: &Effect, on: i64, now: Time) -> bool {
        let Some(d) = self.units.get(&on).and_then(|v| v.mob.as_ref()) else {
            return false;
        };
        if u == on {
            if d.mind.mode != "fight" {
                return false;
            }
            let m = if e.clear {
                0.0
            } else {
                e.multiply.unwrap_or(1.0).max(0.0)
            };
            if let Some(d) = self.units.get_mut(&on).and_then(|v| v.mob.as_mut()) {
                d.mind.threat.values_mut().for_each(|t| *t *= m);
                d.mind.taunt_by = 0;
            }
            return true;
        }
        if d.mind.mode != "fight" || !d.mind.threat.contains_key(&u) {
            return false;
        }
        if e.clear {
            self.leave_table(on, u, now);
        } else if let Some(m) = e.multiply
            && let Some(t) = self
                .units
                .get_mut(&on)
                .and_then(|v| v.mob.as_mut())
                .and_then(|d| d.mind.threat.get_mut(&u))
        {
            *t *= m.max(0.0);
        }
        true
    }

    /// Takes a unit off every mob's threat, as it dies or leaves. A mob with no one left to fight
    /// goes home.
    pub(crate) fn drop_threat(&mut self, u: i64, now: Time) {
        for m in self.mob_ids() {
            if self
                .units
                .get(&m)
                .and_then(|v| v.mob.as_ref())
                .is_some_and(|d| d.mind.threat.contains_key(&u))
            {
                self.leave_table(m, u, now);
            }
        }
    }

    /// Takes someone off a mob's table. A mob with no one left to fight goes home.
    pub(crate) fn leave_table(&mut self, m: i64, id: i64, now: Time) {
        let Some(d) = self.units.get_mut(&m).and_then(|v| v.mob.as_mut()) else {
            return;
        };
        d.mind.threat.remove(&id);
        if d.mind.taunt_by == id {
            d.mind.taunt_by = 0;
        }
        if d.mind.target != id {
            return;
        }
        d.mind.target = 0;
        match self.most_threat(m) {
            Some(t) => {
                if let Some(d) = self.units.get_mut(&m).and_then(|v| v.mob.as_mut()) {
                    d.mind.target = t;
                }
            }
            None => self.give_up(m, now),
        }
    }

    /// The unit fighting a mob with the most threat on it that's still there to fight, leaving
    /// those that aren't off its table, or None.
    pub(crate) fn most_threat(&mut self, m: i64) -> Option<i64> {
        let unit = self.units.get(&m)?;
        let d = unit.mob.as_ref()?;
        let continent = unit.body.continent.clone();
        let mut best: Option<i64> = None;
        let mut best_threat = -1.0;
        let mut gone = Vec::new();
        for (&id, &n) in &d.mind.threat {
            let there = self.unit(id, &continent).is_some_and(|u| u.health > 0.0);
            if !there || !self.fightable(m, id) {
                gone.push(id);
                continue;
            }
            if n > best_threat || (n == best_threat && best.is_some_and(|b| id < b)) {
                (best, best_threat) = (Some(id), n);
            }
        }
        if let Some(d) = self.units.get_mut(&m).and_then(|v| v.mob.as_mut()) {
            for id in gone {
                d.mind.threat.remove(&id);
            }
        }
        best
    }

    /// Who a fighting mob fights now: whoever taunted it while that lasts, its target unless
    /// someone's passed it by enough, or whoever has the most threat if its target's gone. None if
    /// no one's left.
    pub(crate) fn target(&mut self, m: i64, now: Time) -> Option<i64> {
        let best = self.most_threat(m)?;
        let unit = self.units.get(&m)?;
        let d = unit.mob.as_ref()?;
        let continent = unit.body.continent.as_str();
        let (taunt_by, current) = (d.mind.taunt_by, d.mind.target);
        let taunted = d.mind.threat.contains_key(&taunt_by)
            && now.before(d.mind.taunt_to)
            && self.unit(taunt_by, continent).is_some();
        let still = d.mind.threat.contains_key(&current) && self.unit(current, continent).is_some();
        let pick = if taunted {
            taunt_by
        } else if !still {
            best
        } else if best != current {
            let need = if distance(self.units[&best].body.at, unit.body.at) <= self.reach_to(m, best) {
                MELEE_SWITCH
            } else {
                RANGE_SWITCH
            };
            if d.mind.threat[&best] > d.mind.threat[&current] * need {
                best
            } else {
                current
            }
        } else {
            current
        };
        if let Some(d) = self.units.get_mut(&m).and_then(|v| v.mob.as_mut()) {
            d.mind.target = pick;
        }
        Some(pick)
    }

    /// How near a mob has to be to t, center to center, to swing at it.
    pub(crate) fn reach_to(&self, m: i64, t: i64) -> f64 {
        let (mu, tu) = (self.units.get(&m), self.units.get(&t));
        let r = mu
            .and_then(|u| u.mob.as_ref())
            .and_then(|d| d.creature.as_ref())
            .map(|c| c.attack.range)
            .unwrap_or_default();
        if !r.melee && r.feet > 0.0 {
            return range_reach(r.feet, mu, tu);
        }
        melee_reach(mu, tu)
    }

    /// Tells those near who a mob is fighting, if that's changed, as an aggro message does.
    pub(crate) fn tell_aggro(&mut self, m: i64, target: i64) {
        self.tell_of(m, &ServerMessage::Aggro(AggroFromServer { id: m, target }));
    }
}

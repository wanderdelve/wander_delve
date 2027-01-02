//! Allies a mob aims at: an ability that says `aim` goes on the ally it names, its summoner, the
//! most hurt near or the nearest of `aimCreature`, and the mob walks into range of it first. An
//! enemy ability can aim too, at a foe other than the one it fights or at the farthest.

use wanderdelve_rules::combat::{Ability, Aim};

use crate::combat::{Combat, distance};
use crate::facts::{melee_reach, range_reach};
use crate::state::CombatState;

/// How far a mob looks for an ally to aim at.
pub const AIM_LOOK_FT: f64 = 100.0;

impl<S: CombatState> Combat<S> {
    /// Who mob `m` aims ability `a` at: its target `t`, or the ally its `aim` names, or None when
    /// there's no such ally.
    pub(crate) fn aimed(&mut self, m: i64, t: i64, a: &Ability) -> Option<i64> {
        match a.aimed_at() {
            None => Some(t),
            Some(Aim::Summoner) => self.summoner_of(m),
            Some(Aim::NotTank) => {
                let others: Vec<i64> = self.foes_of(m).into_iter().filter(|&f| f != t).collect();
                if others.is_empty() {
                    return Some(t);
                }
                let k = ((self.roll)() * others.len() as f64) as usize;
                Some(others[k.min(others.len() - 1)])
            }
            Some(Aim::Farthest) => {
                let me = self.units.get(&m)?.body.at;
                let far = |f: &i64| self.units.get(f).map_or(0.0, |u| distance(me, u.body.at));
                let foes = self.foes_of(m);
                foes.into_iter()
                    .max_by(|a, b| far(a).total_cmp(&far(b)))
                    .or(Some(t))
            }
            Some(aim) => self.ally_near(m, &aim),
        }
    }

    /// The foes on mob `m`'s threat table that are there to fight, in id order.
    fn foes_of(&self, m: i64) -> Vec<i64> {
        let Some(me) = self.units.get(&m) else {
            return Vec::new();
        };
        let mut out: Vec<i64> = self
            .mob_of(m)
            .map(|d| d.mind.threat.keys().copied().collect())
            .unwrap_or_default();
        out.retain(|f| {
            self.units
                .get(f)
                .is_some_and(|u| !u.body.dead && u.body.continent == me.body.continent)
        });
        out.sort_unstable();
        out
    }

    /// The most hurt ally near mob `m`, itself too, or the nearest of a creature.
    fn ally_near(&self, m: i64, aim: &Aim) -> Option<i64> {
        let me = self.units.get(&m)?;
        let mut best: Option<(f64, i64)> = None;
        for id in self.mob_ids() {
            let Some(u) = self.units.get(&id) else {
                continue;
            };
            let gap = distance(me.body.at, u.body.at);
            let near = u.body.continent == me.body.continent && gap <= AIM_LOOK_FT;
            if !near || u.body.dead || (id != m && self.enemies(m, id)) {
                continue;
            }
            let score = match aim {
                Aim::Hurt if u.health < u.max_health => u.health / u.max_health.max(1.0),
                Aim::Creature(c) if id != m && of_creature(u, c) => gap,
                _ => continue,
            };
            if best.is_none_or(|(b, _)| score < b) {
                best = Some((score, id));
            }
        }
        best.map(|(_, id)| id)
    }

    /// Has mob `m` walk to ally `a` before it uses ability `ability` on it, till it's well in
    /// range.
    pub(crate) fn approach(&mut self, m: i64, a: i64, ability: &Ability) {
        let (me, them) = (self.units.get(&m), self.units.get(&a));
        let reach = match ability.range.melee || ability.range.feet <= 0.0 {
            true => melee_reach(me, them),
            false => range_reach(ability.range.feet, me, them),
        };
        if let Some(d) = self.mob_mut(m) {
            (d.mind.approach, d.mind.approach_ft) = (a, reach * 0.8);
        }
    }

    /// The ally mob `m` is walking to, and how near it's going, while it's there to go to.
    pub(crate) fn approaching(&self, m: i64) -> Option<(i64, f64)> {
        let d = self.mob_of(m)?;
        let a = d.mind.approach;
        let there = self
            .units
            .get(&a)
            .is_some_and(|u| !u.body.dead && u.body.continent == self.units[&m].body.continent);
        (a != 0 && there).then_some((a, d.mind.approach_ft))
    }
}

/// Whether unit `u` is a mob of creature `c`.
fn of_creature(u: &crate::Unit, c: &str) -> bool {
    u.mob
        .as_ref()
        .and_then(|d| d.creature.as_ref())
        .is_some_and(|k| k.id == c)
}

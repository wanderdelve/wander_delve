//! Adds: the creatures a mob's `summon` effect brings into its fight. Each is a mob of its
//! creature, at its summoner's level and group, that fights its summoner's foes by its own threat,
//! inside its summoner's leash. When its summoner gives up, its adds go. When its summoner dies,
//! they fight on, and go once they've no one left to fight or are led out of its leash.

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::sync::Arc;

use wanderdelve_rules::combat::Effect;
use wanderdelve_world::{Creature, Levels, Placed, Spot, is_spot_family, spot_family};

use crate::combat::{Combat, UnitRef};
use crate::state::CombatState;
use crate::stealth::level_of;
use crate::time::Time;
use crate::unit::Mind;

/// What a mob that's an add knows of it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Add {
    /// The mob that summoned it.
    pub summoner: UnitRef,
    /// When it goes, for a summon that says how long it `lasts`.
    pub until: Option<Time>,
}

impl<S: CombatState> Combat<S> {
    /// Gives combat the world's creatures, which a `summon` effect brings by id.
    pub fn set_creatures(&mut self, creatures: &[Arc<Creature>]) {
        self.creatures = creatures
            .iter()
            .map(|c| (c.id.clone(), c.clone()))
            .collect::<BTreeMap<_, _>>();
    }

    /// Brings the adds a `summon` effect with a creature says, where its mob stands or spread round
    /// it at its `radius`, already fighting whoever it fights. Each creature comes once a fight,
    /// however often its summon is used: killed, it isn't brought again till the next fight. One
    /// that says `again` brings them each time it's used. One that names spots `at` brings them
    /// at those on its summoner's placement, one at each in turn.
    pub(crate) fn summon_adds(&mut self, u: i64, e: &Effect, now: Time) {
        let Some(c) = self.creatures.get(&e.creature).cloned() else {
            self.debug_line(u, format!("summon: there's no creature {:?}", e.creature));
            return;
        };
        if !e.again && self.brought(u, &e.creature) {
            self.debug_line(u, format!("summon: {:?} came this fight", e.creature));
            return;
        }
        if let Some(d) = self.mob_mut(u) {
            d.mind.summoned.insert(e.creature.clone());
        }
        let Some(v) = self.units.get(&u) else {
            return;
        };
        let Some(d) = v.mob.as_ref().filter(|d| d.summon.is_none()) else {
            self.debug_line(u, "summon: only a creature can bring creatures".to_string());
            return;
        };
        let level = level_of(v);
        let (continent, at, yaw, home) = (v.body.continent.clone(), v.body.at, v.body.yaw, d.home);
        let (leash, group) = (d.placing.leash.clone(), d.group);
        // A family's members each in turn from one picked at random; a family the placement has
        // none of is left out, so with only those it spreads them round as with no spots.
        let mut spots: Vec<(String, Option<[f64; 3]>)> = Vec::new();
        for n in &e.at {
            let family = spot_family(&d.placing.spots, n);
            if is_spot_family(n) && !d.placing.spots.contains_key(n) {
                let from = ((self.roll)() * family.len() as f64) as usize;
                let turned = family.iter().cycle().skip(from).take(family.len());
                spots.extend(turned.map(|at| (n.clone(), Some(*at))));
            } else {
                spots.push((n.clone(), d.placing.spots.get(n).copied()));
            }
        }
        let summoner = self.uref(u);
        let count = match (e.count, spots.len()) {
            (n, 0) if !e.at.is_empty() && n <= 0 => e.at.len() as i64,
            (n, 0) => n.max(1),
            (n, spots) if n <= 0 => spots as i64,
            (n, _) => n,
        };
        for i in 0..count {
            let mut spot = at;
            if !spots.is_empty() {
                let k = i as usize % spots.len();
                match spots[k].1 {
                    Some(there) => spot = there,
                    None => {
                        let line = format!("summon: its placement has no spot {:?}", spots[k].0);
                        self.debug_line(u, line);
                    }
                }
            } else if e.radius > 0.0 {
                let turn = yaw + 2.0 * PI * i as f64 / count as f64;
                spot[0] += e.radius * turn.sin();
                spot[2] += e.radius * turn.cos();
            }
            let p = Placed {
                continent: continent.clone(),
                at: Spot(spot),
                yaw: yaw * 180.0 / PI,
                levels: Some(Levels([level, level])),
                group_size: group,
                scales_to_group: Some(false),
                leash: leash.clone(),
                ..Placed::default()
            };
            let id = self.state.new_mob_id();
            let mut add = self.placed(id, &p, c.clone(), None);
            if e.health > 0.0 {
                add.health = (add.max_health * e.health.min(100.0) / 100.0).max(1.0);
            }
            if let Some(d) = add.mob.as_mut() {
                d.home = home; // it's held by its summoner's leash
                let until = (e.lasts > 0.0).then(|| now.add(crate::time::seconds(e.lasts)));
                d.add = Some(Add { summoner, until });
                d.skip_rewards = e.skip_rewards.unwrap_or(true);
            }
            self.insert(add);
            if let Some(v) = self.units.get(&id) {
                self.state.add_summon(v);
            }
            self.join_summoners_fight(id, now);
        }
    }

    /// Whether mob `m`'s summons have brought creature `creature` this fight.
    pub(crate) fn brought(&self, m: i64, creature: &str) -> bool {
        self.mob_of(m).is_some_and(|d| d.mind.summoned.contains(creature))
    }

    /// Whether ability `a` does nothing but bring creatures mob `m` has brought this fight, once
    /// each.
    pub(crate) fn summons_spent(&self, m: i64, a: &wanderdelve_rules::combat::Ability) -> bool {
        let brings = |e: &Effect| e.r#type == "summon" && !e.creature.is_empty() && !e.again;
        !a.effects.is_empty()
            && a.effects
                .iter()
                .all(|e| brings(e) && self.brought(m, &e.creature))
    }

    /// The mob that summoned an add, while it's the one that did.
    pub(crate) fn summoner_of(&self, m: i64) -> Option<i64> {
        let s = self.mob_of(m)?.add?.summoner;
        self.alive(s).then_some(s.id)
    }

    /// Has an add fight everyone its summoner fights, its summoner's target first. False if its
    /// summoner is fighting no one.
    pub(crate) fn join_summoners_fight(&mut self, m: i64, now: Time) -> bool {
        let Some(s) = self.summoner_of(m) else {
            return false;
        };
        let Some(mind) = self.mob_of(s).map(|d| d.mind.clone()) else {
            return false;
        };
        if mind.mode != "fight" {
            return false;
        }
        let foes: Vec<i64> = mind
            .threat
            .keys()
            .copied()
            .filter(|&t| !self.dead(t) && self.fightable(m, t))
            .collect();
        let first = if foes.contains(&mind.target) {
            mind.target
        } else {
            match foes.first() {
                Some(&t) => t,
                None => return false,
            }
        };
        self.engage(m, first, now);
        let Some(d) = self.mob_mut(m).filter(|d| d.mind.mode == "fight") else {
            return false;
        };
        for t in foes {
            d.mind.threat.entry(t).or_insert(0.0);
        }
        true
    }

    /// Whether a mob is an add.
    pub(crate) fn is_add(&self, m: i64) -> bool {
        self.mob_of(m).is_some_and(|d| d.add.is_some())
    }

    /// Has an add with no one left on its table take on its summoner's foes again, while its
    /// summoner fights and it's inside its leash. True if it did.
    pub(crate) fn rejoin(&mut self, m: i64, now: Time) -> bool {
        let Some((at, home, empty)) = self.units.get(&m).and_then(|u| {
            u.mob
                .as_ref()
                .map(|d| (u.body.at, d.home, d.mind.threat.is_empty()))
        }) else {
            return false;
        };
        if !empty || !self.leashed(m, at, home) {
            return false;
        }
        if let Some(d) = self.mob_mut(m) {
            d.mind = Mind::default();
        }
        self.join_summoners_fight(m, now)
    }

    /// Has the adds of a mob that gives up give up too, to go as they next think.
    pub(crate) fn adds_give_up(&mut self, s: i64, now: Time) {
        let summoner = self.uref(s);
        for m in self.mob_ids() {
            let theirs = self.units.get(&m).is_some_and(|u| {
                !u.body.dead
                    && u.mob
                        .as_ref()
                        .and_then(|d| d.add)
                        .is_some_and(|a| a.summoner == summoner)
            });
            if theirs && self.mode_of(m) == "fight" {
                self.give_up(m, now);
            }
        }
    }

    /// Takes away the objects a mob brought, as it dies: a crystal or a nest goes with its boss,
    /// though its other adds fight on.
    pub(crate) fn objects_go(&mut self, s: i64, now: Time) {
        let summoner = self.uref(s);
        for m in self.mob_ids() {
            let object = self.units.get(&m).is_some_and(|u| {
                u.mob.as_ref().is_some_and(|d| {
                    d.add.is_some_and(|a| a.summoner == summoner)
                        && d.creature.as_ref().is_some_and(|c| c.object)
                })
            });
            if object {
                self.add_goes(m, now);
            }
        }
    }

    /// Takes away an add that's given up: it lets go of what it holds, and those fighting it stop.
    pub(crate) fn add_goes(&mut self, m: i64, now: Time) {
        self.let_go(m, now);
        self.take_away(m);
    }
}

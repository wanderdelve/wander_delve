//! How a bot plays in a group: how it picks what to fight (pick), the role it plays (role), and
//! the crowd control it keeps up (cc, on the marked).
//!
//! Picks: "nearest" (the default), "attacker" (what's fighting it, nearest first), "lowest"
//! (lowest health), and "focus", one at a time in a set order every bot agrees on, the mob with
//! the id nearest 0 first, as they were placed.
//!
//! Roles: a "tank" goes for whatever's loose on someone else, taunting it, then what's on it, and
//! only then pulls something fresh; a "healer" heals whoever's lowest, itself included, under
//! heal_allies_below, saving its mana for worse when it's short, and fights nothing, and with
//! heal_waits and a tank it waits as damage does till what it's to fight is held, healing only a
//! tank under tank_danger_below meanwhile; "damage"
//! fights what a tank is holding, waiting threat_wait seconds after it's on the tank, and leaves
//! one that turns on it till it's back; with the "focus" pick, only the next in the set order,
//! waiting for the tank to hold it.

use wanderdelve_protocol::messages::Character;
use wanderdelve_rules::combat::{Ability, Class, helpless};

use super::controls::Controls;
use super::fight::{Fight, bodies, heals, in_range};
use super::state::{State, distance};
use super::strategies::{Config, ConfigError, flag, number};
use super::upkeep::share;

/// A healer heals someone under this share of their health.
const HEAL_ALLIES_BELOW: f64 = 0.8;
/// Short of this share of mana, it heals only those under SAVED_FOR.
const SAVE_MANA_BELOW: f64 = 0.3;
const SAVED_FOR: f64 = 0.5;
/// Seconds damage waits after a mob's on the tank.
const THREAT_WAIT: f64 = 1.5;
/// A healer waiting on the tank heals it at once under this share of its health.
const TANK_DANGER_BELOW: f64 = 0.5;

impl Fight {
    /// Reads a fight bot's group settings.
    pub(super) fn role_config(&mut self, config: &Config) -> Result<(), ConfigError> {
        let read = |key: &str, allowed: &[&str]| -> Result<String, ConfigError> {
            let Some(v) = config.get(key) else {
                return Ok(String::new());
            };
            match v.as_str() {
                Some(s) if allowed.contains(&s) => Ok(s.to_string()),
                _ => Err(ConfigError(format!("{key} must be one of {allowed:?}"))),
            }
        };
        self.pick = read("pick", &["", "nearest", "attacker", "lowest", "focus"])?;
        self.role = read("role", &["", "tank", "healer", "damage"])?;
        self.cc = flag(config, "cc", false)?;
        self.heal_allies = number(config, "heal_allies_below", HEAL_ALLIES_BELOW)?;
        self.threat_wait = number(config, "threat_wait", THREAT_WAIT)?;
        self.heal_waits = flag(config, "heal_waits", false)?;
        self.tank_danger = number(config, "tank_danger_below", TANK_DANGER_BELOW)?;
        Ok(())
    }

    /// Picks what to fight next, by the bot's role and pick, among those it'll fight within
    /// notice, leaving the marked be while there's anything else.
    pub(super) fn choose(&mut self, s: &State, c: &Controls, now: f64) -> Option<Character> {
        let mut all: Vec<&Character> = Vec::new();
        let mut free: Vec<&Character> = Vec::new();
        for (id, o) in &s.others {
            if !self.fights(o) || distance(c.at, o.at) > self.notice {
                continue;
            }
            all.push(o);
            if !self.marked.contains(id) {
                free.push(o);
            }
        }
        if !free.is_empty() {
            all = free;
        }
        if all.is_empty() {
            return None;
        }
        let me = s.me.as_ref()?.id;
        let nearest = |list: &[&Character]| -> Option<Character> {
            list.iter()
                .min_by(|a, b| distance(c.at, a.at).total_cmp(&distance(c.at, b.at)))
                .map(|o| (*o).clone())
        };
        let on = |who: &dyn Fn(i64) -> bool| -> Vec<&Character> {
            all.iter()
                .copied()
                .filter(|o| who(s.aggro.get(&o.id).copied().unwrap_or(0)))
                .collect()
        };
        let focus = |all: &[&Character]| all.iter().max_by_key(|o| o.id).map(|o| (*o).clone());
        match self.role.as_str() {
            "healer" => return None,
            "tank" => {
                // Loose on someone else first, then what's on it, and only then a fresh pull.
                if let Some(loose) = nearest(&on(&|t| t != 0 && t != me)) {
                    return Some(loose);
                }
                if let Some(mine) = nearest(&on(&|t| t == me)) {
                    return Some(mine);
                }
            }
            "damage" if !self.tanks.is_empty() => {
                let tanks = self.tanks.clone();
                let mut held = on(&|t| tanks.contains(&t));
                held.sort_by_key(|o| std::cmp::Reverse(o.id));
                let keys: Vec<String> = held.iter().map(|o| format!("held {}", o.id)).collect();
                self.forget_others("held ", &keys);
                if self.pick == "focus" {
                    // Only the next in the set order, once the tank has held it long enough.
                    let next = focus(&all).map(|o| o.id);
                    held.retain(|o| Some(o.id) == next);
                }
                for o in held {
                    if self.noticed(&format!("held {}", o.id), true, now)
                        && now >= self.held_since(o.id, now) + self.threat_wait
                    {
                        return Some(o.clone());
                    }
                }
                return None;
            }
            _ => {}
        }
        match self.pick.as_str() {
            "focus" => return focus(&all),
            "attacker" => {
                if let Some(mine) = nearest(&on(&|t| t == me)) {
                    return Some(mine);
                }
            }
            "lowest" => {
                let share = |o: &Character| {
                    if o.max_health <= 0.0 {
                        1.0
                    } else {
                        o.health / o.max_health
                    }
                };
                return all
                    .iter()
                    .min_by(|a, b| share(a).total_cmp(&share(b)).then_with(|| b.id.cmp(&a.id)))
                    .map(|o| (*o).clone());
            }
            _ => {}
        }
        nearest(&all)
    }

    /// When the bot first saw a mob on a tank.
    fn held_since(&mut self, id: i64, now: f64) -> f64 {
        *self.held.entry(id).or_insert(now)
    }

    /// Whether everything the bot's to fight nearby has been on a tank for threat_wait, so a
    /// healer's heals won't pull it off: so with no tank, nothing to fight, or no heal_waits.
    fn tank_holds(&mut self, s: &State, c: &Controls, now: f64) -> bool {
        if !self.heal_waits || self.tanks.is_empty() {
            return true;
        }
        let near: Vec<i64> = s
            .others
            .values()
            .filter(|o| self.fights(o) && distance(c.at, o.at) <= self.notice)
            .map(|o| o.id)
            .collect();
        let mut holds = true;
        for id in near {
            let on = s.aggro.get(&id).copied().unwrap_or(0);
            if !self.tanks.contains(&on) {
                self.held.remove(&id);
                holds = false;
            } else if now < self.held_since(id, now) + self.threat_wait {
                holds = false;
            }
        }
        holds
    }

    /// Whether the bot should stop fighting its target: damage that the target's turned on,
    /// while there's a tank to take it back, or a tank whose target's on it while something's
    /// loose.
    pub(super) fn leaves(&mut self, s: &State, t: &Character) -> bool {
        let Some(me) = s.me.as_ref().map(|me| me.id) else {
            return false;
        };
        let on_me = s.aggro.get(&t.id) == Some(&me);
        match self.role.as_str() {
            "damage" if !self.tanks.is_empty() && on_me => {
                self.held.remove(&t.id);
                true
            }
            "tank" if on_me => s.aggro.iter().any(|(id, on)| {
                s.others.get(id).is_some_and(|o| self.fights(o))
                    && *on != 0
                    && *on != me
                    && !self.marked.contains(id)
            }),
            _ => false,
        }
    }

    /// Has a tank taunt its target off someone else, saying whether it did.
    pub(super) fn taunt(&mut self, s: &State, c: &mut Controls, t: &Character, d: f64, now: f64) -> bool {
        let Some(me) = s.me.as_ref().map(|me| me.id) else {
            return false;
        };
        let on = s.aggro.get(&t.id).copied().unwrap_or(0);
        if self.role != "tank" || on == me || on == 0 || !self.may_press(s, now) {
            return false;
        }
        let Some(class) = s.class.clone() else {
            return false;
        };
        let taunt = self
            .any_of(s, &class)
            .into_iter()
            .find(|a| taunts(a) && self.ready(s, a, now) && in_range(a, d, bodies(s, t)))
            .map(|a| a.id.clone());
        match taunt {
            Some(id) => {
                self.press(c, &id, t.id, now);
                true
            }
            None => false,
        }
    }

    /// Has a healer heal whoever's lowest, itself included, saying whether it's busy at it.
    pub(super) fn heal_allies(&mut self, s: &State, c: &mut Controls, now: f64) -> bool {
        let Some(me) = s.me.clone() else { return false };
        let mut below = self.heal_allies;
        if share(s, "mana") < SAVE_MANA_BELOW {
            below = below.min(SAVED_FOR);
        }
        let ratio = |o: &Character| o.health / o.max_health;
        let holds = self.tank_holds(s, c, now);
        let mut low: Option<&Character> = None;
        let mut hurt = Vec::new();
        for o in std::iter::once(&me).chain(allies(s)) {
            if o.dead || o.max_health <= 0.0 || ratio(o) >= below {
                continue;
            }
            if !holds && !(self.tanks.contains(&o.id) && ratio(o) < self.tank_danger) {
                continue;
            }
            hurt.push(format!("hurt {}", o.id));
            if low.is_none_or(|l| ratio(o) < ratio(l)) {
                low = Some(o);
            }
        }
        self.forget_others("hurt ", &hurt);
        let Some(low) = low.cloned() else {
            c.stop();
            return false;
        };
        if !self.noticed(&format!("hurt {}", low.id), true, now) {
            c.stop();
            return false;
        }
        let Some(class) = s.class.clone() else {
            return false;
        };
        let d = if low.id == me.id {
            0.0
        } else {
            distance(c.at, low.at)
        };
        let heal = self
            .any_of(s, &class)
            .into_iter()
            .find(|a| heals(a) && (a.target == "ally" || low.id == me.id) && self.ready(s, a, now))
            .map(|a| {
                (
                    a.id.clone(),
                    a.target.clone(),
                    in_range(a, d, bodies(s, &low)),
                    a.range.feet,
                )
            });
        let Some((id, target, reaches, feet)) = heal else {
            return false;
        };
        if !reaches {
            c.walk_to(low.at, (feet - 5.0).max(3.0));
            return true;
        }
        c.stop();
        c.face(low.at[0], low.at[2]);
        if self.may_press(s, now) {
            let on = if target == "self" || target == "none" {
                0
            } else {
                low.id
            };
            self.press(c, &id, on, now);
        }
        true
    }

    /// Keeps its crowd control on the marked mobs, saying whether it's busy at it.
    pub(super) fn control(&mut self, s: &State, c: &mut Controls, now: f64) -> bool {
        if !self.cc || self.marked.is_empty() {
            return false;
        }
        let Some(class) = s.class.clone() else {
            return false;
        };
        let Some(a) = self.cc_ability(s, &class) else {
            return false;
        };
        for id in self.marked.clone() {
            let Some(o) = s.others.get(&id) else { continue };
            if o.dead || o.untargetable || held(s, &class, id) {
                continue;
            }
            let d = distance(c.at, o.at);
            if !in_range(a, d, bodies(s, o)) {
                c.walk_to(o.at, (a.range.feet - 5.0).max(3.0));
                return true;
            }
            c.face(o.at[0], o.at[2]);
            if self.may_press(s, now) && self.ready(s, a, now) {
                c.stop();
                self.press(c, &a.id, id, now);
                return true;
            }
        }
        false
    }

    /// The first ability the bot knows that holds an enemy helpless.
    fn cc_ability<'c>(&mut self, s: &State, class: &'c Class) -> Option<&'c Ability> {
        self.any_of(s, class).into_iter().find(|a| {
            a.target == "enemy"
                && a.effects.iter().any(|e| {
                    e.r#type == "status"
                        && class
                            .status(&e.status)
                            .is_some_and(|def| helpless(&def.controls()))
                })
        })
    }
}

fn taunts(a: &Ability) -> bool {
    a.effects.iter().any(|e| e.r#type == "taunt")
}

/// The other players near, in id order.
fn allies(s: &State) -> impl Iterator<Item = &Character> {
    s.others.values().filter(|o| o.id > 0)
}

/// Whether a character holds one of the bot's class's statuses that takes it out of a fight, as
/// far as the bot's been told.
fn held(s: &State, class: &Class, id: i64) -> bool {
    s.lasting.get(&id).is_some_and(|on| {
        on.keys()
            .filter_map(|st| class.status(st))
            .any(|def| helpless(&def.controls()))
    })
}

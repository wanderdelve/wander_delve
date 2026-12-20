//! A fight bot given a rotation plays by it: each time it can press something, the rotation
//! picks, and what the rotation doesn't name it never uses, its upkeep and taunts included.
//! Config: "rotation" is a rotation's name, with "rotations" the class's rotations file to find
//! it in, for the bot's specialization; or the sim sets `Fight::rotation` itself.

use std::sync::Arc;

use serde_json::Value;
use wanderdelve_protocol::messages::Character;
use wanderdelve_rules::rotation::{self, Arg, Env, REFRESHABLE, Rotation};
use wanderdelve_rules::{Error, Result};

use super::controls::Controls;
use super::fight::{Fight, MELEE_FT, bodies, in_range};
use super::state::{Lasting, State, distance};
use super::strategies::{Config, ConfigError};

impl Fight {
    /// Reads a fight bot's rotation, if it has one.
    pub(super) fn rotation_config(&mut self, config: &Config) -> std::result::Result<(), ConfigError> {
        let Some(v) = config.get("rotation") else {
            return Ok(());
        };
        let Some(name) = v.as_str() else {
            return Err(ConfigError("rotation is a rotation's name".into()));
        };
        let path = config
            .get("rotations")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if path.is_empty() {
            return Err(ConfigError(
                "a rotation by name needs rotations, the class's rotations file".into(),
            ));
        }
        let file = rotation::read(path).map_err(|e| ConfigError(e.to_string()))?;
        (self.rotations, self.rotation_name) = (Some(file), name.to_string());
        Ok(())
    }

    /// The bot's rotation, found in its file for its specialization the first time it's wanted,
    /// or None for none.
    pub(super) fn rotation_of(&mut self, s: &State) -> Option<Arc<Rotation>> {
        if self.rotation.is_none()
            && s.built
            && let Some(file) = &self.rotations
        {
            let spec = &s.build.specialization;
            match file.named(spec, &self.rotation_name) {
                Some(r) => self.rotation = Some(Arc::new(r.clone())),
                None => {
                    self.rotation_err =
                        format!("the rotations file has no {spec} rotation {}", self.rotation_name);
                    self.rotations = None;
                }
            }
        }
        self.rotation.clone()
    }

    /// Presses what the bot's rotation picks on target, d feet off, saying whether it pressed
    /// anything.
    pub(super) fn by_rotation(
        &mut self,
        s: &State,
        c: &mut Controls,
        r: &Rotation,
        target: &Character,
        d: f64,
        now: f64,
    ) -> bool {
        let Some(class) = s.class.clone() else {
            return false;
        };
        let level = s.me.as_ref().map_or(1, |me| me.level.max(1));
        let env = FightEnv {
            s,
            f: self,
            at: c.at,
            target,
            now,
        };
        let picked = r.next(&env, |id| {
            class.ability(id).is_some_and(|a| {
                class.knows(a, level, &s.build)
                    && self.ready(s, a, now)
                    && (a.target != "enemy" || in_range(a, d, bodies(s, target)))
            })
        });
        match picked {
            Err(e) => {
                if self.rotation_err.is_empty() {
                    self.rotation_err = e.to_string();
                }
                false
            }
            Ok(id) if id.is_empty() => false,
            Ok(id) => {
                self.press(c, &id, target.id, now);
                true
            }
        }
    }

    /// Whether the bot's rotation would use an ability on target, d feet off, were every ability
    /// ready and paid for: whether it can fight target from where it is.
    pub(super) fn rotation_reaches(
        &self,
        s: &State,
        c: &Controls,
        r: &Rotation,
        target: &Character,
        d: f64,
        now: f64,
    ) -> Result<bool> {
        let Some(class) = s.class.clone() else {
            return Ok(false);
        };
        let level = s.me.as_ref().map_or(1, |me| me.level.max(1));
        let env = FightEnv {
            s,
            f: self,
            at: c.at,
            target,
            now,
        };
        let id = r.next(&env, |id| {
            class.ability(id).is_some_and(|a| {
                a.target == "enemy" && class.knows(a, level, &s.build) && in_range(a, d, bodies(s, target))
            })
        })?;
        Ok(!id.is_empty())
    }
}

/// Answers a rotation's conditions from what the bot knows, fighting target.
pub(super) struct FightEnv<'a> {
    pub s: &'a State,
    pub f: &'a Fight,
    pub at: [f64; 3],
    pub target: &'a Character,
    pub now: f64,
}

fn percent(c: Option<&Character>) -> f64 {
    match c {
        Some(c) if c.max_health > 0.0 => c.health / c.max_health * 100.0,
        _ => 0.0,
    }
}

fn yes(b: bool) -> f64 {
    if b { 1.0 } else { 0.0 }
}

impl Env for FightEnv<'_> {
    fn value(&self, n: &str) -> Result<f64> {
        let s = self.s;
        match n {
            "health" => return Ok(percent(s.me.as_ref())),
            "target.health" => return Ok(percent(Some(self.target))),
            "time" => return Ok(self.now - self.f.fight_since),
            "in_melee" => return Ok(yes(distance(self.at, self.target.at) <= MELEE_FT)),
            "gcd" => return Ok((s.gcd_until - self.now).max(0.0)),
            "casting" => return Ok(yes(self.now < s.cast_until)),
            _ => {}
        }
        let (key, field) = n.split_once('.').unwrap_or((n, ""));
        let most = s.max.get(key).copied().unwrap_or(0.0);
        let Some(have) = s.resources.get(key).copied().or((most != 0.0).then_some(0.0)) else {
            return Err(Error::new(format!("there's no {n}")));
        };
        match field {
            "" => Ok(have),
            "max" => Ok(most),
            "deficit" => Ok(most - have),
            "percent" if most <= 0.0 => Ok(0.0),
            "percent" => Ok(have / most * 100.0),
            _ => Err(Error::new(format!("there's no {n}"))),
        }
    }

    fn call(&self, n: &str, args: &[Arg]) -> Result<f64> {
        let [arg] = args else {
            return Err(Error::new(format!("{n} takes one argument")));
        };
        let s = self.s;
        let (on, what) = match n.strip_prefix("target.") {
            Some(rest) => (self.target.id, rest),
            None => (s.me.as_ref().map_or(0, |me| me.id), n),
        };
        if matches!(what, "has" | "stacks" | "remains" | "refreshable") {
            let l: Option<Lasting> = s.lasting.get(&on).and_then(|l| l.get(&arg.word)).copied();
            let left = match l {
                None => 0.0,
                Some(l) if l.until > 0.0 => (l.until - self.now).max(0.0),
                Some(_) => f64::INFINITY,
            };
            return Ok(match what {
                "has" => yes(l.is_some()),
                "stacks" => l.map_or(0.0, |l| l.stacks as f64),
                "remains" => left.min(1e9),
                _ => yes(l.is_none_or(|l| l.lasts > 0.0 && left < REFRESHABLE * l.lasts)),
            });
        }
        let class = s.class.as_deref();
        let a = class.and_then(|c| c.ability(&arg.word));
        if matches!(n, "ready" | "cooldown" | "charges" | "cast_time") && a.is_none() {
            return Err(Error::new(format!("the class has no ability {}", arg.word)));
        }
        let cooldown = || a.and_then(|a| s.cooldowns.get(&a.id)).copied().unwrap_or(0.0);
        match n {
            // The server doesn't say how many charges are left, only when one's ready.
            "ready" | "charges" => Ok(yes(self.now >= cooldown())),
            "cooldown" => Ok((cooldown() - self.now).max(0.0)),
            "cast_time" => Ok(a.map_or(0.0, |a| a.channel.as_ref().map_or(a.cast_time, |ch| ch.duration))),
            "enemies" => Ok(s
                .others
                .values()
                .filter(|o| self.f.fights(o) && distance(o.at, self.target.at) <= arg.number)
                .count() as f64),
            _ => Err(Error::new(format!("there's no call {n}"))),
        }
    }
}

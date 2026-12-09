//! How the fight bot plays like a person: it presses its next ability early, inside the server's
//! queue window, as players chain abilities; it takes a moment to react to anything new; and, as
//! sloppily as it's told, it misses presses, presses late, stands a little off and starts below
//! full. It also looks after itself, as switches: heals, potions, defensive abilities, fleeing a
//! fight it's losing, and resting between fights.

use wanderdelve_rules::combat::Pcg;

use super::controls::Controls;
use super::fight::{Fight, REFUSED_FOR, heals};
use super::state::{State, distance};
use super::strategies::{Config, ConfigError, flag, number};

/// How early the bot presses its next ability, inside the server's 400 ms queue window, with
/// room for the tick.
const QUEUE_LEAD: f64 = 0.35;
/// How long before its next ability's ready a key-spamming bot starts pressing it.
const SPAM_LEAD: f64 = 1.0;
/// How far a fleeing bot runs from what it's fleeing, past any leash, and how far behind a
/// target going the other way has to be for it to have got away.
const FLEE_FT: f64 = 400.0;
const FLED_FT: f64 = 60.0;
/// The share of health and mana a resting bot waits for.
const RESTED: f64 = 0.98;
/// How long the bot leaves an item whose use failed, as one it's too low a level for.
const ITEM_FAILS_FOR: f64 = 30.0;

/// How far a bot plays from perfect.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sloppiness {
    pub name: &'static str,
    /// The seconds it takes to react to something new, give or take jitter.
    pub reaction: f64,
    pub jitter: f64,
    /// The chance it misses a press, trying again a reaction later.
    pub miss: f64,
    /// The chance it presses its next ability late, after the queue window, by up to two
    /// reactions.
    pub late: f64,
    /// How many feet off where it means to stand it may stand.
    pub position: f64,
    /// The least share of health and resources it starts a fight with (sims apply it).
    pub start: f64,
}

/// The presets, from perfect play to casual.
pub const SLOPPINESSES: &[Sloppiness] = &[
    Sloppiness {
        name: "perfect",
        reaction: 0.0,
        jitter: 0.0,
        miss: 0.0,
        late: 0.0,
        position: 0.0,
        start: 1.0,
    },
    Sloppiness {
        name: "good",
        reaction: 0.25,
        jitter: 0.1,
        miss: 0.02,
        late: 0.1,
        position: 2.0,
        start: 1.0,
    },
    Sloppiness {
        name: "casual",
        reaction: 0.6,
        jitter: 0.25,
        miss: 0.08,
        late: 0.3,
        position: 5.0,
        start: 0.7,
    },
];

impl Sloppiness {
    pub fn named(name: &str) -> Option<Sloppiness> {
        SLOPPINESSES.iter().find(|s| s.name == name).cloned()
    }
}

impl Fight {
    /// Reads the fight bot's upkeep and sloppiness from its config.
    pub(super) fn upkeep_config(&mut self, config: &Config) -> Result<(), ConfigError> {
        self.queue = flag(config, "queue", true)?;
        self.spam = number(config, "spam", 0.0)?;
        let shares: [(&str, &mut f64); 5] = [
            ("defensive_below", &mut self.defensive_below),
            ("flee_below", &mut self.flee_below),
            ("mana_potion_below", &mut self.mana_potion_below),
            ("potion_below", &mut self.potion_below),
            ("rest_below", &mut self.rest_below),
        ];
        for (key, to) in shares {
            *to = number(config, key, 0.0)?;
            if *to > 1.0 {
                return Err(ConfigError(format!("{key} must be a share, 0 to 1")));
            }
        }
        let named: [(&str, &mut String); 4] = [
            ("drink", &mut self.drink),
            ("food", &mut self.food),
            ("mana_potion", &mut self.mana_potion),
            ("potion", &mut self.potion),
        ];
        for (key, to) in named {
            if let Some(v) = config.get(key) {
                *to = v
                    .as_str()
                    .ok_or_else(|| ConfigError(format!("{key} must be an item id")))?
                    .to_string();
            }
        }
        if let Some(v) = config.get("sloppiness") {
            self.sloppy = v
                .as_str()
                .and_then(Sloppiness::named)
                .ok_or_else(|| ConfigError("sloppiness must be perfect, good or casual".into()))?;
        }
        let seed = number(config, "seed", 1.0)? as u64;
        self.dice = Pcg::new(seed, seed ^ 0xa0761d6478bd642f);
        Ok(())
    }

    /// How long the bot takes to react this time.
    pub(super) fn reaction(&mut self) -> f64 {
        let s = &self.sloppy;
        if s.reaction == 0.0 {
            return 0.0;
        }
        let (reaction, jitter) = (s.reaction, s.jitter);
        (reaction + (self.dice.float64() * 2.0 - 1.0) * jitter).max(0.0)
    }

    /// Whether something's been so for as long as the bot takes to react to it; while it isn't
    /// so, the bot forgets it.
    pub(super) fn noticed(&mut self, key: &str, so: bool, now: f64) -> bool {
        if !so {
            self.seen.remove(key);
            return false;
        }
        let at = match self.seen.get(key) {
            Some(at) => *at,
            None => {
                let at = now + self.reaction();
                self.seen.insert(key.to_string(), at);
                at
            }
        };
        now >= at
    }

    /// Forgets what the bot noticed under a prefix but the keys given, which are still so.
    pub(super) fn forget_others(&mut self, prefix: &str, keep: &[String]) {
        self.seen
            .retain(|key, _| !key.starts_with(prefix) || keep.contains(key));
    }

    /// How early the bot presses its next ability.
    pub(super) fn lead(&self) -> f64 {
        if self.spam > 0.0 {
            SPAM_LEAD
        } else if self.queue {
            QUEUE_LEAD
        } else {
            0.0
        }
    }

    /// Whether the bot would press something now: its global cooldown and cast end within its
    /// lead (later, when it's pressing late this time), and it isn't waiting on an answer.
    pub(super) fn may_press(&mut self, s: &State, now: f64) -> bool {
        if now < self.wait_till {
            return false;
        }
        let busy = s.gcd_until.max(s.cast_until);
        if self.late_for != busy {
            (self.late_for, self.late) = (busy, 0.0);
            if self.sloppy.late > 0.0 && self.dice.float64() < self.sloppy.late {
                self.late = self.lead() + self.dice.float64() * 2.0 * self.sloppy.reaction;
            }
        }
        now >= busy - self.lead() + self.late
    }

    /// Looks after the bot in a fight, saying whether it did something: a potion, a heal or a
    /// defensive ability, when its health or mana is low.
    pub(super) fn upkeep(&mut self, s: &State, c: &mut Controls, now: f64) -> bool {
        self.check_item(s, now);
        let Some(me) = &s.me else { return false };
        if me.max_health == 0.0 {
            return false;
        }
        let health = me.health / me.max_health;
        let me_id = me.id;
        if !self.potion.is_empty()
            && self.noticed("potion", health < self.potion_below, now)
            && self.item_ready(s, &self.potion.clone(), now)
            && now >= self.wait_till
        {
            self.use_item(c, &self.potion.clone(), now);
            return true;
        }
        let mana = share(s, "mana");
        if !self.mana_potion.is_empty()
            && self.noticed("mana potion", mana < self.mana_potion_below, now)
            && self.item_ready(s, &self.mana_potion.clone(), now)
            && now >= self.wait_till
        {
            self.use_item(c, &self.mana_potion.clone(), now);
            return true;
        }
        if !self.may_press(s, now) {
            return false;
        }
        let Some(class) = s.class.clone() else {
            return false;
        };
        if self.noticed("defensive", health < self.defensive_below, now) {
            let defense = self
                .any_of(s, &class)
                .into_iter()
                .find(|a| {
                    a.tags.iter().any(|t| t == "defensive")
                        && (a.target == "self" || a.target == "none")
                        && self.ready(s, a, now)
                })
                .map(|a| a.id.clone());
            if let Some(id) = defense {
                self.press(c, &id, 0, now);
                return true;
            }
        }
        if self.noticed("heal", health < self.heal_below, now) {
            let heal = self
                .any_of(s, &class)
                .into_iter()
                .find(|a| heals(a) && self.ready(s, a, now))
                .map(|a| (a.id.clone(), a.target == "self" || a.target == "none"));
            if let Some((id, on_self)) = heal {
                c.stop();
                self.press(c, &id, if on_self { 0 } else { me_id }, now);
                return true;
            }
        }
        false
    }

    /// Uses an item, keeping which, to see whether it fails.
    pub(super) fn use_item(&mut self, c: &mut Controls, item: &str, now: f64) {
        self.press(c, &format!("item:{item}"), 0, now);
        (self.used_item, self.used_item_at) = (item.to_string(), now);
    }

    /// Leaves an item a while when the server's said its use failed.
    fn check_item(&mut self, s: &State, now: f64) {
        if self.used_item.is_empty() || s.failed < self.used_item_at {
            if now - self.used_item_at > 1.0 {
                self.used_item.clear();
            }
            return;
        }
        let item = std::mem::take(&mut self.used_item);
        self.failing.insert(item, now + ITEM_FAILS_FOR);
    }

    /// Whether an item's use is off cooldown and hasn't just been refused or failed.
    fn item_ready(&self, s: &State, item: &str, now: f64) -> bool {
        if now < self.failing.get(item).copied().unwrap_or(0.0) {
            return false;
        }
        let id = format!("item:{item}");
        if now < s.cooldowns.get(&id).copied().unwrap_or(0.0) {
            return false;
        }
        s.refused.get(&id).is_none_or(|at| now - at >= REFUSED_FOR)
    }

    /// Runs from the target of a fight the bot's losing, past where it'll give up, saying
    /// whether it's on its way.
    pub(super) fn fleeing(&mut self, s: &State, c: &mut Controls, now: f64) -> bool {
        let from = if self.flee_from != 0 {
            let t = s.others.get(&self.flee_from);
            // It's got away once the target's gone, or well behind and going the other way, as
            // one that's given up and gone home is.
            let gap = t.map_or(0.0, |t| distance(c.at, t.at));
            if now - self.gap_at >= 0.5 {
                (self.gap_was, self.gap, self.gap_at) = (self.gap, gap, now);
            }
            match t {
                Some(t)
                    if !t.dead && !t.untargetable && !(gap > FLED_FT && self.gap > self.gap_was + 1.0) =>
                {
                    t.at
                }
                _ => {
                    (self.flee_from, self.current) = (0, 0);
                    self.fled += 1;
                    c.stop();
                    return false;
                }
            }
        } else {
            let Some(me) = &s.me else { return false };
            let t = s.others.get(&self.current);
            let losing = t.is_some_and(|t| {
                !t.dead
                    && me.max_health > 0.0
                    && t.max_health > 0.0
                    && me.health / me.max_health < self.flee_below
                    && me.health / me.max_health < t.health / t.max_health
            });
            if !self.noticed("flee", losing, now) {
                return false;
            }
            let Some(t) = t else { return false };
            (self.flee_from, self.gap, self.gap_was, self.gap_at) = (t.id, 0.0, 0.0, now);
            c.attack(0);
            t.at
        };
        let (mut dx, mut dz) = (c.at[0] - from[0], c.at[2] - from[2]);
        let n = dx.hypot(dz);
        if n > 0.0 {
            (dx, dz) = (dx / n, dz / n);
        } else {
            (dx, dz) = (0.0, -1.0);
        }
        c.move_toward(c.at[0] + dx * FLEE_FT, c.at[2] + dz * FLEE_FT, 1.0, None);
        true
    }

    /// Has the bot eat, drink and wait out of a fight till it's near full again, before it picks
    /// another, saying whether it is.
    pub(super) fn resting(&mut self, s: &State, c: &mut Controls, now: f64) -> bool {
        let Some(me) = &s.me else { return false };
        if self.rest_below <= 0.0 || me.max_health == 0.0 || self.hunted(s) {
            self.rest = false;
            return false;
        }
        let (health, mana) = (me.health / me.max_health, share(s, "mana"));
        if !self.rest && (health < self.rest_below || mana < self.rest_below) {
            self.rest = true;
            (self.ate, self.drank) = (false, false);
            self.rest_since = now;
        }
        if !self.rest {
            return false;
        }
        if health >= RESTED && mana >= RESTED {
            self.rest = false;
            self.rested += now - self.rest_since;
            return false;
        }
        c.stop();
        if now < self.wait_till {
            return true;
        }
        if !self.food.is_empty() && !self.ate && health < RESTED {
            self.ate = true;
            self.use_item(c, &self.food.clone(), now);
        } else if !self.drink.is_empty() && !self.drank && mana < RESTED {
            self.drank = true;
            self.use_item(c, &self.drink.clone(), now);
        }
        true
    }

    /// Whether the bot's resting between fights.
    pub fn is_resting(&self) -> bool {
        self.rest
    }

    /// Whether the bot, having fled, is still too low to pick another fight: under twice where
    /// it flees.
    pub(super) fn recovering(&self, s: &State) -> bool {
        let Some(me) = &s.me else { return false };
        self.fled > 0 && me.max_health > 0.0 && me.health / me.max_health < 2.0 * self.flee_below
    }

    /// Whether a mob near is fighting the bot.
    pub(super) fn hunted(&self, s: &State) -> bool {
        let Some(me) = &s.me else { return false };
        s.aggro
            .iter()
            .any(|(id, on)| *on == me.id && s.others.get(id).is_some_and(|o| !o.dead && !o.untargetable))
    }

    /// How far off its spot the bot stands this time, by its sloppiness.
    pub(super) fn offset(&mut self) -> f64 {
        if self.sloppy.position == 0.0 {
            return 0.0;
        }
        (self.dice.float64() * 2.0 - 1.0) * self.sloppy.position
    }
}

/// How much of a resource the bot has, of its most, or 1 without it.
pub(super) fn share(s: &State, resource: &str) -> f64 {
    let most = s.max.get(resource).copied().unwrap_or(0.0);
    if most <= 0.0 {
        return 1.0;
    }
    s.resources.get(resource).copied().unwrap_or(0.0) / most
}

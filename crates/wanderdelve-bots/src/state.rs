//! What the bot knows: itself, from the server's welcome, and the characters near it, as the
//! server reports them. Positions are continent feet [x, y, z]. Times are the bot's clock, in
//! seconds; `now` is when the message being applied came in.

use std::collections::BTreeMap;
use std::sync::Arc;

use wanderdelve_protocol::messages::{Character, ServerMessage};
use wanderdelve_rules::combat::{Build, Class};

/// What the server's refusal says when the bot can't see what it's used on, as combat has it.
const CANT_SEE: &str = "can't see";

#[derive(Default)]
pub struct State {
    pub me: Option<Character>,
    pub others: BTreeMap<i64, Character>,
    pub now: f64,
    /// The bot's class, from the world's files, or None without one.
    pub class: Option<Arc<Class>>,
    /// What the bot's build is, once the server has said.
    pub build: Build,
    pub built: bool,
    /// When each ability's ready, and when the server last refused it.
    pub cooldowns: BTreeMap<String, f64>,
    pub refused: BTreeMap<String, f64>,
    /// When the server last refused something because the bot couldn't see its target.
    pub unseen: Option<f64>,
    pub gcd_until: f64,
    pub cast_until: f64,
    /// Who the server has it auto-attacking.
    pub attacking: i64,
    /// Its resources and the most of each, empty till the server says.
    pub resources: BTreeMap<String, f64>,
    pub max: BTreeMap<String, f64>,
    /// How many times the server has moved the bot.
    pub moved: usize,
    /// The statuses on each character near, by id, from what the server says goes on and comes
    /// off, with how long each has left and how many stacks it has, as of when it last went on.
    pub lasting: BTreeMap<i64, BTreeMap<String, Lasting>>,
    /// Who each mob near is fighting, by its id, as the server last said.
    pub aggro: BTreeMap<i64, i64>,
    /// When the server last told the bot something it tried failed, in its log.
    pub failed: f64,
    /// The effect areas on the ground, by id, each with when it was heard of.
    pub areas: BTreeMap<i64, (wanderdelve_protocol::messages::EffectAreaFromServer, f64)>,
}

/// A status on a character: when it ends (0 for never, till it's taken off), how long it was put
/// on for, and its stacks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lasting {
    pub until: f64,
    pub lasts: f64,
    pub stacks: i64,
}

impl State {
    pub fn entered(&self) -> bool {
        self.me.is_some()
    }

    pub fn apply(&mut self, m: &ServerMessage) {
        use ServerMessage as M;
        match m {
            M::Welcome(w) => {
                self.seen(&w.you);
                self.me = Some(w.you.clone());
            }
            M::Snapshot(s) => {
                for c in &s.characters {
                    self.seen(c);
                    self.others.insert(c.id, c.clone());
                }
            }
            M::Appear(a) => {
                self.seen(&a.character);
                self.others.insert(a.character.id, a.character.clone());
            }
            M::Vanish(v) => self.forget(v.id, true),
            M::Aggro(a) => {
                self.aggro.insert(a.id, a.target);
            }
            M::Log(l) => {
                if l.kind == "error" {
                    self.failed = self.now;
                }
            }
            M::StatusOn(s) => {
                let l = Lasting {
                    stacks: s.stacks.max(1),
                    lasts: s.lasts,
                    until: if s.lasts > 0.0 { self.now + s.lasts } else { 0.0 },
                };
                self.lasting.entry(s.id).or_default().insert(s.status.clone(), l);
            }
            M::StatusGone(s) => {
                if let Some(on) = self.lasting.get_mut(&s.id) {
                    on.remove(&s.status);
                }
            }
            M::Moved(mv) => {
                if let Some(c) = self.others.get_mut(&mv.id) {
                    (c.at, c.yaw, c.r#move) = (mv.at, mv.yaw, mv.r#move.clone());
                }
            }
            M::Forced(f) => {
                // An effect moved someone, already there.
                if let Some(c) = self.unit_mut(f.id) {
                    (c.at, c.yaw) = (f.at, f.yaw);
                }
            }
            M::Teleport(t) => {
                if let Some(me) = &mut self.me {
                    (me.continent, me.at, me.yaw) = (t.continent.clone(), t.at, t.yaw);
                }
                (self.cast_until, self.attacking) = (0.0, 0);
                self.moved += 1;
            }
            M::Died(d) => {
                if let Some(c) = self.others.get_mut(&d.id) {
                    (c.dead, c.health) = (true, 0.0);
                }
                self.forget(d.id, false);
            }
            M::Hit(h) => self.set_health(h.on, h.health, h.max_health),
            M::Health(h) => self.set_health(h.id, h.health, h.max_health),
            M::Level(l) => {
                if let Some(c) = self.unit_mut(l.id) {
                    c.level = l.level;
                }
            }
            M::Targetable(t) => {
                if let Some(c) = self.others.get_mut(&t.id) {
                    c.untargetable = !t.targetable;
                }
            }
            M::Used(u) => {
                if self.is_me(u.id) {
                    self.gcd_until = self.now + u.gcd;
                    self.cast_until = self.now + u.cast_time;
                    if let Some(ch) = &u.channel {
                        self.cast_until = self.now + ch.duration;
                    }
                }
            }
            M::Stopped(s) => {
                if self.is_me(s.id) {
                    self.cast_until = 0.0;
                }
            }
            M::Cooldown(c) => {
                self.cooldowns.insert(c.ability.clone(), self.now + c.seconds);
            }
            M::Refused(r) => {
                self.refused.insert(r.ability.clone(), self.now);
                if r.why.to_lowercase().contains(CANT_SEE) {
                    self.unseen = Some(self.now);
                }
            }
            M::Attacking(a) => self.attacking = a.target,
            M::Resources(r) => {
                (self.resources, self.max) = (r.resources.clone(), r.max.clone());
            }
            M::EffectArea(a) => {
                self.areas.insert(a.id, (a.clone(), self.now));
            }
            M::EffectAreaGone(a) => {
                self.areas.remove(&a.id);
            }
            M::Build(b) => {
                self.build = Build {
                    specialization: b.specialization.clone(),
                    talents: b.talents.clone(),
                };
                self.built = true;
            }
            _ => {}
        }
    }

    /// The areas on the ground that harm the bot, landed or still warning, as they are now: a
    /// mob's that affects its enemies, or a player's that affects its allies and says it harms.
    pub fn harmful_areas(&self) -> Vec<wanderdelve_nav::cover::Cover> {
        let me = self.me.as_ref().map_or(0, |m| m.id);
        self.areas
            .values()
            .filter(|(a, heard)| a.lasts <= 0.0 || self.now < heard + a.lasts)
            .filter(|(a, _)| {
                a.harmful
                    && ((a.from < 0 && a.affects == "enemies")
                        || (a.from > 0 && a.from != me && a.affects == "allies"))
            })
            .map(|(a, _)| {
                let center = match a.follows {
                    0 => a.at,
                    id => self.unit(id).map_or(a.at, |c| c.at),
                };
                let form = match a.form.as_str() {
                    "" if a.line => wanderdelve_nav::cover::Form::Line,
                    name => wanderdelve_nav::cover::Form::named(name),
                };
                wanderdelve_nav::cover::Cover {
                    form,
                    center,
                    radius: a.radius,
                    width: a.width,
                    dir: a.dir,
                    height: a.height,
                    cone: a.cone,
                }
            })
            .collect()
    }

    /// Whether a status is on a character.
    pub fn has(&self, id: i64, status: &str) -> bool {
        self.lasting.get(&id).is_some_and(|on| on.contains_key(status))
    }

    /// The bot or a character near it by id.
    pub fn unit(&self, id: i64) -> Option<&Character> {
        match &self.me {
            Some(me) if me.id == id => Some(me),
            _ => self.others.get(&id),
        }
    }

    pub fn unit_mut(&mut self, id: i64) -> Option<&mut Character> {
        match &mut self.me {
            Some(me) if me.id == id => Some(me),
            _ => self.others.get_mut(&id),
        }
    }

    /// A character's name, "the bot" for itself, or "someone" when the bot doesn't know them.
    pub fn name_of(&self, id: i64) -> String {
        if self.is_me(id) {
            return "the bot".into();
        }
        self.others
            .get(&id)
            .map_or_else(|| "someone".into(), |c| c.name.clone())
    }

    /// A character near the bot by name, ignoring case.
    pub fn named(&self, name: &str) -> Option<&Character> {
        self.others.values().find(|c| c.name.eq_ignore_ascii_case(name))
    }

    pub fn is_me(&self, id: i64) -> bool {
        self.me.as_ref().is_some_and(|me| me.id == id)
    }

    /// Learns the statuses a character holds as it comes into view, the ones it held from before
    /// as well as since.
    fn seen(&mut self, c: &Character) {
        let now = self.now;
        let on = self.lasting.entry(c.id).or_default();
        for s in &c.statuses {
            let until = if s.lasts > 0.0 { now + s.lasts } else { 0.0 };
            on.insert(
                s.status.clone(),
                Lasting {
                    stacks: s.stacks.max(1),
                    lasts: s.lasts,
                    until,
                },
            );
        }
    }

    fn set_health(&mut self, id: i64, health: f64, most: f64) {
        if let Some(c) = self.unit_mut(id) {
            (c.health, c.max_health) = (health, most);
        }
    }

    /// Forgets what the bot knew of a character's statuses and fight, and the character too when
    /// it's gone.
    fn forget(&mut self, id: i64, gone: bool) {
        if gone {
            self.others.remove(&id);
        }
        self.lasting.remove(&id);
        self.aggro.remove(&id);
    }
}

/// How far apart two places are across the ground, in feet.
pub fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

//! Fight fights mobs: the nearest one alive within notice feet, or the one named target. It runs
//! to its range, faces the mob, auto-attacks, and uses its abilities on it as they're ready, in
//! the order given or else the order its class lists them, and heals itself below heal_below of
//! its health. When the mob dies it picks the next. Given start_at, it first runs straight to
//! those continent feet [x, z], fighting nothing on the way, and does again each time the server
//! moves it, as when it dies; stopped short by what's in its way, it starts from there. Config:
//! {"target": "<name>", "notice_feet": 100, "abilities": ["<id>", ...], "heal_below": 0.4,
//! "range_feet": <feet to stand at>, "dummies": false, "start_at": [x, z]}. Training dummies are
//! left alone unless dummies is true or one is named. With "kite": true, a ranged bot backs off a
//! target that's come in close while it's held or slowed.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::Value;
use wanderdelve_nav::cover::Form;
use wanderdelve_protocol::messages::Character;
use wanderdelve_rules::combat::{Ability, Class, PLAYER_REACH, Pcg, holds_still};
use wanderdelve_rules::rotation::{File, Rotation};

use super::controls::Controls;
use super::state::{State, distance};
use super::strategies::{Config, ConfigError, Strategy, flag, number, start_at};
use super::upkeep::Sloppiness;

/// Melee reach, as the server has it.
pub(crate) const MELEE_FT: f64 = 15.0;
/// How close the bot stands to fight in melee, leaving room for the target to move.
const MELEE_STAND: f64 = 8.0;

/// How far the bot's body reaches each side of it, for the areas it keeps out of, and how far past
/// one's edge it steps to be clear of it, in feet.
const BOT_BODY_FT: f64 = super::controls::BODY_FT;
const CLEAR_FT: f64 = 2.0;
/// How long the bot waits for the server's answer before using anything else.
const WAIT_AFTER_USE: f64 = 0.4;
/// How long the bot leaves an ability the server refused.
pub(crate) const REFUSED_FOR: f64 = 1.0;
/// How long the bot waits for the server to say it's auto-attacking before asking again.
const ASK_AGAIN: f64 = 2.0;

pub struct Fight {
    pub target: String,
    pub notice: f64,
    pub abilities: Vec<String>,
    pub heal_below: f64,
    /// How far off it stands, or 0 to go by its class.
    pub range: f64,
    pub dummies: bool,
    /// Keeps out of a cave's lava as well as harmful areas, and uses its moves to get out (harm.rs).
    pub keep_off_harm: bool,
    pub start_at: Option<[f64; 2]>,
    /// Has a ranged bot back off a target that's come in close while it's held or slowed, so it
    /// can't keep up, and fight it from range again.
    pub kite: bool,
    /// Has it press its next ability inside the server's queue window (upkeep.rs); spam has it
    /// press it over and over, this many times a second, while it waits.
    pub queue: bool,
    pub spam: f64,
    /// How far from perfect it plays.
    pub sloppy: Sloppiness,
    /// Below these shares of health (or mana), it drinks potion (or mana_potion), uses a
    /// defensive ability, flees a fight it's losing, and rests between fights, eating food and
    /// drinking drink. 0 is never. Items are by id.
    pub potion_below: f64,
    pub mana_potion_below: f64,
    pub defensive_below: f64,
    pub flee_below: f64,
    pub rest_below: f64,
    pub potion: String,
    pub mana_potion: String,
    pub food: String,
    pub drink: String,
    /// How it plays in a group (roles.rs). tanks are the ids of the group's tanks, and marked
    /// those of the mobs for crowd control, as the sim says.
    pub pick: String,
    pub role: String,
    pub heal_allies: f64,
    pub threat_wait: f64,
    /// Whether a healer waits for its tank to hold what's to be fought before it heals.
    pub heal_waits: bool,
    /// A healer waiting on its tank heals the tank at once under this share of its health.
    pub tank_danger: f64,
    pub cc: bool,
    pub tanks: Vec<i64>,
    pub marked: Vec<i64>,
    /// The only characters it may fight, by id, when it's told: none at all for an empty list.
    pub only: Option<Vec<i64>>,
    /// Whether the bot's group is resting, so it won't pull without them, as the sim says.
    pub waiting: bool,
    /// How many fights it's fled, and the seconds it's spent resting.
    pub fled: usize,
    pub rested: f64,
    /// What it plays by (rotations.rs), or None to use what it knows in order; rotation_err is
    /// the first thing that went wrong with it, as a condition it couldn't answer.
    pub rotation: Option<Arc<Rotation>>,
    pub rotation_err: String,
    pub(super) rotations: Option<File>,
    pub(super) rotation_name: String,
    /// When its current fight began, for a rotation's time.
    pub(super) fight_since: f64,
    fighting: bool,
    pub(super) held: BTreeMap<i64, f64>,
    pub(super) dice: Pcg,
    /// When the bot will have reacted to each thing it's noticed.
    pub(super) seen: BTreeMap<String, f64>,
    /// How late it presses its next ability this time, and the end of the global cooldown or
    /// cast that's for.
    pub(super) late: f64,
    pub(super) late_for: f64,
    /// How far off its spot it stands at the current target.
    off: f64,
    pub(super) flee_from: i64,
    /// How far behind what it's fleeing is, as of gap_at, and half a second before.
    pub(super) gap: f64,
    pub(super) gap_was: f64,
    pub(super) gap_at: f64,
    pub(super) rest: bool,
    pub(super) rest_since: f64,
    pub(super) ate: bool,
    pub(super) drank: bool,
    /// The item it last used, and when, till it sees whether that failed; failing is when it'll
    /// try each that did again.
    pub(super) used_item: String,
    pub(super) used_item_at: f64,
    pub(super) failing: BTreeMap<String, f64>,
    pub(super) arrived: bool,
    going: bool,
    /// The state's moved when it set off.
    moves: usize,
    pub(super) current: i64,
    pub(super) wait_till: f64,
    asked_at: f64,
    asked: i64,
}

impl Fight {
    pub fn new(config: &Config) -> Result<Fight, ConfigError> {
        let heal_below = number(config, "heal_below", 0.4)?;
        if heal_below > 1.0 {
            return Err(ConfigError("heal_below must be a share of health, 0 to 1".into()));
        }
        let mut f = Fight {
            target: config
                .get("target")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            notice: number(config, "notice_feet", 100.0)?,
            range: number(config, "range_feet", 0.0)?,
            heal_below,
            kite: flag(config, "kite", false)?,
            dummies: flag(config, "dummies", false)?,
            keep_off_harm: flag(config, "keep_off_harm", false)?,
            start_at: start_at(config)?,
            abilities: Vec::new(),
            queue: true,
            spam: 0.0,
            sloppy: Sloppiness::named("perfect").expect("perfect play"),
            potion_below: 0.0,
            mana_potion_below: 0.0,
            defensive_below: 0.0,
            flee_below: 0.0,
            rest_below: 0.0,
            potion: String::new(),
            mana_potion: String::new(),
            food: String::new(),
            drink: String::new(),
            pick: String::new(),
            role: String::new(),
            heal_allies: 0.0,
            threat_wait: 0.0,
            heal_waits: false,
            tank_danger: 0.0,
            cc: false,
            tanks: Vec::new(),
            marked: Vec::new(),
            only: None,
            waiting: false,
            fled: 0,
            rested: 0.0,
            rotation: None,
            rotation_err: String::new(),
            rotations: None,
            rotation_name: String::new(),
            fight_since: 0.0,
            fighting: false,
            held: BTreeMap::new(),
            dice: Pcg::new(1, 1),
            seen: BTreeMap::new(),
            late: 0.0,
            late_for: 0.0,
            off: 0.0,
            flee_from: 0,
            gap: 0.0,
            gap_was: 0.0,
            gap_at: 0.0,
            rest: false,
            rest_since: 0.0,
            ate: false,
            drank: false,
            used_item: String::new(),
            used_item_at: 0.0,
            failing: BTreeMap::new(),
            arrived: false,
            going: false,
            moves: 0,
            current: 0,
            wait_till: 0.0,
            asked_at: 0.0,
            asked: 0,
        };
        f.upkeep_config(config)?;
        f.role_config(config)?;
        f.rotation_config(config)?;
        if let Some(v) = config.get("abilities") {
            let list: Option<Vec<String>> = v.as_array().and_then(|a| {
                a.iter()
                    .map(|id| id.as_str().filter(|s| !s.trim().is_empty()).map(str::to_string))
                    .collect()
            });
            f.abilities =
                list.ok_or_else(|| ConfigError("abilities must be a list of ability ids".into()))?;
        }
        Ok(f)
    }
}

impl Fight {
    /// Whether it has a mob to fight now.
    /// Steps out of an area on the ground that harms it, or will when it lands, straight out from
    /// its middle or across its axis to clear of its edge, and says whether it is. One keeping
    /// off harm steps out of lava too, using a move of its own on the way, and has its controls
    /// keep it out of both.
    pub(crate) fn dodging(&mut self, s: &State, c: &mut Controls, now: f64) -> bool {
        let at = c.at;
        if self.keep_off_harm {
            c.keep_off = s.harmful_areas();
            c.keep_off_lava = true;
        }
        let Some(area) = s.harmful_areas().into_iter().find(|a| a.holds(at, BOT_BODY_FT)) else {
            let Some((dir, far)) = self.keep_off_harm.then(|| super::harm::out_of_lava(c)).flatten() else {
                return false;
            };
            self.escape(s, c, dir, now);
            let far = far + CLEAR_FT;
            c.move_toward(at[0] + dir[0] * far, at[2] + dir[1] * far, 0.5, None);
            return true;
        };
        let (mut dx, mut dz) = (at[0] - area.center[0], at[2] - area.center[2]);
        let mut out = area.radius;
        if matches!(area.form, Form::Line | Form::Tube) {
            let across = dx * area.dir[1] - dz * area.dir[0];
            let side = if across < 0.0 { -1.0 } else { 1.0 };
            (dx, dz) = (area.dir[1] * side, -area.dir[0] * side);
            out = area.width / 2.0 - across.abs();
        } else {
            let n = dx.hypot(dz);
            (dx, dz) = if n > 1e-6 { (dx / n, dz / n) } else { (0.0, -1.0) };
            out -= n;
        }
        let far = out.max(0.0) + BOT_BODY_FT + CLEAR_FT;
        if self.keep_off_harm {
            self.escape(s, c, [dx, dz], now);
        }
        c.move_toward(at[0] + dx * far, at[2] + dz * far, 0.5, None);
        c.face(at[0] + dx * far, at[2] + dz * far);
        true
    }

    pub fn is_fighting(&self) -> bool {
        self.fighting
    }
}

impl Strategy for Fight {
    fn tick(&mut self, s: &mut State, c: &mut Controls, now: f64) {
        if s.me.is_none() || self.starting(s, c) || self.fleeing(s, c, now) || self.dodging(s, c, now) {
            return;
        }
        // One given a rotation does nothing till it has it, rather than what it'd do without.
        if self.rotations.is_some() && self.rotation_of(s).is_none() {
            return;
        }
        if self.role == "healer" && (self.upkeep(s, c, now) || self.heal_allies(s, c, now)) {
            return;
        }
        if self.control(s, c, now) {
            return;
        }
        let target = self.pick(s, c, now);
        match &target {
            Some(t) => self.forget_others("target ", &[format!("target {}", t.id)]),
            None => self.forget_others("target ", &[]),
        }
        if target.is_some() && !self.fighting {
            (self.fighting, self.fight_since) = (true, now);
        } else if target.is_none() {
            self.fighting = false;
        }
        let Some(target) = target else {
            c.stop();
            if s.attacking != 0 && self.asked != 0 {
                c.attack(0);
                self.asked = 0;
            }
            return;
        };
        if now < s.cast_until {
            c.stop();
        }
        if now < s.cast_until - self.lead() || self.upkeep(s, c, now) {
            return;
        }
        let d = distance(c.at, target.at);
        let stand = (self.stand(s) + self.off).max(3.0);
        let mut moving = true;
        if self.kite && stand > MELEE_FT && d < MELEE_FT && slowed_or_held(s, target.id) {
            // Back off to its range, straight away from the target.
            let (mut dx, mut dz) = (c.at[0] - target.at[0], c.at[2] - target.at[2]);
            let n = dx.hypot(dz);
            if n > 0.0 {
                (dx, dz) = (dx / n, dz / n);
            } else {
                (dx, dz) = (0.0, -1.0);
            }
            c.move_toward(target.at[0] + dx * stand, target.at[2] + dz * stand, 1.0, None);
            self.wait_till = 0.0;
            return;
        } else if s.unseen.is_some_and(|at| now - at < REFUSED_FOR) {
            // Refused for sight, as from round a corner: it goes right up to its target by the
            // way, till it sees it.
            c.walk_to(target.at, BOT_BODY_FT);
        } else if !self.in_reach(s, c, &target, d, now) {
            // Closer in than it needs, so the target can move a little before it has to follow.
            c.walk_to(target.at, stand * 0.75);
        } else if c.forward != 0 && d > stand {
            // On its way in. Stopped short, by what's in the way, it fights from there.
        } else {
            c.stop();
            moving = false;
        }
        c.face(target.at[0], target.at[2]);
        if self.taunt(s, c, &target, d, now) {
            return;
        }
        let key = format!("target {}", target.id);
        if s.attacking != target.id
            && (self.asked != target.id || now - self.asked_at > ASK_AGAIN)
            && d <= MELEE_FT - 2.0
            && self.noticed(&key, true, now)
        {
            c.attack(target.id);
            (self.asked, self.asked_at) = (target.id, now);
        }
        if moving || !self.noticed(&key, true, now) || !self.may_press(s, now) {
            return;
        }
        if let Some(r) = self.rotation_of(s) {
            self.by_rotation(s, c, &r, &target, d, now);
            return;
        }
        let Some(class) = s.class.clone() else { return };
        let next = self
            .offense(s, &class)
            .into_iter()
            .find(|a| self.ready(s, a, now) && in_range(a, d, bodies(s, &target)))
            .map(|a| a.id.clone());
        if let Some(id) = next {
            self.press(c, &id, target.id, now);
        }
    }

    fn fight(&mut self) -> Option<&mut Fight> {
        Some(self)
    }
}

/// Whether a character holds one of the bot's class's statuses that roots or slows it, as far as
/// the bot's been told.
pub(super) fn slowed_or_held(s: &State, id: i64) -> bool {
    let Some(class) = &s.class else { return false };
    let Some(on) = s.lasting.get(&id) else {
        return false;
    };
    on.keys().filter_map(|st| class.status(st)).any(|def| {
        holds_still(&def.controls())
            || def.effects.iter().any(|e| {
                e.r#type == "stat" && e.stat == "movementSpeed" && e.multiply.is_some_and(|m| m < 1.0)
            })
    })
}

impl Fight {
    /// Runs to start_at until it's there, saying whether it's still on its way.
    fn starting(&mut self, s: &State, c: &mut Controls) -> bool {
        let Some([x, z]) = self.start_at else {
            return false;
        };
        if s.moved != self.moves {
            (self.arrived, self.going, self.moves) = (false, false, s.moved);
        }
        if self.arrived {
            return false;
        }
        if self.going && c.forward == 0 {
            // There, or stopped short by what's in its way.
            (self.arrived, self.going) = (true, false);
            return false;
        }
        c.move_toward(x, z, 3.0, None);
        self.going = true;
        true
    }

    /// Whether the bot can fight target, d feet away, from where it is: with something its
    /// rotation would use from there, cooldowns and costs aside, so an opener it's done with
    /// doesn't hold it short; with something it knows, given no rotation; or with auto-attack
    /// when it knows nothing.
    fn in_reach(&mut self, s: &State, c: &Controls, target: &Character, d: f64, now: f64) -> bool {
        if self.range > 0.0 {
            return d <= self.range;
        }
        let Some(class) = s.class.clone() else {
            return d <= MELEE_FT - 2.0;
        };
        let offense = self.offense(s, &class);
        if offense.is_empty() {
            return d <= MELEE_FT - 2.0;
        }
        if let Some(r) = self.rotation_of(s)
            && let Ok(reaches) = self.rotation_reaches(s, c, &r, target, d, now)
        {
            return reaches;
        }
        offense.iter().any(|a| in_range(a, d, bodies(s, target)))
    }

    /// Keeps fighting the current target while it's alive and in reach, or picks another.
    fn pick(&mut self, s: &State, c: &mut Controls, now: f64) -> Option<Character> {
        if let Some(t) = s.others.get(&self.current)
            && self.fights(t)
            && distance(c.at, t.at) <= self.notice * 1.5
            && !self.leaves(s, t)
        {
            return Some(t.clone());
        }
        self.current = 0;
        if self.resting(s, c, now) || self.recovering(s) || (self.waiting && !self.hunted(s)) {
            return None;
        }
        let best = self.choose(s, c, now)?;
        self.current = best.id;
        self.off = self.offset();
        // A fresh pull, with nothing on the bot, is a new fight, for its rotation's time.
        if !self.hunted(s) {
            self.fight_since = now;
        }
        Some(best)
    }

    /// Whether the bot will fight a character: a mob that isn't an NPC, alive and targetable,
    /// or the one named.
    pub(super) fn fights(&self, o: &Character) -> bool {
        if o.dead || o.untargetable {
            return false;
        }
        if let Some(only) = &self.only
            && !only.contains(&o.id)
        {
            return false;
        }
        if !self.target.is_empty() {
            return o.name.eq_ignore_ascii_case(&self.target);
        }
        o.id < 0 && !o.npc && (!o.dummy || self.dummies)
    }

    /// What the bot knows of its class: what its rotation names, or else in the order given or
    /// else the class's.
    fn known<'c>(&mut self, s: &State, class: &'c Class) -> Vec<&'c Ability> {
        match self.rotation_of(s) {
            Some(r) => known_of(s, class, &r.uses()),
            None => known_of(s, class, &self.abilities),
        }
    }

    /// What the bot may reach for besides its abilities in order, for defenses, heals, taunts
    /// and crowd control: what its rotation names, or with none, all it knows of its class.
    pub(super) fn any_of<'c>(&mut self, s: &State, class: &'c Class) -> Vec<&'c Ability> {
        match self.rotation_of(s) {
            Some(r) => known_of(s, class, &r.uses()),
            None => known_of(s, class, &[]),
        }
    }

    /// What the bot knows to use on an enemy.
    fn offense<'c>(&mut self, s: &State, class: &'c Class) -> Vec<&'c Ability> {
        let mut known = self.known(s, class);
        known.retain(|a| a.target == "enemy");
        known
    }

    /// How far from the target the bot fights: in melee if it has anything melee or nothing at
    /// all, else a little inside its shortest reach.
    fn stand(&mut self, s: &State) -> f64 {
        if self.range > 0.0 {
            return self.range;
        }
        let Some(class) = s.class.clone() else {
            return MELEE_STAND;
        };
        let mut shortest = 0.0;
        for a in self.offense(s, &class) {
            if a.range.melee || a.range.feet <= MELEE_FT {
                return MELEE_STAND;
            }
            if shortest == 0.0 || a.range.feet < shortest {
                shortest = a.range.feet;
            }
        }
        if shortest == 0.0 {
            return MELEE_STAND;
        }
        MELEE_STAND.max(shortest - 5.0)
    }

    /// Whether an ability's off cooldown, not just refused, and affordable as far as the bot
    /// knows.
    pub(super) fn ready(&self, s: &State, a: &Ability, now: f64) -> bool {
        if now < s.cooldowns.get(&a.id).copied().unwrap_or(0.0) - self.lead() {
            return false;
        }
        if let Some(at) = s.refused.get(&a.id)
            && now - at < REFUSED_FOR
            && self.spam == 0.0
        {
            return false;
        }
        if s.max.is_empty() && s.resources.is_empty() {
            return true;
        }
        a.cost.iter().all(|cost| {
            let most = s.max.get(&cost.resource).copied().unwrap_or(0.0);
            let need = cost.amount + cost.percent / 100.0 * most;
            cost.resource.is_empty()
                || cost.resource == "health"
                || s.resources.get(&cost.resource).copied().unwrap_or(0.0) >= need
        })
    }

    /// Uses an ability, unless the bot misses the press this time.
    pub(super) fn press(&mut self, c: &mut Controls, ability: &str, target: i64, now: f64) {
        if self.sloppy.miss > 0.0 && self.dice.float64() < self.sloppy.miss {
            self.wait_till = now + self.reaction().max(0.1);
            return;
        }
        c.use_ability(ability, target);
        self.wait_till = now + WAIT_AFTER_USE;
        if self.spam > 0.0 {
            self.wait_till = now + 1.0 / self.spam;
        }
    }
}

/// What the bot knows of its class, of those given in order, or else all in the class's.
pub(super) fn known_of<'c>(s: &State, class: &'c Class, abilities: &[String]) -> Vec<&'c Ability> {
    let level = s.me.as_ref().map_or(1, |me| me.level.max(1));
    let knows = |a: &&Ability| a.id != "homeward" && !is_item(a) && class.knows(a, level, &s.build);
    if abilities.is_empty() {
        return class.abilities.iter().filter(knows).collect();
    }
    abilities
        .iter()
        .filter_map(|id| class.ability(id))
        .filter(knows)
        .collect()
}

/// Whether an ability works on someone d feet off, center to center, whose body and the bot's
/// take up `bodies` ft of that. One with a minimum range is measured between their edges at both
/// ends, as the server does it; another's range is taken center to center, a little short.
pub(super) fn in_range(a: &Ability, d: f64, bodies: f64) -> bool {
    if a.range.melee || a.range.feet == 0.0 {
        return d <= MELEE_FT && (a.min_range <= 0.0 || d >= a.min_range + bodies);
    }
    if a.min_range > 0.0 {
        return d >= a.min_range + bodies && d <= a.range.feet + bodies;
    }
    d <= a.range.feet
}

/// How much of the way from the bot to `o`, center to center, their bodies take up, as the
/// server's range_reach adds it.
pub(super) fn bodies(s: &State, o: &Character) -> f64 {
    let own = |c: &Character| if c.reach != 0.0 { c.reach } else { PLAYER_REACH };
    let shown = |c: &Character| own(c) * if c.size != 0.0 { c.size } else { 1.0 };
    let mine = s.me.as_ref().map_or(PLAYER_REACH, |me| {
        shown(me) + 2.0 * (shown(me) - own(me)).max(0.0)
    });
    mine + shown(o)
}

/// Whether an ability heals whoever it's used on.
pub(super) fn heals(a: &Ability) -> bool {
    matches!(a.target.as_str(), "ally" | "self" | "none")
        && a.effects
            .iter()
            .any(|e| e.r#type == "heal" && matches!(e.affects.as_str(), "" | "target" | "self"))
}

/// Whether an ability is an item's use.
pub(super) fn is_item(a: &Ability) -> bool {
    a.id.starts_with("item:")
}

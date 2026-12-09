//! The DPS simulator (Go's game/sim.go and simrotation.go): a character of a class, level and
//! build fights a target, or a pack, that never dies and never fights back, using its abilities by
//! a strategy, on the game's own combat code, on a clock that runs as fast as it can.
//!
//! Its dice are Go's: a PCG seeded as Go's simulator seeds it, so a fight here and in Go roll the
//! same numbers. The character's summons fight beside it, and their damage counts, by their unit.
//! Creature files for the target come later.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use serde::Deserialize;
use serde_json::json;
use wanderdelve_nav::{NavGround, RUN_FT};
use wanderdelve_protocol::messages::{Move, ServerMessage};
use wanderdelve_rules::combat::{
    Build, Class, Mod, Pcg, StatusEffect, can_swing, holds_still, mob_armor, mob_health, mob_swing,
};
use wanderdelve_rules::items::Item;
use wanderdelve_rules::rotation::{self, Arg, Env, REFRESHABLE, Rotation};
use wanderdelve_rules::{Error, Result};

use crate::facts::melee_reach;
use crate::fighter::Entering;
use crate::state::{CombatState, Seen};
use crate::time::{Time, seconds, secs};
use crate::typical::{Typical, typical_gear};
use crate::unit::{MobPart, Unit, Use};
use crate::{Combat, distance};

/// How often the simulator moves combat on, as the hub does.
pub const SIM_TICK_SECONDS: f64 = 0.05;
/// How far the rest of a pack stand from its first mob, in feet.
pub const PACK_SPREAD: f64 = 5.0;
/// The target's health: more than any fight takes off it.
pub const SIM_HEALTH: f64 = 1e12;
/// Why a character can't use what it doesn't know, which priorities pass over.
const DONT_KNOW: &str = "you don't know that";
/// Seconds between a mob's swings, when its creature doesn't say.
const MOB_SWING_SECONDS: f64 = 2.0;
/// The player's id.
pub(crate) const ME: i64 = 1;

/// Who fights and what.
#[derive(Debug, Clone, Default)]
pub struct SimSetup {
    pub class: Arc<Class>,
    pub level: i64,
    pub build: Build,
    /// The target's level, the character's when 0.
    pub target_level: i64,
    /// How far away the target stands, in front, in feet: 5 when 0. Further than its reach, it
    /// runs in once it's first hit, as a pulled mob does, slowed or held by what's on it, and
    /// swings once it's there.
    pub distance: f64,
    /// What it wears. None means typical gear, as `typical` says, and empty means nothing.
    pub gear: Option<Vec<Item>>,
    pub typical: Typical,
    /// The target swings at the character, as a normal mob would, to see how much it takes. The
    /// character's healed after each tick, so it never dies.
    pub fights_back: bool,
    /// How many mobs it fights, 1 when 0: the target and the rest of its pack, a few feet around
    /// it, all of them alike. They all run in on the pull, damage on any of them counts, and the
    /// character targets the first, so only what reaches past it hits the rest.
    pub pack: i64,
}

/// How the character picks what to use. Type "priority" uses the first of `abilities` it can use
/// now, each tick; "rotation" goes through them in order, waiting for each to be ready.
/// `auto_attack` turns auto-attack on from the start, or off; unset, a melee ability starts it,
/// as in the game, and a strategy of no abilities just swings.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SimStrategy {
    pub name: String,
    pub r#type: String,
    pub abilities: Vec<String>,
    pub auto_attack: Option<bool>,
    /// Abilities used before the pull, like a long buff: each in turn, waiting out its cast, then
    /// the fight starts with the global cooldown ready.
    pub before: Vec<String>,
    /// When there is one, it picks in place of `abilities` and `type`, each tick, among what can
    /// be used now, and nothing it doesn't name is used.
    #[serde(skip)]
    pub rotation: Option<Rotation>,
}

/// One fight.
#[derive(Debug, Clone, Default)]
pub struct SimResult {
    pub seconds: f64,
    pub damage: f64,
    /// Damage by where it came from: an ability's id, "attack" for auto-attacks, or a status's id
    /// for its ticks.
    pub by_ability: BTreeMap<String, f64>,
    pub uses: BTreeMap<String, i64>,
    /// How long the character could have used something but used nothing, by why the strategy's
    /// next ability couldn't be used.
    pub idle: BTreeMap<String, f64>,
    /// What the game doesn't do yet, by what the combat log said.
    pub nothing_yet: BTreeMap<String, i64>,
    /// The damage the target did to the character, if it fights back, and the character's health.
    pub taken: f64,
    pub max_health: f64,
    /// How long the target was in reach to swing, and how long it took to get there from the
    /// first hit, 0 when it started in reach.
    pub in_reach: f64,
    pub run_in: f64,
    /// What the character's heals did, overhealing too, by ability, leaving out ticks.
    pub healing: BTreeMap<String, f64>,
    /// The ability it was still casting as the fight ended.
    pub unfinished: String,
    /// How long each status was on the character, by its id, and how many times it came on when
    /// it wasn't.
    pub uptime: BTreeMap<String, f64>,
    pub gained: BTreeMap<String, i64>,
    /// The first condition of a rotation the fight couldn't answer, if any.
    pub rotation_err: String,
}

impl SimResult {
    /// The fight's damage a second.
    pub fn dps(&self) -> f64 {
        self.damage / self.seconds
    }
}

/// The world a simulated fight is in: one character and a pack, in open ground. It keeps the
/// tally of what the character did.
#[derive(Default)]
pub struct SimState {
    /// The target and the rest of its pack.
    pub(crate) pack: Vec<i64>,
    /// What the character's summoned, with each one's unit.
    summons: Vec<(i64, String)>,
    /// The last mob's id given out.
    last_id: i64,
    damage: f64,
    by_ability: BTreeMap<String, f64>,
    healing: BTreeMap<String, f64>,
    nothing_yet: BTreeMap<String, i64>,
}

impl SimState {
    fn shown(&mut self, h: &wanderdelve_protocol::messages::HitFromServer) {
        if h.effect == "heal" && h.from == ME && h.ticked.is_empty() && !h.missed {
            *self.healing.entry(h.ability.clone()).or_default() += h.amount;
            return;
        }
        let summon = self
            .summons
            .iter()
            .find(|(id, _)| *id == h.from)
            .map(|(_, unit)| unit);
        if !self.pack.contains(&h.on)
            || (h.from != ME && summon.is_none())
            || h.effect != "damage"
            || h.missed
        {
            return;
        }
        let mut from = if !h.ticked.is_empty() {
            h.ticked.clone()
        } else if h.ability.is_empty() {
            "attack".to_string()
        } else {
            h.ability.clone()
        };
        if let Some(unit) = summon {
            from = format!("{unit}:{from}"); // a summon's, by its unit
        }
        self.damage += h.amount;
        *self.by_ability.entry(from).or_default() += h.amount;
    }
}

impl CombatState for SimState {
    fn tell_of(&mut self, _about: &Seen, m: &ServerMessage) {
        if let ServerMessage::Hit(h) = m {
            self.shown(h);
        }
    }

    fn tell_continent(&mut self, _continent: &str, _m: &ServerMessage) {}

    /// Keeps what the combat log says the game doesn't do.
    fn send(&mut self, _player: i64, m: &ServerMessage) {
        if let ServerMessage::Log(l) = m
            && l.kind == "debug"
            && l.text.contains("nothing")
        {
            *self.nothing_yet.entry(l.text.clone()).or_default() += 1;
        }
    }

    fn debugs(&self, _player: i64) -> bool {
        true
    }

    fn ground(&self, _continent: &str) -> Option<Arc<dyn NavGround>> {
        None
    }

    fn new_mob_id(&mut self) -> i64 {
        self.last_id -= 1;
        self.last_id
    }

    fn add_summon(&mut self, m: &Unit) {
        let unit = crate::summons::summon_of(m).map_or(String::new(), |s| s.def.id.clone());
        self.summons.retain(|(id, _)| *id != m.id);
        self.summons.push((m.id, unit));
    }

    fn remove_summon(&mut self, m: &Seen) {
        self.summons.retain(|(id, _)| *id != m.id);
    }
}

type SimCombat = Combat<SimState>;

/// What a character asks to use an ability on the target: at its feet, for one aimed at the
/// ground.
fn ask(cm: &SimCombat, class: &Class, id: &str, target: i64) -> Use {
    let ground = class.ability(id).is_some_and(|a| a.target == "ground");
    Use {
        ability: id.to_string(),
        target,
        spot: if ground {
            cm.get(target).map(|u| u.body.at)
        } else {
            None
        },
    }
}

/// Keeps the pack at full health, as none of them die.
fn keep_full(cm: &mut SimCombat) {
    for id in cm.state.pack.clone() {
        if let Some(u) = cm.get_mut(id) {
            u.health = u.max_health;
        }
    }
}

fn fighter_of(cm: &SimCombat) -> &crate::unit::Fighter {
    cm.get(ME)
        .and_then(|u| u.fighter.as_ref())
        .expect("the sim's character fights")
}

/// Runs one fight `length` seconds long, with its own dice from `seed`.
pub fn simulate(setup: &SimSetup, strategy: &SimStrategy, length: f64, seed: u64) -> SimResult {
    let mut result = SimResult {
        seconds: length,
        ..SimResult::default()
    };
    let level = setup.level.max(1);
    let target_level = if setup.target_level <= 0 {
        level
    } else {
        setup.target_level
    };
    let dist = if setup.distance <= 0.0 {
        5.0
    } else {
        setup.distance
    };

    let start = Time::unix(1_000_000, 0);
    let clock = Arc::new(AtomicI64::new(start.0));
    let now = clock.clone();
    let mut dice = Pcg::new(seed, seed ^ 0x9e3779b97f4a7c15);
    let mut cm = Combat::new(
        SimState::default(),
        Box::new(move || Time(now.load(Ordering::Relaxed))),
        Box::new(move || dice.float64()),
    );
    let set_clock = |t: Time| clock.store(t.0, Ordering::Relaxed);
    cm.set_players_first(true); // as Go's sim state lists its units: the character, then the pack

    cm.add_player(&sim_player(setup, level));
    let pack = sim_pack(target_level, dist, setup.pack.max(1));
    // How far behind the target each stands, to stop as far behind it.
    let behind: Vec<f64> = pack.iter().map(|m| m.body.at[2] - dist).collect();
    let ids: Vec<i64> = pack.iter().map(|m| m.id).collect();
    for m in pack {
        cm.insert(m);
    }
    cm.state.pack = ids.clone();
    cm.state.last_id = -(ids.len() as i64);
    let target = ids[0];
    let class = setup.class.clone();
    let mut clock_at = start;

    if let Some(f) = cm.get_mut(ME).and_then(|u| u.fighter.as_mut()) {
        f.holds_fire = true; // its strategy says when it swings
    }
    let reach = melee_reach(cm.get(target), cm.get(ME));
    if strategy.auto_attack.is_none() && strategy.abilities.is_empty() && strategy.rotation.is_none()
        || strategy.auto_attack == Some(true)
    {
        cm.start_attacking(ME, target);
    }
    let tick = seconds(SIM_TICK_SECONDS);
    for id in &strategy.before {
        let m = ask(&cm, &class, id, target);
        if cm.check(ME, &m, clock_at).is_err() {
            continue;
        }
        cm.use_ability(ME, &m);
        keep_full(&mut cm);
        while fighter_of(&cm).cast.is_some() {
            clock_at = clock_at.add(tick);
            set_clock(clock_at);
            cm.tick(clock_at);
            keep_full(&mut cm);
        }
    }
    if let Some(f) = cm.get_mut(ME).and_then(|u| u.fighter.as_mut()) {
        f.gcd_until = clock_at;
    }
    let mut step = 0usize; // where a rotation is
    let mut swing_at = clock_at;
    let mut arrived = dist <= reach;
    let mut pulled_at = -1.0;
    let runs = RUN_FT;
    // The statuses on the character, this tick and last.
    let mut held: BTreeSet<String> = BTreeSet::new();
    let mut was_held: BTreeSet<String> = BTreeSet::new();
    let mut elapsed = 0.0;
    while elapsed < length {
        let mut used = false;
        let mut why = String::new();
        if let Some(r) = &strategy.rotation {
            let picked = {
                let cell = RefCell::new(&mut cm);
                let env = SimEnv {
                    cm: &cell,
                    target,
                    now: clock_at,
                    elapsed,
                };
                r.next(&env, |id| {
                    let mut cm = cell.borrow_mut();
                    let m = ask(&cm, &class, id, target);
                    cm.check(ME, &m, clock_at).is_ok()
                })
            };
            match picked {
                Err(e) => {
                    if result.rotation_err.is_empty() {
                        result.rotation_err = e.to_string();
                    }
                }
                Ok(id) if !id.is_empty() => {
                    let m = ask(&cm, &class, &id, target);
                    cm.use_ability(ME, &m);
                    *result.uses.entry(id).or_default() += 1;
                    used = true;
                }
                Ok(_) => why = "nothing in the rotation can be used".to_string(),
            }
        } else if !strategy.abilities.is_empty() {
            if strategy.r#type == "rotation" {
                let id = &strategy.abilities[step % strategy.abilities.len()];
                let m = ask(&cm, &class, id, target);
                match cm.check(ME, &m, clock_at) {
                    Ok(_) => {
                        cm.use_ability(ME, &m);
                        *result.uses.entry(id.clone()).or_default() += 1;
                        used = true;
                        step += 1;
                    }
                    Err(w) if w == DONT_KNOW => step += 1, // what it doesn't know yet is passed over
                    Err(w) => why = format!("{id}: {w}"),
                }
            } else {
                for id in &strategy.abilities {
                    let m = ask(&cm, &class, id, target);
                    match cm.check(ME, &m, clock_at) {
                        Ok(_) => {
                            cm.use_ability(ME, &m);
                            *result.uses.entry(id.clone()).or_default() += 1;
                            used = true;
                            break;
                        }
                        Err(w) if why.is_empty() && w != DONT_KNOW => why = format!("{id}: {w}"),
                        Err(_) => {}
                    }
                }
            }
        }
        keep_full(&mut cm);
        let f = fighter_of(&cm);
        if !used && f.cast.is_none() && !clock_at.before(f.gcd_until) && !why.is_empty() {
            *result.idle.entry(why).or_default() += SIM_TICK_SECONDS;
        }
        clock_at = clock_at.add(tick);
        set_clock(clock_at);
        let was = cm.get(ME).map_or(0.0, |u| u.health);
        cm.tick(clock_at);
        keep_full(&mut cm);
        if pulled_at < 0.0 && cm.state.damage > 0.0 {
            pulled_at = elapsed;
        }
        if !arrived && pulled_at >= 0.0 {
            for (i, m) in ids.iter().enumerate() {
                run_in(
                    &mut cm,
                    *m,
                    runs * SIM_TICK_SECONDS,
                    reach * 0.8 + behind[i],
                    clock_at,
                );
            }
            arrived = cm.get(target).is_some_and(|t| t.body.at[2] <= reach);
            if arrived {
                result.run_in = elapsed + SIM_TICK_SECONDS - pulled_at;
            }
        }
        if arrived {
            result.in_reach += SIM_TICK_SECONDS;
        }
        if setup.fights_back && arrived && !clock_at.before(swing_at) && can_swing(&cm.controls_on(target)) {
            cm.mob_swing(target, ME, mob_swing(target_level, MOB_SWING_SECONDS), clock_at);
            keep_full(&mut cm);
            swing_at = clock_at.add(seconds(mob_swing_every(&cm, target, 0.0, clock_at)));
        }
        held.clear();
        if let Some(me) = cm.get(ME) {
            for key in me.statuses.keys() {
                if held.insert(key.id.clone()) {
                    *result.uptime.entry(key.id.clone()).or_default() += SIM_TICK_SECONDS;
                    if !was_held.contains(&key.id) {
                        *result.gained.entry(key.id.clone()).or_default() += 1;
                    }
                }
            }
        }
        std::mem::swap(&mut held, &mut was_held);
        if let Some(me) = cm.get_mut(ME) {
            if me.health < was {
                result.taken += was - me.health;
            }
            me.health = me.max_health;
        }
        elapsed += SIM_TICK_SECONDS;
    }
    let me = cm.get(ME).expect("the sim's character");
    result.max_health = me.max_health;
    if let Some(c) = me.fighter.as_ref().and_then(|f| f.cast)
        && let Some(c) = cm.casts.get(&c)
    {
        result.unfinished = c.ability.id.clone();
    }
    let s = std::mem::take(&mut cm.state);
    result.damage = s.damage;
    result.by_ability = s.by_ability;
    result.healing = s.healing;
    result.nothing_yet = s.nothing_yet;
    result
}

/// A setup's character, in its gear, at a level, knowing every ability quests teach.
pub(crate) fn sim_player(setup: &SimSetup, level: i64) -> Entering {
    let class = &setup.class;
    let gear = match &setup.gear {
        Some(g) => g.clone(),
        None => typical_gear(class, &class.allowed(&setup.build, level), level, &setup.typical),
    };
    Entering {
        id: ME,
        name: "Sim".to_string(),
        continent: "main".to_string(),
        mv: Move {
            gait: "run".to_string(),
            ..Move::default()
        },
        look: json!({}),
        class: Some(class.clone()),
        level,
        build: setup.build.clone(),
        gear,
        fixed_gear: true,
        learned: class
            .abilities
            .iter()
            .filter(|a| a.by_quest)
            .map(|a| a.id.clone())
            .collect(),
        ..Entering::default()
    }
}

pub use crate::placed::mob_base;

/// What a normal mob wears at a level: its armor (mobs.go's mobGear).
pub fn mob_gear(level: i64) -> Vec<Mod> {
    vec![Mod {
        effect: Arc::new(StatusEffect {
            r#type: "stat".to_string(),
            stat: "armor".to_string(),
            add: mob_armor(level).round(),
            ..StatusEffect::default()
        }),
        stacks: 1,
        ..Mod::default()
    }]
}

/// `n` normal mobs at a level: the first `dist` ft in front of the character, at the origin, and
/// the rest PACK_SPREAD ft around it.
pub(crate) fn sim_pack(level: i64, dist: f64, n: i64) -> Vec<Unit> {
    (0..n)
        .map(|i| {
            let mut at = [0.0, 0.0, dist];
            if i > 0 {
                let turn = 2.0 * PI * (i - 1) as f64 / (n - 1) as f64;
                at[0] += PACK_SPREAD * turn.cos();
                at[2] += PACK_SPREAD * turn.sin();
            }
            let mut u = Unit::new(-(i + 1), mob_base(SIM_HEALTH, level), SIM_HEALTH);
            u.gear = mob_gear(level);
            u.body.name = "Target".to_string();
            u.body.continent = "main".to_string();
            u.body.at = at;
            u.body.level = level;
            u.mob = Some(MobPart::default()); // with no creature, it has no mind of its own
            u
        })
        .collect()
}

/// Moves a mob up to `step` feet toward the character, at the origin, as a chasing mob walks, no
/// nearer than `stop`: not at all while it's held, and slower while it's slowed.
fn run_in(cm: &mut SimCombat, m: i64, mut step: f64, stop: f64, now: Time) {
    if holds_still(&cm.controls_on(m)) {
        return;
    }
    let ms = cm.stats_of(m, None, now).movement_speed;
    if ms >= 0.0 && ms != 100.0 {
        step *= ms / 100.0;
    }
    if let Some(u) = cm.get_mut(m) {
        u.body.at[2] = stop.max(u.body.at[2] - step);
    }
}

/// How many seconds a mob's swings come apart, from its attack speed (MOB_SWING_SECONDS when 0),
/// hasted and slowed as a player's are (mobMinds.go's mobSwingEvery).
fn mob_swing_every(cm: &SimCombat, m: i64, speed: f64, now: Time) -> f64 {
    let sheet = cm.stats_of(m, None, now);
    let speed = if speed == 0.0 { MOB_SWING_SECONDS } else { speed };
    sheet.hasted(speed) * 100.0 / sheet.attack_speed.max(1.0)
}

/// A normal mob's health at a level, for time to kill.
pub fn sim_normal_health(level: i64) -> f64 {
    mob_health(level)
}

/// Answers a rotation's conditions in a simulated fight.
struct SimEnv<'a, 'b> {
    cm: &'a RefCell<&'b mut SimCombat>,
    target: i64,
    now: Time,
    elapsed: f64,
}

fn health_percent(u: &Unit) -> f64 {
    if u.max_health <= 0.0 {
        return 0.0;
    }
    u.health / u.max_health * 100.0
}

fn truth_of(b: bool) -> f64 {
    if b { 1.0 } else { 0.0 }
}

/// Whether a status ending at a lasts longer than one ending at b, zero being never.
fn lasts_longer(a: Time, b: Time) -> bool {
    a.is_zero() || !b.is_zero() && a.after(b)
}

impl Env for SimEnv<'_, '_> {
    fn value(&self, n: &str) -> Result<f64> {
        let cm = self.cm.borrow();
        let me = cm.get(ME).expect("the sim's character");
        let target = cm.get(self.target).expect("the target");
        let f = me.fighter.as_ref().expect("a fighter");
        match n {
            "health" => return Ok(health_percent(me)),
            "target.health" => return Ok(health_percent(target)),
            "time" => return Ok(self.elapsed),
            "in_melee" => {
                return Ok(truth_of(
                    distance(me.body.at, target.body.at) <= melee_reach(Some(target), Some(me)),
                ));
            }
            "gcd" => return Ok(secs(f.gcd_until.sub(self.now)).max(0.0)),
            "casting" => return Ok(truth_of(f.cast.is_some())),
            _ => {}
        }
        let (key, field) = n.split_once('.').unwrap_or((n, ""));
        for r in f.own_resources() {
            if r.key != key {
                continue;
            }
            let have = f.resources.get(key).copied().unwrap_or(0.0);
            let most = cm.pool(ME, &r).max;
            match field {
                "" => return Ok(have),
                "max" => return Ok(most),
                "deficit" => return Ok(most - have),
                "percent" => {
                    if most <= 0.0 {
                        return Ok(0.0);
                    }
                    return Ok(have / most * 100.0);
                }
                _ => {}
            }
        }
        Err(Error::new(format!("there's no {n}")))
    }

    fn call(&self, n: &str, args: &[Arg]) -> Result<f64> {
        if args.len() != 1 {
            return Err(Error::new(format!("{n} takes one argument")));
        }
        let arg = &args[0];
        let (on, what) = match n.strip_prefix("target.") {
            Some(rest) => (self.target, rest),
            None => (ME, n),
        };
        match what {
            "has" | "stacks" | "remains" | "refreshable" => {
                let cm = self.cm.borrow();
                // The status by its id, whoever put it on, the longest-lasting if there are several.
                let mut held = None;
                for (key, s) in &cm.get(on).expect("a unit").statuses {
                    if key.id == arg.word && held.is_none_or(|h: &crate::Held| lasts_longer(s.until, h.until))
                    {
                        held = Some(s);
                    }
                }
                let mut left = 0.0;
                if let Some(h) = held {
                    left = f64::INFINITY;
                    if !h.until.is_zero() {
                        left = secs(h.until.sub(self.now)).max(0.0);
                    }
                }
                return Ok(match (what, held) {
                    ("has", h) => truth_of(h.is_some()),
                    ("stacks", None) => 0.0,
                    ("stacks", Some(h)) => h.stacks.max(1) as f64,
                    ("remains", _) => left.min(1e9),
                    (_, None) => 1.0,
                    (_, Some(h)) if h.until.is_zero() => 0.0,
                    (_, Some(h)) => {
                        let lasts = secs(h.until.sub(h.since));
                        truth_of(left < REFRESHABLE * lasts)
                    }
                });
            }
            "enemies" => {
                let cm = self.cm.borrow();
                let at = cm.get(self.target).expect("the target").body.at;
                let count = cm
                    .mob_ids()
                    .iter()
                    .filter_map(|id| cm.get(*id))
                    .filter(|m| {
                        crate::summons::summon_of(m).is_none()
                            && !m.body.dead
                            && distance(m.body.at, at) <= arg.number
                    })
                    .count();
                return Ok(count as f64);
            }
            _ => {}
        }
        let class = {
            let cm = self.cm.borrow();
            cm.get(ME).and_then(|u| u.class()).cloned().expect("a class")
        };
        let Some(a) = class.ability(&arg.word) else {
            return Err(Error::new(format!("the class has no ability {}", arg.word)));
        };
        let most = a.charges.max(1);
        let mut out = 0; // charges still coming back
        let mut next = Time::ZERO;
        {
            let cm = self.cm.borrow();
            let f = cm.get(ME).and_then(|u| u.fighter.as_ref()).expect("a fighter");
            for at in f.cooldowns.get(&a.id).into_iter().flatten() {
                if at.after(self.now) {
                    out += 1;
                    if next.is_zero() || at.before(next) {
                        next = *at;
                    }
                }
            }
        }
        match what {
            "ready" => Ok(truth_of(out < most)),
            "charges" => Ok((most - out).max(0) as f64),
            "cooldown" => {
                if out < most {
                    return Ok(0.0);
                }
                Ok(secs(next.sub(self.now)))
            }
            "cast_time" => {
                let used = self.cm.borrow_mut().resolved(ME, a, self.now);
                Ok(match &used.channel {
                    Some(ch) => ch.duration,
                    None => used.cast_time,
                })
            }
            _ => Err(Error::new(format!("there's no call {n}"))),
        }
    }
}

/// What check_rotations needs of a class, for checking a class's rotations against it.
pub struct SimClass<'a>(pub &'a Class);

impl rotation::Class for SimClass<'_> {
    fn has_ability(&self, id: &str) -> bool {
        self.0.ability(id).is_some()
    }

    fn has_status(&self, id: &str) -> bool {
        self.0.status(id).is_some()
    }

    fn has_resource(&self, key: &str) -> bool {
        self.0.resources.iter().any(|r| r.key == key)
    }
}

/// Reads a class file as the game does, with what every class has.
pub fn read_class(path: impl AsRef<Path>) -> Result<Class> {
    let path = path.as_ref();
    let raw = std::fs::read(path).map_err(|e| Error::new(format!("{}: {e}", path.display())))?;
    let mut class: Class =
        serde_json::from_slice(&raw).map_err(|e| Error::new(format!("{}: {e}", path.display())))?;
    class.with_builtins();
    Ok(class)
}

/// A specialization's rotations from a class's rotations file, each as a strategy, or only the one
/// named, after checking they fit the class (cmd/sim's rotationStrategies).
pub fn rotation_strategies(
    path: impl AsRef<Path>,
    class: &Class,
    spec: &str,
    only: &str,
) -> Result<Vec<SimStrategy>> {
    let path = path.as_ref();
    let file = rotation::read(path)?;
    let problems = file.check(&SimClass(class));
    if !problems.is_empty() {
        return Err(Error::new(format!(
            "{} doesn't fit the class:\n  {}",
            path.display(),
            problems.join("\n  ")
        )));
    }
    let out: Vec<SimStrategy> = file
        .of(spec)
        .into_iter()
        .filter(|r| only.is_empty() || r.name == only)
        .map(|r| SimStrategy {
            name: format!("rotation {}", r.name),
            rotation: Some(r.clone()),
            ..SimStrategy::default()
        })
        .collect();
    if out.is_empty() {
        return Err(Error::new(format!(
            "{} has no rotations for {}",
            path.display(),
            if spec.is_empty() {
                "the unspecialized class"
            } else {
                spec
            }
        )));
    }
    Ok(out)
}

/// The seed cmd/sim gives the `i`th of a strategy's runs `length` seconds long.
pub fn run_seed(i: u64, length: f64) -> u64 {
    (i + 1) * 7919 + length as u64
}

#[cfg(test)]
#[path = "sim_tests.rs"]
mod tests;

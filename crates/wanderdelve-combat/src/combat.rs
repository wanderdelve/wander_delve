//! Combat on a world copy: the units, what's due to land, and the tick (combat.go, units.go).

use std::collections::{BTreeMap, BTreeSet};

use wanderdelve_protocol::messages::{
    CooldownFromServer, HealthFromServer, HitFromServer, LogFromServer, Move, ServerMessage,
    StatusGoneFromServer, StatusOnFromServer,
};
use wanderdelve_rules::combat::{Ability, Amount, DEFAULT_LEVEL_CURVE, HitContext, LevelCurve, Stats, plain};

use crate::effect_areas::EffectArea;
use crate::state::{CombatState, Seen};
use crate::time::{Duration, MILLISECOND, SECOND, Time, secs};
use crate::unit::{Casting, Held, MobPart, StatusKey, Unit};

/// How often combat steps on.
pub const COMBAT_TICK: Duration = 50 * MILLISECOND;
/// How far into its attack clip a melee hit lands.
pub const STRIKE_DELAY: Duration = 300 * MILLISECOND;
pub const DUMMY_HEALTH: f64 = 100000.0;
/// A dummy's tally starts over after this long unhit.
pub const DUMMY_RESET_IDLE: Duration = 5 * SECOND;
/// A dummy takes you off its table after this long unhit by you.
pub const DUMMY_FORGETS: Duration = 10 * SECOND;
pub const RESOURCE_EVERY: Duration = 500 * MILLISECOND;
/// What a dummy's swing takes of your most health.
pub const SPAR_SHARE: f64 = 0.05;
/// The share of a status's duration that a refresh can keep of what was left.
pub const REFRESH_KEEPS: f64 = 0.3;
/// How many abilities can cast each other in a row.
pub const MAX_CAST_DEPTH: i64 = 4;
/// Why you can't use something on what's out of your sight.
pub const CANT_SEE: &str = "you can't see that";

/// A unit as something waiting holds it: its id, and which coming into combat it was.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UnitRef {
    pub id: i64,
    pub serial: u64,
}

/// A status that an ability's use will spend once its effects have landed.
#[derive(Debug, Clone)]
pub struct UsingUp {
    pub key: StatusKey,
    pub serial: u64,
}

/// Something that happens at a time: a hit arriving, a channel's tick.
pub(crate) struct Landing {
    pub at: Time,
    /// The channel it stops with.
    pub cast: Option<u64>,
    pub run: Run,
}

/// Something to do once what's under way is done, as Go's `defer` has it.
pub(crate) type Deferred<T> = Box<dyn FnOnce(&mut T)>;

/// What a landing does.
#[allow(clippy::large_enum_variant)]
pub(crate) enum Run {
    ChannelTick {
        u: UnitRef,
        cast: u64,
        ticks: i64,
    },
    ChannelEnd {
        u: UnitRef,
        cast: u64,
    },
    /// An ability's effects other than those flying.
    LandAll {
        u: UnitRef,
        cast: u64,
    },
    /// Its flying effects, as they arrive.
    LandArriving {
        u: UnitRef,
        cast: u64,
    },
    Spend {
        u: UnitRef,
        used: Vec<UsingUp>,
    },
    Swing {
        u: UnitRef,
        target: i64,
        amount: Amount,
        ctx: HitContext<'static>,
    },
    /// A mob's swing, `base` before its stats.
    MobSwing {
        m: UnitRef,
        on: UnitRef,
        base: f64,
    },
    /// A dead summon's body goes.
    TakeAway {
        m: UnitRef,
    },
}

/// Combat works out what abilities, hits, statuses and effect areas do. It owns the units, and
/// changes the world outside it only through its state, which tells whoever should hear.
pub struct Combat<S> {
    pub state: S,
    now: Box<dyn Fn() -> Time + Send>,
    pub(crate) roll: Box<dyn FnMut() -> f64 + Send>,
    /// Rolls for gear wearing in a fight, apart from combat's own.
    pub(crate) wear_rolls: Box<dyn FnMut() -> f64 + Send>,
    /// When set, calls fire_queued for a unit after a wait, so a press waiting on time fires when
    /// it ends, not at the next tick.
    pub wake: Option<Box<dyn FnMut(i64, Duration) + Send>>,

    pub(crate) units: BTreeMap<i64, Unit>,
    /// The players among the units, kept beside them since mobs look for players every tick.
    players: BTreeSet<i64>,
    /// The mobs' ids in the order they came, as the Go layer lists its mobs.
    pub(crate) mob_order: Vec<i64>,
    /// Every unit is gone over with the players first (unit_ids).
    players_first: bool,
    serials: u64,

    /// Effect areas and auras, by their own key.
    pub(crate) areas: BTreeMap<u64, EffectArea>,
    /// The effect areas on the ground, oldest first.
    pub(crate) ground_areas: Vec<u64>,
    pub(crate) effect_area_count: i64,

    pub(crate) casts: BTreeMap<u64, Casting>,
    pub(crate) landings: Vec<Landing>,
    /// How many triggers are setting each other off right now.
    pub(crate) firing: i64,
    pub(crate) last_tick: Time,
    /// Players who died this tick, to lie dead at its end.
    pub(crate) falling: Vec<i64>,
    /// The game's own level curve, under every class's: Go's DefaultLevelCurve, which its tests
    /// set to none.
    pub(crate) game_curve: LevelCurve,
    /// How many mobs have looked for a way somewhere this tick.
    pub(crate) searches: i64,
    /// What loot rolls from, what holds it, and what players have open and carry (loot.rs).
    pub(crate) loot: crate::loot::LootState,
    /// The world's quests and people, and what they know of each player (lore.rs).
    pub(crate) lore: crate::lore::LoreState,
    pub(crate) crafts: crate::professions::CraftState,
    /// The world's creatures by id, which a `summon` effect brings as adds (adds.rs).
    pub(crate) creatures: BTreeMap<String, std::sync::Arc<wanderdelve_world::Creature>>,
    /// What each place keeps of its switches and fights, by its continent key (switches.rs).
    pub(crate) switches: BTreeMap<String, crate::switches::PlaceSwitches>,
}

impl<S: CombatState> Combat<S> {
    /// Combat on a state, with a clock and dice that give numbers in [0, 1).
    pub fn new(
        state: S,
        now: Box<dyn Fn() -> Time + Send>,
        roll: Box<dyn FnMut() -> f64 + Send>,
    ) -> Combat<S> {
        Combat {
            state,
            now,
            roll,
            wear_rolls: Box::new(wanderdelve_rules::combat::random),
            wake: None,
            units: BTreeMap::new(),
            players: BTreeSet::new(),
            mob_order: Vec::new(),
            players_first: false,
            serials: 0,
            areas: BTreeMap::new(),
            ground_areas: Vec::new(),
            effect_area_count: 0,
            casts: BTreeMap::new(),
            landings: Vec::new(),
            firing: 0,
            last_tick: Time::ZERO,
            falling: Vec::new(),
            game_curve: DEFAULT_LEVEL_CURVE.clone(),
            searches: 0,
            loot: crate::loot::LootState::default(),
            lore: crate::lore::LoreState::default(),
            switches: BTreeMap::new(),
            crafts: crate::professions::CraftState::default(),
            creatures: BTreeMap::new(),
        }
    }

    /// Has gear wear in a fight roll these dice, in place of random ones.
    pub fn set_wear_rolls(&mut self, rolls: Box<dyn FnMut() -> f64 + Send>) {
        self.wear_rolls = rolls;
    }

    /// Changes the game's own level curve, under every class's, from DEFAULT_LEVEL_CURVE.
    pub fn set_game_curve(&mut self, curve: LevelCurve) {
        self.game_curve = curve;
    }

    /// Changes the clock.
    pub fn set_clock(&mut self, now: Box<dyn Fn() -> Time + Send>) {
        self.now = now;
    }

    /// Changes the dice.
    /// A roll of combat's dice, from 0 up to 1.
    pub fn dice(&mut self) -> f64 {
        (self.roll)()
    }

    pub fn set_roll(&mut self, roll: Box<dyn FnMut() -> f64 + Send>) {
        self.roll = roll;
    }

    pub fn now(&self) -> Time {
        (self.now)()
    }

    pub(crate) fn serial(&mut self) -> u64 {
        self.serials += 1;
        self.serials
    }

    // Units.

    /// Puts a unit in combat, in place of any with its id. Mobs go after the mobs already in,
    /// as they're gone over in order.
    pub fn insert(&mut self, mut u: Unit) {
        u.serial = self.serial();
        let id = u.id;
        if !u.player && !self.mob_order.contains(&id) {
            self.mob_order.push(id);
        }
        if u.player {
            self.players.insert(id);
        } else {
            self.players.remove(&id);
        }
        self.units.insert(id, u);
    }

    /// A training dummy at a spot: always at full health, it tallies what hits it.
    pub fn add_dummy(&mut self, id: i64, continent: &str, at: [f64; 3]) {
        let mut u = Unit::new(id, plain(DUMMY_HEALTH), DUMMY_HEALTH);
        u.body.name = "Training Dummy".to_string();
        u.body.continent = continent.to_string();
        u.body.at = at;
        u.body.mv = Move {
            gait: "run".to_string(),
            ..Move::default()
        };
        u.mob = Some(MobPart {
            training: true,
            ..MobPart::default()
        });
        self.insert(u);
    }

    /// Takes a unit out of combat, as a player leaves: what it put on comes off, and nothing's
    /// left to carry on what it started. A player's summons go with it, and those that stay are
    /// kept in its `away`, to save (Layer.takeOff's putAway).
    pub fn remove(&mut self, id: i64) -> Option<Unit> {
        if self.units.get(&id).is_some_and(|u| u.player) {
            let now = self.now();
            self.put_away(id, now);
        }
        let u = self.units.remove(&id)?;
        self.players.remove(&id);
        self.mob_order.retain(|&m| m != id);
        self.drop_from(id);
        Some(u)
    }

    /// The unit with that id, on any continent.
    pub fn get(&self, id: i64) -> Option<&Unit> {
        self.units.get(&id)
    }

    pub fn get_mut(&mut self, id: i64) -> Option<&mut Unit> {
        self.units.get_mut(&id)
    }

    /// The unit with that id on `continent`, or on any continent with "" (Layer.unit).
    pub fn unit(&self, id: i64, continent: &str) -> Option<&Unit> {
        self.units
            .get(&id)
            .filter(|u| continent.is_empty() || u.body.continent == continent)
    }

    /// Every unit's id, the mobs first in the order they came, then the players by id, as a layer
    /// lists them; or the players first, as the simulator's state lists them.
    pub fn unit_ids(&self) -> Vec<i64> {
        let players = self.units.values().filter(|u| u.player).map(|u| u.id);
        if self.players_first {
            return players.chain(self.mob_order.iter().copied()).collect();
        }
        let mut out = self.mob_order.clone();
        out.extend(players);
        out
    }

    /// Has combat go over the players before the mobs, as the simulator's state does.
    pub fn set_players_first(&mut self, on: bool) {
        self.players_first = on;
    }

    /// The players' ids, in order.
    pub fn player_ids(&self) -> Vec<i64> {
        self.players.iter().copied().collect()
    }

    /// The mobs' ids, in the order they came.
    pub fn mob_ids(&self) -> Vec<i64> {
        self.mob_order.clone()
    }

    /// A mob with that id on `continent`, or any with "".
    pub fn mob(&self, id: i64, continent: &str) -> Option<&Unit> {
        self.unit(id, continent).filter(|u| u.mob.is_some())
    }

    /// The unit of a player, or a mob that uses abilities, with that id: what put a status on, or
    /// keeps an effect area going.
    pub fn caster(&self, id: i64) -> Option<&Unit> {
        self.units.get(&id).filter(|u| u.player || u.fighter.is_some())
    }

    /// Whether a unit is a player in combat.
    pub fn present(&self, id: i64) -> bool {
        self.units.get(&id).is_some_and(|u| u.player)
    }

    pub(crate) fn uref(&self, id: i64) -> UnitRef {
        UnitRef {
            id,
            serial: self.units.get(&id).map_or(0, |u| u.serial),
        }
    }

    /// Whether a unit something waiting holds is still the one it was.
    pub(crate) fn alive(&self, r: UnitRef) -> bool {
        self.units.get(&r.id).is_some_and(|u| u.serial == r.serial)
    }

    /// Moves a unit, as the server has it now: where it is, which way it faces and how it's moving.
    pub fn place(&mut self, id: i64, continent: &str, at: [f64; 3], yaw: f64, mv: Move) {
        if let Some(u) = self.units.get_mut(&id) {
            u.body.continent = continent.to_string();
            u.body.at = at;
            u.body.yaw = yaw;
            u.body.mv = mv;
        }
    }

    /// Whether a unit is a mob lying dead, or a player dead or a ghost.
    pub(crate) fn dead(&self, id: i64) -> bool {
        match self.units.get(&id) {
            Some(u) if u.mob.is_some() => u.body.dead,
            Some(u) if u.player => u.death.fallen(),
            _ => false,
        }
    }

    /// Where a unit's body lies: a ghost's where it fell, anyone else's where it is.
    pub(crate) fn lies_at(&self, id: i64) -> Option<(String, [f64; 3])> {
        let u = self.units.get(&id)?;
        if u.player
            && u.death.state == crate::death::Life::Ghost
            && let Some(c) = &u.death.corpse
        {
            return Some((c.continent.clone(), c.at));
        }
        Some((u.body.continent.clone(), u.body.at))
    }

    // Telling.

    /// Tells those who can see a unit a message about it.
    pub(crate) fn tell_of(&mut self, id: i64, m: &ServerMessage) {
        let Some(u) = self.units.get(&id) else {
            return;
        };
        let seen = Seen {
            id,
            player: u.player,
            continent: &u.body.continent,
            at: u.body.at,
        };
        self.state.tell_of(&seen, m);
    }

    /// Tells the state a mob moved from `from` to where it is now.
    pub(crate) fn place_mob(&mut self, m: i64, from: [f64; 3], at: [f64; 3], yaw: f64, mv: &Move, say: bool) {
        let Some(u) = self.units.get(&m) else {
            return;
        };
        let seen = Seen {
            id: m,
            player: false,
            continent: &u.body.continent,
            at,
        };
        self.state.place_mob(&seen, from, yaw, mv, say);
    }

    /// Tells the player a unit is, if it's one.
    pub(crate) fn send(&mut self, id: i64, m: &ServerMessage) {
        if self.present(id) {
            self.state.send(id, m);
        }
    }

    /// Tells a player it can't do what it asked.
    pub(crate) fn refuse(&mut self, id: i64, ability: &str, why: &str) {
        if self.present(id) {
            self.state.refuse(id, ability, why);
        }
    }

    /// Whether a player wants combat's debug lines.
    pub(crate) fn debugs(&self, id: i64) -> bool {
        self.present(id) && self.state.debugs(id)
    }

    /// Logs a debug line for a player with combat debug on.
    pub(crate) fn debug_line(&mut self, id: i64, line: String) {
        if self.debugs(id) {
            self.state.send(
                id,
                &ServerMessage::Log(LogFromServer {
                    kind: "debug".to_string(),
                    text: line,
                }),
            );
        }
    }

    /// Tells a player something in its log: a reply, a status or an error (answer).
    pub(crate) fn answer(&mut self, id: i64, kind: &str, text: &str) {
        self.send(
            id,
            &ServerMessage::Log(LogFromServer {
                kind: kind.to_string(),
                text: text.to_string(),
            }),
        );
    }

    // What changes units and says so.

    /// Puts a unit's health at n, kept between none and its most.
    pub(crate) fn set_health(&mut self, id: i64, n: f64) {
        if let Some(u) = self.units.get_mut(&id) {
            u.health = n.max(0.0).min(u.max_health);
        }
    }

    /// Gives a unit `most` health at most and `n` now, and says so.
    pub(crate) fn resize_health(&mut self, id: i64, n: f64, most: f64) {
        let Some(u) = self.units.get_mut(&id) else {
            return;
        };
        u.max_health = most;
        u.health = n.max(0.0).min(u.max_health);
        let m = ServerMessage::Health(HealthFromServer {
            id,
            health: u.health.round(),
            max_health: u.max_health,
        });
        self.tell_of(id, &m);
    }

    /// Tells those near `near` what landed on `on`, with its health as it is now.
    pub(crate) fn show_hit(&mut self, near: i64, on: i64, mut h: HitFromServer) {
        if let Some(u) = self.units.get(&on) {
            h.health = u.health.round();
            h.max_health = u.max_health;
        }
        self.tell_of(near, &ServerMessage::Hit(h));
    }

    /// Puts a status on a unit, in place of any copy from the same unit, and says so.
    pub fn add_status(&mut self, on: i64, key: StatusKey, mut held: Held, now: Time) {
        if held.serial == 0 {
            held.serial = self.serial();
        }
        let shown = shown_of(&key, &held, now);
        let def = held.def.clone();
        let Some(u) = self.units.get_mut(&on) else {
            return;
        };
        u.statuses.insert(key.clone(), held);
        let player = u.player;
        self.tell_of(
            on,
            &ServerMessage::StatusOn(StatusOnFromServer {
                id: on,
                status: shown.status,
                from: shown.from,
                class: shown.class,
                stacks: shown.stacks,
                lasts: shown.lasts,
            }),
        );
        if player {
            self.state.status_changed(on, &def);
            self.gear_allowance_changed(on, &def);
            self.reveal_changed(on, &def);
        }
    }

    /// Takes a status off a unit, ending its auras, and says so. It gives back what was held.
    pub(crate) fn remove_status(&mut self, on: i64, key: &StatusKey) -> Option<Held> {
        let u = self.units.get_mut(&on)?;
        let held = u.statuses.remove(key);
        let player = u.player;
        if let Some(h) = &held {
            self.end_effect_areas(h);
            if crate::stealth::effect_of(&h.def, "stealth").is_some() {
                let now = self.now();
                if let Some(f) = self.units.get_mut(&on).and_then(|u| u.fighter.as_mut()) {
                    f.since.insert("stealth".to_string(), now);
                }
            }
        }
        self.tell_of(
            on,
            &ServerMessage::StatusGone(StatusGoneFromServer {
                id: on,
                status: key.id.clone(),
                from: key.from,
            }),
        );
        if player && let Some(h) = &held {
            self.state.status_changed(on, &h.def);
            self.gear_allowance_changed(on, &h.def);
            self.reveal_changed(on, &h.def);
        }
        held
    }

    /// The serial of the status a unit holds under a key, if it holds one.
    pub(crate) fn held_serial(&self, on: i64, key: &StatusKey) -> Option<u64> {
        self.units.get(&on)?.statuses.get(key).map(|h| h.serial)
    }

    /// Whether a unit still holds that very status.
    pub(crate) fn still_holds(&self, on: i64, key: &StatusKey, serial: u64) -> bool {
        self.held_serial(on, key) == Some(serial)
    }

    pub(crate) fn held_mut(&mut self, on: i64, key: &StatusKey) -> Option<&mut Held> {
        self.units.get_mut(&on)?.statuses.get_mut(key)
    }

    // The tick.

    /// Lets go of a unit's cast when it's due, and forgets it once it's over.
    pub(crate) fn advance_cast(&mut self, u: i64, now: Time) {
        let Some(key) = self
            .units
            .get(&u)
            .and_then(|u| u.fighter.as_ref())
            .and_then(|f| f.cast)
        else {
            return;
        };
        let Some(c) = self.casts.get(&key) else {
            return;
        };
        if !c.released && !now.before(c.release) {
            self.release(u, key, now);
        } else if c.released && c.cut && !c.stopped && !now.before(c.ends) {
            self.end_cut_channel(u, key, now);
        } else if c.released
            && !now.before(c.ends)
            && let Some(f) = self.units.get_mut(&u).and_then(|u| u.fighter.as_mut())
        {
            f.cast = None;
        }
    }

    /// Moves combat on: casts let go, what's due lands, resources come back and dummies reset.
    pub fn tick(&mut self, now: Time) {
        let dt = if self.last_tick.is_zero() {
            0.0
        } else {
            secs(now.sub(self.last_tick))
        };
        self.last_tick = now;
        self.searches = 0;
        for id in self.player_ids() {
            if !self.present(id) {
                continue;
            }
            self.advance_cast(id, now);
            self.swing(id, now);
            self.spar(id, now);
            if !self.fallen(id) {
                self.land_smoothed(id, now);
                self.regen(id, dt, now);
                self.bring_back(id, now);
                self.breathe(id, dt, now);
            } else {
                self.unbreathe(id);
            }
            self.fire_queued(id, now);
        }
        for id in self.mob_ids() {
            if self
                .units
                .get(&id)
                .is_some_and(|u| u.fighter.is_some() && !u.body.dead)
            {
                self.advance_cast(id, now);
                self.regen(id, dt, now);
            }
        }
        // Landings can add landings, so go by index.
        let mut later = Vec::new();
        let mut i = 0;
        while i < self.landings.len() {
            let a = &self.landings[i];
            i += 1;
            if a.cast
                .is_some_and(|c| self.casts.get(&c).is_none_or(|c| c.stopped))
            {
                later.push(false);
                continue;
            }
            if now.before(a.at) {
                later.push(true);
                continue;
            }
            later.push(false);
            let run = std::mem::replace(
                &mut self.landings[i - 1].run,
                Run::Spend {
                    u: UnitRef { id: 0, serial: 0 },
                    used: Vec::new(),
                },
            );
            self.run(run, now);
        }
        let mut keep = later.into_iter();
        self.landings.retain(|_| keep.next().unwrap_or(false));
        for id in self.mob_ids() {
            let Some(m) = self.units.get(&id).and_then(|u| u.mob.as_ref()) else {
                continue; // summons can come and go as they think
            };
            if m.summon.is_some() {
                self.think_summon(id, dt, now);
                continue;
            }
            let dead = self.units[&id].body.dead;
            if !dead && m.add.and_then(|a| a.until).is_some_and(|t| !now.before(t)) {
                self.add_goes(id, now); // its summon only brought it for a while
                continue;
            }
            if dead && !now.before(m.back_at) {
                if m.add.is_some() {
                    self.take_away(id); // an add never comes back
                    continue;
                }
                self.come_back(id);
            }
            self.think(id, dt, now);
            if let Some(m) = self.units.get_mut(&id).and_then(|u| u.mob.as_mut())
                && !m.last_hit.is_zero()
                && now.sub(m.last_hit) >= DUMMY_RESET_IDLE
            {
                m.first_hit = Time::ZERO;
                m.last_hit = Time::ZERO;
                m.damage = 0.0;
            }
        }
        self.sweep(now);
        self.stealth_combat(now);
        self.fall(now);
        self.forget_casts();
        self.check_talks();
        self.end_rolls(now);
        self.check_fishing(now);
        self.check_nodes(now);
        self.check_object_uses(now);
        self.fail_late_quests();
    }

    /// Does what a landing does.
    fn run(&mut self, run: Run, now: Time) {
        match run {
            Run::ChannelTick { u, cast, ticks } => {
                if !self.alive(u) {
                    return;
                }
                if !self.pay_for_tick(u.id, cast, ticks) {
                    self.stop_cast(u.id);
                    return;
                }
                self.land_all(u.id, cast, now, false);
            }
            Run::ChannelEnd { u, cast } => {
                if !self.alive(u) {
                    return;
                }
                let (target, ability) = match self.casts.get(&cast) {
                    Some(c) => (c.target, c.ability.clone()),
                    None => return,
                };
                let ctx = cast_of(&ability);
                self.fire(
                    crate::triggers::Event::new("channelEnd", u.id, target).ctx(&ctx),
                    now,
                );
            }
            Run::LandAll { u, cast } => {
                if self.alive(u) {
                    self.land_all(u.id, cast, now, true);
                }
            }
            Run::LandArriving { u, cast } => {
                if self.alive(u) {
                    self.land_arriving(u.id, cast, now);
                }
            }
            Run::Spend { u, used } => {
                if self.alive(u) {
                    self.spend(u.id, &used, now);
                }
            }
            Run::Swing {
                u,
                target,
                amount,
                ctx,
            } => {
                if !self.alive(u)
                    || !self.present(u.id)
                    || self.mob(target, "").is_none()
                    || self.dead(target)
                {
                    return;
                }
                let mut h = hit(u.id, target, "damage");
                self.strike(u.id, target, amount, ctx, &mut h, now);
                self.show_hit(u.id, target, h);
            }
            Run::MobSwing { m, on, base } => {
                let gone = |r: UnitRef| !self.alive(r) || self.dead(r.id);
                if !gone(m) && !gone(on) {
                    self.mob_swing_lands(m.id, on.id, base, now);
                }
            }
            Run::TakeAway { m } => self.body_goes(m),
        }
    }

    /// Has something land at a time, or with a channel's cast, not once it's stopped.
    pub(crate) fn after(&mut self, at: Time, cast: Option<u64>, run: Run) {
        self.landings.push(Landing { at, cast, run });
    }

    /// Drops the casts nothing holds any more.
    fn forget_casts(&mut self) {
        let mut held: std::collections::BTreeSet<u64> = self
            .units
            .values()
            .filter_map(|u| u.fighter.as_ref().and_then(|f| f.cast))
            .collect();
        for a in &self.landings {
            held.extend(a.cast);
            match &a.run {
                Run::ChannelTick { cast, .. }
                | Run::ChannelEnd { cast, .. }
                | Run::LandAll { cast, .. }
                | Run::LandArriving { cast, .. } => {
                    held.insert(*cast);
                }
                Run::Spend { .. } | Run::Swing { .. } | Run::MobSwing { .. } | Run::TakeAway { .. } => {}
            }
        }
        self.casts.retain(|k, _| held.contains(k));
    }

    /// Keeps a cast among combat's casts, and gives its key.
    pub(crate) fn keep_cast(&mut self, c: Casting) -> u64 {
        let key = self.serial();
        self.casts.insert(key, c);
        key
    }

    /// Tells a player how long an ability it used has left to wait, and each of its class's
    /// others that shares the ability's cooldown.
    pub(crate) fn tell_cooldown(&mut self, u: i64, a: &Ability, now: Time) {
        let Some(f) = self.units.get(&u).and_then(|u| u.fighter.as_ref()) else {
            return;
        };
        let left = ready_in(f, a, now);
        let class = f.class.clone();
        self.send(
            u,
            &ServerMessage::Cooldown(CooldownFromServer {
                ability: a.id.clone(),
                seconds: left,
            }),
        );
        let Some(class) = class else {
            return;
        };
        if a.cooldown_group.is_empty() {
            return;
        }
        for o in &class.abilities {
            if o.id != a.id && o.cooldown_group == a.cooldown_group {
                self.send(
                    u,
                    &ServerMessage::Cooldown(CooldownFromServer {
                        ability: o.id.clone(),
                        seconds: left,
                    }),
                );
            }
        }
    }
}

/// A hit message from one unit's effect on another, to be filled in.
pub(crate) fn hit(from: i64, on: i64, effect: &str) -> HitFromServer {
    HitFromServer {
        from,
        on,
        effect: effect.to_string(),
        ..HitFromServer::default()
    }
}

/// A status as a unit's frame shows it.
pub(crate) fn shown_of(
    key: &StatusKey,
    held: &Held,
    now: Time,
) -> wanderdelve_protocol::messages::ShownStatus {
    let lasts = if held.until.is_zero() {
        0.0
    } else {
        secs(held.until.sub(now))
    };
    wanderdelve_protocol::messages::ShownStatus {
        status: key.id.clone(),
        from: key.from,
        class: held.class.clone(),
        stacks: held.stacks,
        lasts,
    }
}

/// Where an ability's cooldown is kept: its `cooldownGroup`'s, which the group's abilities share,
/// or its own.
pub(crate) fn cooldown_key(a: &Ability) -> String {
    if !a.cooldown_group.is_empty() {
        return format!("group:{}", a.cooldown_group);
    }
    a.id.clone()
}

/// The times in a list still to come.
pub(crate) fn live(list: &[Time], now: Time) -> Vec<Time> {
    list.iter().copied().filter(|t| t.after(now)).collect()
}

/// How many seconds until an ability can be used, as far as its cooldown goes.
pub(crate) fn ready_in(f: &crate::unit::Fighter, a: &Ability, now: Time) -> f64 {
    // Asked of every ability at once, many times a tick, so it makes no lists or strings.
    if f.cooldowns.is_empty() {
        return 0.0;
    }
    let spent = match a.cooldown_group.as_str() {
        "" => f.cooldowns.get(&a.id),
        group => f
            .cooldowns
            .iter()
            .find_map(|(k, spent)| (k.strip_prefix("group:") == Some(group)).then_some(spent)),
    };
    let Some(spent) = spent else {
        return 0.0;
    };
    let mut to_come = spent.iter().rev().filter(|t| t.after(now));
    let charges = a.charges.max(1) as usize;
    to_come.nth(charges - 1).map_or(0.0, |t| secs(t.sub(now)))
}

pub(crate) fn moving_now(m: &Move) -> bool {
    m.forward != 0 || m.strafe != 0 || m.jump
}

/// How far apart two points are, as Go's math.Hypot works it out.
pub fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    wanderdelve_nav::distance(a, b)
}

/// Whether `at` is in the half circle in front of someone at `from` facing `yaw`.
pub fn facing(from: [f64; 3], yaw: f64, at: [f64; 3]) -> bool {
    yaw.sin() * (at[0] - from[0]) + yaw.cos() * (at[2] - from[2]) >= 0.0
}

/// Whether `at` is within a cone `degrees` wide, opening from `from` the way `yaw` faces.
pub fn within_cone(from: [f64; 3], yaw: f64, degrees: f64, at: [f64; 3]) -> bool {
    let (dx, dz) = (at[0] - from[0], at[2] - from[2]);
    let length = wanderdelve_nav::horizontal(from, at);
    if length == 0.0 {
        return true;
    }
    let cos = (yaw.sin() * dx + yaw.cos() * dz) / length;
    cos >= (degrees / 2.0 * std::f64::consts::PI / 180.0).cos()
}

/// An ability being used, as what's watching sees it.
pub(crate) fn cast_of(a: &Ability) -> HitContext<'_> {
    HitContext {
        schools: crate::hits::schools_of("", &[], Some(a)),
        ability: Some(a),
        kinds: vec!["ability".to_string()],
        ..HitContext::default()
    }
}

/// The base stats a unit with no class has: plain health.
pub fn plain_stats(health: f64) -> Stats {
    plain(health)
}

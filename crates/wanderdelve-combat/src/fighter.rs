//! A player's side of combat: its class, level, build and resources (fighter.go), and getting
//! health back out of combat (recovering.go).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde_json::Value;
use tracing::warn;
use wanderdelve_protocol::messages::{
    BuildFromServer, LevelFromServer, Move, ResourcesFromServer, ServerMessage, StatusOnFromServer,
};
use wanderdelve_rules::combat::{Build, Class, Pool, Resource, pool_of, sheet, start_resource, stats_for};
use wanderdelve_rules::items::Item;

use crate::combat::{Combat, RESOURCE_EVERY, plain_stats, shown_of};
use crate::gear::{equip, geared, holds_own_weapon, wear_gear};
use crate::state::CombatState;
use crate::time::{Duration, SECOND, Time, secs};
use crate::unit::{Fighter, Held, StatusKey, Unit};

/// Of most health, each second out of combat.
pub const STANDING_REGEN: f64 = 0.005;
pub const REGEN_EVERY: Duration = SECOND;

/// A player coming into combat: who it is and where, how it looks, and its class's side.
#[derive(Debug, Clone, Default)]
pub struct Entering {
    pub id: i64,
    pub name: String,
    pub continent: String,
    pub at: [f64; 3],
    pub yaw: f64,
    pub mv: Move,
    /// Its look, which its gear and weapons show in.
    pub look: Value,
    pub class: Option<Arc<Class>>,
    pub level: i64,
    pub build: Build,
    /// Gear to wear in place of its bags', in slot order, as a sim gives it: worn when
    /// fixed_gear says so.
    pub gear: Vec<Item>,
    pub fixed_gear: bool,
    /// The byQuest abilities it knows.
    pub learned: BTreeSet<String>,
    /// Its summons that stay, as they were kept, to come back with it once it's alive and in.
    pub summons: Vec<crate::KeptSummon>,
}

/// A player as it comes into combat, and its look as its gear has it (Player.enterFight). With no
/// class, it has plain health and no abilities.
pub fn enter_fight(p: &Entering) -> (Unit, Value) {
    let mut u = Unit::new(p.id, plain_stats(100.0), 100.0);
    u.player = true;
    u.body.name = p.name.clone();
    u.body.continent = p.continent.clone();
    u.body.at = p.at;
    u.body.yaw = p.yaw;
    u.body.mv = p.mv.clone();
    u.body.creature_type = "humanoid".to_string();
    let mut f = Fighter {
        learned: p.learned.clone(),
        away: p.summons.clone(),
        ..Fighter::default()
    };
    let mut look = p.look.clone();
    let Some(class) = p.class.clone() else {
        u.fighter = Some(f);
        return (u, look);
    };
    f.level = p.level.max(1);
    f.stats = stats_for(&class, f.level);
    u.base = f.stats.clone();
    u.primary = class.primary_stats.clone();
    u.max_health = f.stats.max_health;
    u.health = f.stats.max_health;
    u.body.level = f.level;
    f.build = class.allowed(&p.build, f.level);
    f.class = Some(class);
    fit_resources(&mut f, &u);
    f.res_changed = true; // so the first tick tells the player where they stand
    f.own_weapons = holds_own_weapon(&look);
    grant_statuses(&mut u, &f, Time::ZERO);
    if p.fixed_gear {
        f.gear = p.gear.clone();
        f.fixed_gear = true;
    }
    equip(&mut u, &f.gear);
    if let Some(changed) = wear_gear(&look, &f.gear, f.own_weapons) {
        look = changed;
    }
    u.max_health = geared(&u).max_health;
    u.health = u.max_health;
    u.fighter = Some(f);
    (u, look)
}

/// Puts on what a character's class, level and build give it for good, and says nothing: the
/// client works these out too. The statuses get their serials as combat takes them in.
fn grant_statuses(u: &mut Unit, f: &Fighter, now: Time) {
    let Some(class) = &f.class else {
        return;
    };
    for id in class.held_from(f.level, &f.build) {
        let key = StatusKey::new(&id, u.id);
        if u.statuses.contains_key(&key) {
            continue;
        }
        match class.status(&id) {
            Some(s) => {
                let mut held = Held::new(Arc::new(s.clone()), &class.id, Some(class.clone()), now);
                held.granted = true;
                u.statuses.insert(key, held);
            }
            None => warn!(
                "character {}: class {} holds a status it hasn't got: {id}",
                u.id, class.id
            ),
        }
    }
}

/// Starts the resources its specialization gives it that it lacks, and drops those it no longer
/// has.
fn fit_resources(f: &mut Fighter, _u: &Unit) {
    let own = f.own_resources();
    let keys: BTreeSet<String> = own.iter().map(|r| r.key.clone()).collect();
    for r in &own {
        if !f.resources.contains_key(&r.key) {
            f.resources.insert(r.key.clone(), start_resource(r, f.level));
        }
    }
    let gone: Vec<String> = f
        .resources
        .keys()
        .filter(|k| !keys.contains(*k))
        .cloned()
        .collect();
    for key in gone {
        f.resources.remove(&key);
        f.pools.remove(&key);
    }
    f.res_changed = true;
}

/// The key of the fighter's resource that `key` names: the one with that key, or else the one of
/// that kind, so a potion's `mana` fills whatever a class calls its mana. It's `key` itself when
/// the fighter has neither.
pub(crate) fn resource_key(f: &Fighter, key: &str) -> String {
    let own = f.own_resources();
    if own.iter().any(|r| r.key == key) {
        return key.to_string();
    }
    for r in &own {
        if r.kind == key {
            return r.key.clone();
        }
    }
    key.to_string()
}

/// What a player sees of a resource. Points only count once they're whole, so a part-earned point
/// doesn't show as one you can spend.
pub fn shown_resource(r: &Resource, have: f64) -> f64 {
    if r.kind == "points" {
        return have.floor();
    }
    have.round()
}

impl<S: CombatState> Combat<S> {
    /// Brings a player into combat, as enter_fight makes it, in place of any unit with its id.
    pub fn add_player(&mut self, p: &Entering) -> Value {
        let (mut u, look) = enter_fight(p);
        for held in u.statuses.values_mut() {
            held.serial = self.serial();
        }
        if let Some(f) = u.fighter.as_mut() {
            f.look = look.clone();
        }
        self.insert(u);
        if !p.fixed_gear {
            self.relearn(p.id);
        }
        if p.fixed_gear || p.class.is_none() {
            return look;
        }
        // What it wears comes from its bags, which may hold gear its statuses let it wear.
        self.dress(p.id);
        let Some(u) = self.units.get_mut(&p.id) else {
            return look;
        };
        let f = u.fighter.as_mut().expect("a fighter");
        if let Some(changed) = wear_gear(&p.look, &f.gear, f.own_weapons) {
            f.look = changed;
        }
        let look = f.look.clone();
        u.max_health = geared(u).max_health;
        u.health = u.max_health;
        look
    }

    /// Gives a character as much of a build as its level allows, and the statuses that come with
    /// it, and tells it.
    pub fn apply_build(&mut self, u: i64, b: &Build, now: Time) {
        let Some(unit) = self.units.get_mut(&u) else {
            return;
        };
        let Some(mut f) = unit.fighter.take() else {
            return;
        };
        let Some(class) = f.class.clone() else {
            unit.fighter = Some(f);
            return;
        };
        f.build = class.allowed(b, f.level);
        fit_resources(&mut f, unit);
        let keep = class.held_from(f.level, &f.build);
        unit.fighter = Some(f);
        for key in self.status_keys(u) {
            let granted = self.units[&u].statuses.get(&key).is_some_and(|h| h.granted);
            if granted && !keep.contains(&key.id) {
                self.remove_status(u, &key);
            }
        }
        let Some(unit) = self.units.get_mut(&u) else {
            return;
        };
        let f = unit.fighter.take().expect("a fighter");
        grant_statuses(unit, &f, now);
        unit.fighter = Some(f);
        let fresh: Vec<StatusKey> = unit
            .statuses
            .iter()
            .filter(|(_, h)| h.serial == 0)
            .map(|(k, _)| k.clone())
            .collect();
        for key in fresh {
            let serial = self.serial();
            if let Some(h) = self.held_mut(u, &key) {
                h.serial = serial;
            }
        }
        let shown: Vec<_> = self.units[&u]
            .statuses
            .iter()
            .filter(|(_, h)| h.granted)
            .map(|(k, h)| shown_of(k, h, now))
            .collect();
        for s in shown {
            self.tell_of(
                u,
                &ServerMessage::StatusOn(StatusOnFromServer {
                    id: u,
                    status: s.status,
                    from: s.from,
                    class: s.class,
                    stacks: s.stacks,
                    lasts: s.lasts,
                }),
            );
        }
        let f = self.units[&u].fighter.as_ref().expect("a fighter");
        let m = ServerMessage::Build(BuildFromServer {
            specialization: f.build.specialization.clone(),
            talents: f.build.talents.clone(),
        });
        self.send(u, &m);
        self.dress(u);
        self.show_gear(u);
        if self.present(u) {
            self.bags_changed(u); // gear's primary stat can follow the specialization
        }
    }

    /// Moves a character to a level, healed up. Experience, quests and saving it are the
    /// server's.
    pub fn set_level(&mut self, u: i64, level: i64, now: Time) {
        let Some(unit) = self.units.get_mut(&u) else {
            return;
        };
        let Some(f) = unit.fighter.as_mut() else {
            return;
        };
        let Some(class) = f.class.clone() else {
            return;
        };
        let wanted = f.build.clone();
        f.level = level;
        f.stats = stats_for(&class, level);
        unit.base = f.stats.clone();
        unit.body.level = level;
        self.tell_of(u, &ServerMessage::Level(LevelFromServer { id: u, level }));
        self.apply_build(u, &wanted, now);
        self.refit(u, now);
        let most = self.units[&u].max_health;
        self.resize_health(u, most, most);
    }

    /// Has a player start a fight short of full, as a sim has it: with that share of its health,
    /// and of each resource that fills up at rest (Player.SimStart).
    pub fn start_short(&mut self, u: i64, health: f64, resources: f64) {
        let Some(most) = self.units.get(&u).map(|v| v.max_health) else {
            return;
        };
        self.resize_health(u, most * health, most);
        let own = self.units[&u]
            .fighter
            .as_ref()
            .map(|f| f.own_resources())
            .unwrap_or_default();
        for r in own {
            let pool = self.pool(u, &r);
            if pool.max > 0.0
                && pool.regen > 0.0
                && let Some(f) = self.units.get_mut(&u).and_then(|v| v.fighter.as_mut())
            {
                f.resources.insert(r.key.clone(), pool.max * resources);
                f.res_changed = true;
            }
        }
    }

    /// The most of each of its own resources a fighter can have, by resource.
    pub fn most(&self, u: i64) -> BTreeMap<String, f64> {
        let mut out = BTreeMap::new();
        if let Some(f) = self.units.get(&u).and_then(|v| v.fighter.as_ref()) {
            for r in f.own_resources() {
                out.insert(r.key.clone(), self.pool(u, &r).max);
            }
        }
        out
    }

    /// Gives a fighter some of a resource, or takes it with a negative amount. It says how much
    /// that came to with resourceGain, or None if the fighter hasn't got the resource.
    pub(crate) fn add_resource(&mut self, u: i64, key: &str, mut n: f64) -> Option<f64> {
        let f = self.units.get(&u)?.fighter.as_ref()?;
        let key = resource_key(f, key);
        for r in f.own_resources() {
            if r.key == key {
                let pool = self.pool(u, &r);
                if n > 0.0 {
                    n *= pool.gain;
                }
                let f = self.units.get_mut(&u)?.fighter.as_mut()?;
                let have = f.resources.get(&key).copied().unwrap_or(0.0);
                f.resources.insert(key, 0.0f64.max(pool.max.min(have + n)));
                f.res_changed = true;
                return Some(n);
            }
        }
        None
    }

    /// A player's main resource, the first of its own that isn't points, as party frames show it:
    /// its key, kind, what it has and the most it can.
    pub fn main_resource(&self, u: i64) -> Option<(String, String, f64, f64)> {
        let f = self.units.get(&u)?.fighter.as_ref()?;
        let r = f.own_resources().into_iter().find(|r| r.kind != "points")?;
        let have = f.resources.get(&r.key).copied().unwrap_or_default();
        let max = self.pool(u, &r).max;
        Some((r.key, r.kind, have, max))
    }

    /// How a resource behaves for a fighter. Until the first tick that's its class's numbers.
    pub(crate) fn pool(&self, u: i64, r: &Resource) -> Pool {
        let Some(unit) = self.units.get(&u) else {
            return Pool::default();
        };
        if let Some(pool) = unit.fighter.as_ref().and_then(|f| f.pools.get(&r.key)) {
            return *pool;
        }
        pool_of(r, &unit.base, &unit.primary, &[])
    }

    /// Brings back resources and tells the player how they stand, every so often.
    pub(crate) fn regen(&mut self, u: i64, dt: f64, now: Time) {
        let Some(unit) = self.units.get(&u) else {
            return;
        };
        if unit.class().is_none() {
            return;
        }
        let mods = self.mods_of(u, None, now);
        let mut s = unit.base.clone();
        if !mods.is_empty() {
            s = sheet(&unit.base, &unit.primary, &mods);
        }
        let fighting = self.in_combat(u, now);
        let primary = unit.primary.clone();
        let player = unit.player;
        let unit = self.units.get_mut(&u).expect("a unit");
        let f = unit.fighter.as_mut().expect("a fighter");
        for r in f.own_resources() {
            let pool = pool_of(&r, &s, &primary, &mods);
            if let Some(old) = f.pools.get(&r.key)
                && old.max != pool.max
            {
                f.res_changed = true;
            }
            let was = f.resources.get(&r.key).copied().unwrap_or(0.0);
            let after = pool.after(was, dt, fighting);
            f.pools.insert(r.key.clone(), pool);
            f.resources.insert(r.key.clone(), after);
            if after != was {
                f.res_changed = true;
            }
        }
        if player {
            self.heal(u, fighting, now);
        }
        let Some(f) = self.units.get(&u).and_then(|v| v.fighter.as_ref()) else {
            return;
        };
        if f.res_changed && now.sub(f.sent_at) >= RESOURCE_EVERY {
            let (mut out, mut most) = (BTreeMap::new(), BTreeMap::new());
            for r in f.own_resources() {
                out.insert(
                    r.key.clone(),
                    shown_resource(&r, f.resources.get(&r.key).copied().unwrap_or(0.0)),
                );
                most.insert(r.key.clone(), self.pool(u, &r).max.round());
            }
            self.send(
                u,
                &ServerMessage::Resources(ResourcesFromServer {
                    resources: out,
                    max: most,
                }),
            );
            if let Some(f) = self.units.get_mut(&u).and_then(|v| v.fighter.as_mut()) {
                f.sent_at = now;
                f.res_changed = false;
            }
        }
    }

    /// Gives a player back a little health on its feet out of combat, every REGEN_EVERY.
    fn heal(&mut self, u: i64, fighting: bool, now: Time) {
        let Some(unit) = self.units.get_mut(&u) else {
            return;
        };
        let (health, most) = (unit.health, unit.max_health);
        let Some(f) = unit.fighter.as_mut() else {
            return;
        };
        let last = f.since.get("regen").copied();
        let Some(last) = last.filter(|_| !fighting && health > 0.0) else {
            f.since.insert("regen".to_string(), now);
            return;
        };
        let mut dt = now.sub(last);
        if dt < REGEN_EVERY {
            return;
        }
        f.since.insert("regen".to_string(), now);
        dt = dt.min(2 * REGEN_EVERY); // time it wasn't here to tick doesn't count
        if health >= most {
            return;
        }
        self.resize_health(u, health + STANDING_REGEN * most * secs(dt), most);
    }
}

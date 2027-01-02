//! Summons: the units a class's `summon` effect brings, which fight for whoever summoned them.
//! Each is a mob in combat with a `summon` part, which says whose it is and what it's been told
//! (summons.go).
//!
//! A spirit is a summon whose unit says `spirit`: it can't die, and mobs never fight it. What it
//! does to them is put on its summoner, so the threat it makes, a kill it lands and a taunt it uses
//! are its summoner's, and a mob it hits fights its summoner. Friendly effects still reach it
//! (spirits.go).

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use wanderdelve_nav::{RUN_FT, horizontal, stopping_at};
use wanderdelve_protocol::messages::{
    DiedFromServer, HitFromServer, PetFromClient, PetsFromServer, ServerMessage, ShownPet, SwungFromServer,
};
use wanderdelve_rules::combat::{
    Amount, Class, ClassUnit, Effect, HitContext, Mod, START_DODGE, START_PARRY, StatusEffect, Weapon,
    can_swing, plain,
};
use wanderdelve_world::{Creature, body_reach};

use crate::combat::{Combat, Run, distance, hit};
use crate::gear::geared;
use crate::minds::{speed_of, still};
use crate::patrol::WALK_FT;
use crate::placed::{MOB_SWING, mob_fighter};
use crate::state::{CombatState, Seen};
use crate::stealth::{SHADE_SEEN, level_of, stealthed};
use crate::time::{Duration, SECOND, Time, seconds, secs};
use crate::unit::{Body, Fighter, Mind, MobPart, Unit};

/// How far behind its summoner a summon keeps.
pub const SUMMON_FOLLOW_FT: f64 = 5.0;
/// A summon farther than this from its summoner is put back beside it.
pub const SUMMON_CATCH_FT: f64 = 150.0;
/// A summon leaves alone enemies farther than this from its summoner.
pub const SUMMON_FIGHT_FT: f64 = 100.0;
/// How often a summon's numbers are fitted again to its summoner's.
pub const SUMMON_REFIT: Duration = 2 * SECOND;
/// How long a summon's body lies where it died.
pub const SUMMON_BODY_LIES: Duration = 3 * SECOND;
/// How long a summon assists against an enemy its summoner hit.
pub const HARMED_LASTS: Duration = 5 * SECOND;
/// How much area damage a summon that obeys takes, unless its unit says.
pub const OBEYING_AREA_TAKEN: f64 = 0.1;
/// How long a summon keeps trying an ability it was told to use.
pub const QUEUED_LASTS: Duration = 3 * SECOND;

/// What a summon gets of its summoner's numbers when its unit's `power` doesn't say.
pub fn summon_share(k: &str) -> f64 {
    match k {
        "health" => 0.7,
        "attackPower" | "spellPower" => 0.6,
        "armor" => 1.0,
        _ => 0.0,
    }
}

/// What a mob that's someone's summon knows of it.
#[derive(Debug, Clone, Default)]
pub struct Summoned {
    /// Who summoned it, and which coming into combat of theirs.
    pub owner: i64,
    pub owner_serial: u64,
    /// Its summoner fights on the mobs' side, so it does too.
    pub owner_foe: bool,
    pub def: Arc<ClassUnit>,
    /// What summoned it.
    pub ability: String,
    /// Its summoner commands it.
    pub obeys: bool,
    /// When it goes, or zero if it stays until it dies or is dismissed.
    pub until: Time,
    /// assist, defensive or passive.
    pub stance: String,
    /// follow, stay or moveTo.
    pub order: String,
    pub spot: [f64; 3],
    /// The enemy it's been told to attack.
    pub attack: i64,
    /// Which of its abilities it uses on its own.
    pub autocast: BTreeMap<String, bool>,
    pub refit_at: Time,
    /// An ability it's been told to use, as soon as it can, on whom, and when it gives up.
    pub queued: String,
    pub queued_on: i64,
    pub queued_to: Time,
}

/// What's kept of a summon that stays, to come back with its summoner (rails.Summon).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeptSummon {
    pub unit: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub ability: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub obeys: bool,
    /// The share of its health it had.
    pub health: f64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub stance: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub autocast: Vec<String>,
}

/// A unit's part as a summon, if it's one.
pub(crate) fn summon_of(u: &Unit) -> Option<&Summoned> {
    u.mob.as_ref().and_then(|m| m.summon.as_ref())
}

/// Whether a unit is a spirit (spirits.go's isSpirit).
pub(crate) fn is_spirit(u: &Unit) -> bool {
    summon_of(u).is_some_and(|s| s.def.spirit)
}

/// How much of a hit a unit takes: all of it, but for a spirit, which is never taken below 1
/// health (spirits.go's spared).
pub(crate) fn spared(on: &Unit, n: f64) -> f64 {
    if !is_spirit(on) {
        return n;
    }
    n.min(on.health - 1.0).max(0.0)
}

/// A class's unit as a creature, for how it moves and swings (creatureOfUnit).
fn creature_of_unit(def: &ClassUnit) -> Creature {
    Creature {
        id: def.id.clone(),
        name: def.name.clone(),
        look: def
            .look
            .as_ref()
            .and_then(|l| serde_json::from_str(l.get()).ok())
            .unwrap_or_default(),
        creature_type: def.creature_type.clone(),
        reach: def.reach,
        attack: def
            .attack
            .as_ref()
            .and_then(|a| serde_json::from_str(a.get()).ok())
            .unwrap_or_default(),
        speed: def.speed,
        ..Creature::default()
    }
}

/// The abilities a class's `command` effects have its summons use.
pub(crate) fn commanded(class: &Class) -> Vec<String> {
    fn look(effects: &[Effect], out: &mut Vec<String>) {
        for e in effects {
            if e.r#type == "command" && !e.ability.is_empty() && !out.contains(&e.ability) {
                out.push(e.ability.clone());
            }
            look(&e.effects, out);
            if let Some(inner) = &e.effect {
                look(std::slice::from_ref(inner.as_ref()), out);
            }
        }
    }
    let mut out = Vec::new();
    for a in &class.abilities {
        look(&a.effects, &mut out);
    }
    out
}

/// What a summon casts with: its summoner's class with only the unit's abilities, at no cost, at
/// its summoner's level and build. The kit has no units, so the unit's abilities are its own to
/// use.
fn summon_fighter(owner: &Unit, def: &ClassUnit) -> Fighter {
    let class = owner.class().expect("a summoner has a class");
    let mut kit = (**class).clone();
    kit.resources.clear();
    kit.abilities.clear();
    kit.units.clear();
    for id in &def.abilities {
        if let Some(a) = class.ability(id) {
            let mut free = a.clone();
            free.cost = Vec::new();
            kit.abilities.push(free);
        }
    }
    for id in commanded(class) {
        if let Some(a) = class.ability(&id)
            && kit.ability(&id).is_none()
        {
            let mut free = a.clone();
            free.cost = Vec::new();
            kit.abilities.push(free);
        }
    }
    let mut f = mob_fighter(&Arc::new(kit), level_of(owner));
    f.build = owner
        .fighter
        .as_ref()
        .map(|f| f.build.clone())
        .unwrap_or_default();
    f
}

/// How much of area damage a summon takes: its unit's `areaDamageTaken`, or a tenth for one that
/// obeys.
fn area_taken_of(s: &Summoned) -> f64 {
    if let Some(n) = s.def.area_damage_taken {
        return n;
    }
    if s.obeys { OBEYING_AREA_TAKEN } else { 1.0 }
}

/// A stat effect worn as gear.
fn worn(stat: &str, add: f64, multiply: Option<f64>, hit: &str) -> Mod {
    Mod {
        effect: Arc::new(StatusEffect {
            r#type: "stat".to_string(),
            stat: stat.to_string(),
            add,
            multiply,
            hit: hit.to_string(),
            ..StatusEffect::default()
        }),
        stacks: 1,
        ..Mod::default()
    }
}

impl<S: CombatState> Combat<S> {
    /// A unit's summon part, if it's a summon.
    pub(crate) fn summoned(&self, m: i64) -> Option<&Summoned> {
        self.units.get(&m).and_then(summon_of)
    }

    fn summoned_mut(&mut self, m: i64) -> Option<&mut Summoned> {
        self.units
            .get_mut(&m)
            .and_then(|u| u.mob.as_mut())
            .and_then(|d| d.summon.as_mut())
    }

    /// A summon's summoner, while it's the one that summoned it.
    pub(crate) fn owner_of(&self, m: i64) -> Option<i64> {
        let s = self.summoned(m)?;
        self.units
            .get(&s.owner)
            .filter(|o| o.serial == s.owner_serial)
            .map(|o| o.id)
    }

    /// Who a mob takes a unit as, for its threat and whom it fights: a spirit's summoner, or the
    /// unit itself (spirits.go's forMobs).
    pub(crate) fn for_mobs(&self, u: i64) -> i64 {
        match self.units.get(&u) {
            Some(v) if is_spirit(v) => summon_of(v).map_or(u, |s| s.owner),
            _ => u,
        }
    }

    /// The summons a unit has out, of those units if any are given, oldest first.
    pub fn summons_of(&self, u: i64, units: &[String]) -> Vec<i64> {
        let Some(serial) = self.units.get(&u).map(|v| v.serial) else {
            return Vec::new();
        };
        self.mob_order
            .iter()
            .copied()
            .filter(|m| {
                self.units.get(m).is_some_and(|v| {
                    summon_of(v).is_some_and(|s| {
                        s.owner == u
                            && s.owner_serial == serial
                            && !v.body.dead
                            && (units.is_empty() || units.contains(&s.def.id))
                    })
                })
            })
            .collect()
    }

    /// Brings what a `summon` effect says, beside the one who used it. Past its `max`, the oldest
    /// of that unit goes. With no `max`, a summon that stays has one of it out at a time.
    pub(crate) fn summon(&mut self, u: i64, cast: u64, e: &Effect, now: Time) {
        let Some(class) = self.units.get(&u).and_then(|v| v.class().cloned()) else {
            return;
        };
        let Some(ability) = self.casts.get(&cast).map(|c| c.ability.clone()) else {
            return;
        };
        let Some(def) = class.unit(&e.unit) else {
            self.debug_line(u, format!("{}: its class has no unit {:?}", ability.name, e.unit));
            return;
        };
        let def = Arc::new(def.clone());
        let count = e.count.max(1);
        let mut most = e.max;
        if most <= 0 && e.lasts <= 0.0 {
            most = count;
        }
        for _ in 0..count {
            let out = self.summons_of(u, std::slice::from_ref(&def.id));
            if most > 0 && out.len() as i64 >= most {
                self.dismiss(out[0], now);
            }
            let m = self.make_summon(u, def.clone(), e.obeys, now);
            if let Some(s) = self.summoned_mut(m) {
                s.ability = ability.id.clone();
                if e.lasts > 0.0 {
                    s.until = now.add(seconds(e.lasts));
                }
            }
            self.show_summon(m);
            for id in &e.statuses {
                let mut h = HitFromServer::default();
                self.apply_status(u, &ability, id, 0.0, m, &mut h, now);
            }
        }
        self.tell_pets(u, now);
    }

    /// Tells the state a summon's come, for those near to see it.
    fn show_summon(&mut self, m: i64) {
        if let Some(v) = self.units.get(&m) {
            self.state.add_summon(v);
        }
    }

    /// A summon of a unit for `owner`, beside it, with its numbers from the owner's. It's in
    /// combat, after the mobs already in, but no one's been told of it yet.
    fn make_summon(&mut self, owner: i64, def: Arc<ClassUnit>, obeys: bool, now: Time) -> i64 {
        let id = self.state.new_mob_id();
        let nth = self.summons_of(owner, &[]).len();
        let o = self.units.get(&owner).expect("a summoner");
        let creature = creature_of_unit(&def);
        let mut s = Summoned {
            owner,
            owner_serial: o.serial,
            owner_foe: o.foe(),
            def: def.clone(),
            obeys,
            stance: "assist".to_string(),
            order: "follow".to_string(),
            ..Summoned::default()
        };
        for id in &def.autocast {
            s.autocast.insert(id.clone(), true);
        }
        let at = self.beside_owner(owner, nth);
        let mut u = Unit::new(id, plain(0.0), 0.0);
        u.reach = body_reach(Some(&creature));
        u.body = Body {
            name: def.name.clone(),
            continent: o.body.continent.clone(),
            at,
            yaw: o.body.yaw,
            mv: still(),
            creature_type: def.creature_type.clone(),
            level: level_of(o),
            ..Body::default()
        };
        u.fighter = Some(summon_fighter(o, &def));
        u.mob = Some(MobPart {
            creature: Some(Arc::new(creature)),
            home: at,
            look: def
                .look
                .as_ref()
                .and_then(|l| serde_json::from_str(l.get()).ok())
                .unwrap_or_default(),
            reaction: "friendly".to_string(),
            summon: Some(s),
            ..MobPart::default()
        });
        self.insert(u);
        self.fit_summon(id, now);
        if let Some(u) = self.units.get_mut(&id) {
            u.health = u.max_health;
        }
        id
    }

    /// Gives a summon its shares of its summoner's numbers as they are now, keeping how much of
    /// its health it has. Its attack and spell power are shares of the higher of its summoner's.
    pub(crate) fn fit_summon(&mut self, m: i64, now: Time) {
        let Some(s) = self.summoned(m).cloned() else {
            return;
        };
        let o = self.stats_of(s.owner, None, now);
        let level = self.units.get(&s.owner).map_or(0, level_of);
        let share = |k: &str| match s.def.power.get(k) {
            Some(&n) if n != 0.0 => n,
            _ => summon_share(k),
        };
        let power = o.attack_power.max(o.spell_power);
        let mut base = plain((o.max_health * share("health")).round());
        base.level = level;
        base.attack_power = power * share("attackPower");
        base.spell_power = power * share("spellPower");
        base.crit_chance = o.crit_chance;
        base.crit_damage = o.crit_damage;
        base.crit_healing = o.crit_healing;
        base.dodge = START_DODGE;
        base.parry = START_PARRY;
        let Some(u) = self.units.get_mut(&m) else {
            return;
        };
        let every = u
            .mob
            .as_ref()
            .and_then(|d| d.creature.as_ref())
            .map_or(0.0, |c| c.attack.speed);
        let every = if every == 0.0 { MOB_SWING } else { every };
        let hand = o.hand();
        base.weapon = Weapon {
            min: hand.min / hand.speed * every,
            max: hand.max / hand.speed * every,
            speed: every,
        };
        u.base = base;
        u.gear = Vec::new();
        let other = |k: &str| o.others.get(k).copied().unwrap_or(0.0);
        let mut add = |stat: &str, n: f64| {
            if n != 0.0 {
                u.gear.push(worn(stat, n, None, ""));
            }
        };
        add("armor", (other("armor") * share("armor")).round());
        for k in ["haste", "mastery", "versatility"] {
            add(k, other(k));
        }
        let taken = area_taken_of(&s);
        if taken != 1.0 {
            u.gear.push(worn("damageTaken", 0.0, Some(taken), "effectArea"));
        }
        let most = geared(u).max_health;
        if u.max_health == 0.0 {
            u.max_health = most;
            u.health = most;
        } else if most != u.max_health {
            let n = u.health * most / u.max_health;
            self.resize_health(m, n, most);
        }
        if let Some(s) = self.summoned_mut(m) {
            s.refit_at = now;
        }
    }

    /// Where a summon keeps near its summoner: behind it, the `nth` of its summons fanned out from
    /// the rest.
    fn beside_owner(&self, owner: i64, nth: usize) -> [f64; 3] {
        let Some(o) = self.units.get(&owner) else {
            return [0.0; 3];
        };
        let nth = nth as i64;
        let angle =
            o.body.yaw + std::f64::consts::PI + ((nth + 1) / 2) as f64 * 0.7 * (1 - 2 * (nth % 2)) as f64;
        let at = o.body.at;
        let to = [
            at[0] + angle.sin() * SUMMON_FOLLOW_FT,
            at[1],
            at[2] + angle.cos() * SUMMON_FOLLOW_FT,
        ];
        match self.state.ground(&o.body.continent) {
            Some(g) => stopping_at(g.as_ref(), at, to, false),
            None => to,
        }
    }

    /// Takes a summon out of combat, and tells the state, for those near to lose it. What it put
    /// on others stays, as Go's layer leaves it.
    pub(crate) fn take_away(&mut self, m: i64) {
        let Some(u) = self.units.get(&m) else {
            return;
        };
        let seen = Seen {
            id: m,
            player: false,
            continent: &u.body.continent,
            at: u.body.at,
        };
        self.state.remove_summon(&seen);
        self.units.remove(&m);
        self.mob_order.retain(|&o| o != m);
    }

    /// Sends a summon away: it lets go of what it holds, and those fighting it stop.
    pub fn dismiss(&mut self, m: i64, now: Time) {
        let Some(owner) = self.summoned(m).map(|s| s.owner) else {
            return;
        };
        self.let_go(m, now);
        self.take_away(m);
        self.tell_pets(owner, now);
    }

    /// Has a summon stop what it's doing: casting, holding statuses, and being fought.
    pub(crate) fn let_go(&mut self, m: i64, now: Time) {
        self.stop_cast(m);
        for key in self.status_keys(m) {
            self.remove_status(m, &key);
        }
        self.drop_threat(m, now);
        for u in self.player_ids() {
            if self
                .units
                .get(&u)
                .and_then(|v| v.fighter.as_ref())
                .is_some_and(|f| f.attacking == m)
            {
                self.stop_attacking(u);
            }
        }
        if self.mob_of(m).is_some_and(|d| d.mind.told != 0) {
            self.tell_aggro(m, 0);
        }
        if let Some(d) = self.mob_mut(m) {
            d.mind = Mind::default();
        }
    }

    /// A summon's health running out: it lies dead a moment, then goes.
    pub(crate) fn summon_dies(&mut self, m: i64, now: Time) {
        let Some(owner) = self.summoned(m).map(|s| s.owner) else {
            return;
        };
        self.let_go(m, now);
        if let Some(u) = self.units.get_mut(&m) {
            u.body.dead = true;
        }
        self.tell_of(
            m,
            &ServerMessage::Died(DiedFromServer {
                id: m,
                yielded: false,
            }),
        );
        let m = self.uref(m);
        self.after(now.add(SUMMON_BODY_LIES), None, Run::TakeAway { m });
        self.tell_pets(owner, now);
    }

    /// Takes away a summon's body once it's lain long enough, if it's still the one that died.
    pub(crate) fn body_goes(&mut self, m: crate::combat::UnitRef) {
        if self.alive(m) {
            self.take_away(m.id);
        }
    }

    /// Sends away all a unit's summons.
    pub fn dismiss_all(&mut self, u: i64, now: Time) {
        for m in self.summons_of(u, &[]) {
            self.dismiss(m, now);
        }
    }

    /// Whether a summon's summoner is still there for it: a player in combat and alive, or a mob
    /// alive and not going home.
    fn owner_here(&self, m: i64) -> bool {
        let Some(o) = self.owner_of(m).and_then(|o| self.units.get(&o)) else {
            return false;
        };
        if let Some(d) = &o.mob {
            return !o.body.dead && d.mind.mode != "home";
        }
        self.present(o.id) && !self.dead(o.id)
    }

    /// Moves a summon on by dt seconds: it fights what its stance and orders say, and otherwise
    /// follows its summoner, or stays where it was told.
    pub(crate) fn think_summon(&mut self, m: i64, dt: f64, now: Time) {
        let Some(u) = self.units.get(&m) else {
            return;
        };
        let Some(s) = summon_of(u) else {
            return;
        };
        if u.body.dead {
            return;
        }
        let (until, owner, refit_at) = (s.until, s.owner, s.refit_at);
        if !until.is_zero() && !now.before(until) {
            self.dismiss(m, now);
            return;
        }
        if !self.owner_here(m) {
            if until.is_zero() && self.units.get(&owner).is_some_and(|o| o.player) {
                let kept = self.kept_of(m); // it comes back with its summoner
                if let Some(f) = self
                    .owner_of(m)
                    .and_then(|o| self.units.get_mut(&o)?.fighter.as_mut())
                {
                    f.away.push(kept);
                }
            }
            self.dismiss(m, now);
            return;
        }
        if now.sub(refit_at) >= SUMMON_REFIT {
            self.fit_summon(m, now);
        }
        let t = self.summon_target(m, now);
        if t.is_none() && !self.casting(m, now) && self.use_queued(m, now) {
            return;
        }
        let Some(t) = t else {
            if self.mob_of(m).is_some_and(|d| d.mind.told != 0) {
                if let Some(d) = self.mob_mut(m) {
                    d.mind.told = 0;
                }
                self.tell_aggro(m, 0);
            }
            if let Some(d) = self.mob_mut(m) {
                d.mind.mode = String::new();
                d.mind.target = 0;
            }
            self.summon_idle(m, dt, now);
            return;
        };
        let told = self.mob_of(m).map_or(0, |d| d.mind.told);
        if let Some(d) = self.mob_mut(m) {
            d.mind.mode = "fight".to_string();
            d.mind.target = t;
        }
        if t != told {
            if let Some(d) = self.mob_mut(m) {
                d.mind.told = t;
            }
            self.tell_aggro(m, t);
        }
        let (at, t_at) = (self.units[&m].body.at, self.units[&t].body.at);
        let face = (t_at[0] - at[0]).atan2(t_at[2] - at[2]);
        if self.casting(m, now) {
            self.say(m, at, face, still(), now);
            return;
        }
        if self.use_queued(m, now) {
            return;
        }
        let Some(s) = self.summoned(m).cloned() else {
            return;
        };
        for id in &s.def.abilities {
            if (s.autocast.get(id).copied().unwrap_or(false) || !s.obeys) && self.try_ability(m, t, id, now) {
                return;
            }
        }
        let (at, t_at) = (self.units[&m].body.at, self.units[&t].body.at);
        let reach = self.reach_to(m, t);
        if distance(at, t_at) > reach {
            let speed = RUN_FT * self.mob_speed(m);
            self.walk(m, t_at, speed, reach * 0.8, "run", dt, now);
            return;
        }
        self.say(m, at, face, still(), now);
        let swing_at = self.mob_of(m).map_or(Time::ZERO, |d| d.mind.swing_at);
        if !now.before(swing_at) && can_swing(&self.controls_on(m)) {
            let sheet = self.stats_of(m, None, now);
            let every = sheet.hasted(sheet.hand().speed) * 100.0 / sheet.attack_speed.max(1.0);
            if let Some(d) = self.mob_mut(m) {
                d.mind.swing_at = now.add(seconds(every));
            }
            self.summon_swing(m, t, now);
        }
    }

    /// How fast a mob runs, against a player.
    fn mob_speed(&self, m: i64) -> f64 {
        self.mob_of(m)
            .and_then(|d| d.creature.as_deref())
            .map_or(1.0, speed_of)
    }

    /// A summon's swing at an enemy, as a player's weapon swing is.
    fn summon_swing(&mut self, m: i64, on: i64, now: Time) {
        self.tell_of(m, &ServerMessage::Swung(SwungFromServer { id: m, target: on }));
        self.unstealth(m, "action", now);
        let attack = self
            .mob_of(m)
            .and_then(|d| d.creature.as_ref())
            .map(|c| c.attack.clone())
            .unwrap_or_default();
        let school = if attack.school.is_empty() {
            "physical".to_string()
        } else {
            attack.school.clone()
        };
        let mut kinds: Vec<String> = ["auto", "direct", "main", "single"]
            .iter()
            .map(|k| k.to_string())
            .collect();
        if attack.range.melee || attack.range.feet <= 0.0 {
            kinds.push("melee".to_string());
        } else {
            kinds.push("ranged".to_string());
        }
        let ctx = HitContext {
            schools: vec![school],
            kinds,
            ..HitContext::default()
        };
        let mut h = hit(m, on, "damage");
        let amount = Amount {
            weapon: 1.0,
            ..Amount::default()
        };
        self.strike(m, on, amount, ctx, &mut h, now);
        self.show_hit(m, on, h);
    }

    /// The enemy a summon fights now, or None: the one it was told to attack, or else as its
    /// stance says. Assisting, it fights what its summoner fights; defending, or assisting with
    /// nothing to assist on, it fights what's fighting it or its summoner; passive, nothing.
    fn summon_target(&mut self, m: i64, now: Time) -> Option<i64> {
        let s = self.summoned(m)?.clone();
        let owner_at = self.units.get(&s.owner)?.body.at;
        let (continent, mind_target) = {
            let u = self.units.get(&m)?;
            (u.body.continent.clone(), u.mob.as_ref()?.mind.target)
        };
        let fair = |cm: &Self, t: i64| {
            let Some(v) = cm.unit(t, "") else {
                return false;
            };
            cm.enemies(t, m)
                && !cm.dead(t)
                && v.health > 0.0
                && v.body.continent == continent
                && distance(v.body.at, owner_at) <= SUMMON_FIGHT_FT
                && !cm.untargetable(t, now)
                && !cm.hidden(m, t, now)
        };
        if s.attack != 0 {
            if fair(self, s.attack) {
                return Some(s.attack);
            }
            if let Some(s) = self.summoned_mut(m) {
                s.attack = 0;
            }
        }
        if s.obeys && s.stance == "passive" {
            return None;
        }
        if s.stance == "assist" || !s.obeys {
            let t = self.owner_target(s.owner, now);
            if fair(self, t) {
                return Some(t);
            }
        }
        if fair(self, mind_target) && self.fighting(mind_target, s.owner, m) {
            return Some(mind_target); // it keeps to what it's fighting
        }
        let at = self.units[&m].body.at;
        let mut found: Option<(i64, f64)> = None;
        for e in self.mob_ids() {
            if fair(self, e) && self.fighting(e, s.owner, m) {
                let gap = distance(at, self.units[&e].body.at);
                if found.is_none_or(|(_, g)| gap < g) {
                    found = Some((e, gap));
                }
            }
        }
        found.map(|(e, _)| e)
    }

    /// The enemy a summoner's fighting: what it's swinging at, or else what it last hurt, lately.
    fn owner_target(&self, o: i64, now: Time) -> i64 {
        let Some(u) = self.units.get(&o) else {
            return 0;
        };
        if let Some(d) = &u.mob {
            if d.mind.mode == "fight" {
                return d.mind.target;
            }
            return 0;
        }
        let Some(f) = &u.fighter else {
            return 0;
        };
        if f.attacking != 0 {
            return f.attacking;
        }
        if now.sub(f.harmed_at) < HARMED_LASTS {
            return f.harmed;
        }
        0
    }

    /// Whether an enemy mob is fighting a summoner or its summon.
    fn fighting(&self, t: i64, owner: i64, m: i64) -> bool {
        let Some(e) = self.mob_of(t) else {
            return false;
        };
        if e.mind.mode != "fight" {
            return false;
        }
        e.mind.threat.contains_key(&owner)
            || e.mind.threat.contains_key(&m)
            || e.mind.target == owner
            || e.mind.target == m
    }

    /// Whether a stealthed enemy is hidden from a summon.
    fn hidden(&self, m: i64, t: i64, now: Time) -> bool {
        self.units.get(&t).is_some_and(stealthed) && self.shade(m, t, false, now) != SHADE_SEEN
    }

    /// Has a summon with no one to fight follow its summoner, stay, or go where it was told.
    fn summon_idle(&mut self, m: i64, dt: f64, now: Time) {
        let Some(s) = self.summoned(m).cloned() else {
            return;
        };
        let speed = RUN_FT * self.mob_speed(m);
        match s.order.as_str() {
            "stay" => {
                if self.walk(m, s.spot, speed, 1.0, "run", dt, now) {
                    let (at, yaw) = (self.units[&m].body.at, self.units[&m].body.yaw);
                    self.say(m, at, yaw, still(), now);
                }
            }
            "moveTo" => {
                if self.walk(m, s.spot, speed, 1.0, "run", dt, now)
                    && let Some(s) = self.summoned_mut(m)
                {
                    s.order = "stay".to_string();
                }
            }
            _ => {
                let Some(o) = self.units.get(&s.owner) else {
                    return;
                };
                let (o_continent, o_at, o_yaw, o_gait) = (
                    o.body.continent.clone(),
                    o.body.at,
                    o.body.yaw,
                    o.body.mv.gait.clone(),
                );
                let nth = self
                    .summons_of(s.owner, &[])
                    .iter()
                    .position(|&x| x == m)
                    .unwrap_or(0);
                let to = self.beside_owner(s.owner, nth);
                let (at, continent) = (self.units[&m].body.at, self.units[&m].body.continent.clone());
                if o_continent != continent || distance(at, o_at) > SUMMON_CATCH_FT {
                    self.catch_up(m, to, now);
                    return;
                }
                if horizontal(at, to) < 1.0 {
                    self.say(m, at, o_yaw, still(), now);
                    return;
                }
                let (mut speed, mut gait) = (speed, "run");
                if o_gait == "walk" && distance(at, o_at) < 2.0 * SUMMON_FOLLOW_FT {
                    (speed, gait) = (WALK_FT, "walk");
                }
                if distance(at, o_at) > 3.0 * SUMMON_FOLLOW_FT {
                    speed *= 1.3; // it catches up
                }
                self.walk(m, to, speed, 0.5, gait, dt, now);
            }
        }
    }

    /// Puts a summon that's fallen far behind beside its summoner, on its continent. It goes after
    /// the other mobs, as it's taken off the layer and put back.
    fn catch_up(&mut self, m: i64, at: [f64; 3], now: Time) {
        let Some(owner) = self.summoned(m).map(|s| s.owner) else {
            return;
        };
        let Some((continent, yaw)) = self
            .units
            .get(&owner)
            .map(|o| (o.body.continent.clone(), o.body.yaw))
        else {
            return;
        };
        if let Some(u) = self.units.get(&m) {
            let seen = Seen {
                id: m,
                player: false,
                continent: &u.body.continent,
                at: u.body.at,
            };
            self.state.remove_summon(&seen);
        }
        self.mob_order.retain(|&o| o != m);
        self.mob_order.push(m);
        if let Some(u) = self.units.get_mut(&m) {
            u.body.continent = continent;
            u.body.at = at;
            u.body.yaw = yaw;
            if let Some(d) = u.mob.as_mut() {
                d.mind.path = None;
            }
        }
        self.show_summon(m);
        if let Some(d) = self.mob_mut(m) {
            d.mind.said_at = now;
        }
    }

    /// Has a unit's summons, or those of its `units`, use an ability: at the caster's target if
    /// it's aimed at someone, as soon as each can.
    pub(crate) fn command(&mut self, u: i64, cast: u64, e: &Effect, now: Time) {
        let target = self.casts.get(&cast).map_or(0, |c| c.target);
        for m in self.summons_of(u, &e.units) {
            self.order(m, &e.ability, target, now);
        }
    }

    /// Tells a summon to use an ability on a target, now if it can or else as soon as it can, for
    /// a few seconds.
    fn order(&mut self, m: i64, ability: &str, target: i64, now: Time) {
        let known = self
            .units
            .get(&m)
            .and_then(|u| u.class())
            .is_some_and(|c| c.ability(ability).is_some());
        if !known {
            return;
        }
        let enemy = self.unit(target, "").is_some() && self.enemies(target, m);
        if let Some(s) = self.summoned_mut(m) {
            (s.queued, s.queued_on, s.queued_to) = (ability.to_string(), target, now.add(QUEUED_LASTS));
            if enemy {
                s.attack = target; // it fights what it was told to use it on
            }
        }
        self.use_queued(m, now);
    }

    /// Has a summon use the ability it was told to, if it can now, and says whether it did.
    fn use_queued(&mut self, m: i64, now: Time) -> bool {
        let Some(s) = self.summoned(m) else {
            return false;
        };
        if s.queued.is_empty() {
            return false;
        }
        let (queued, on, to) = (s.queued.clone(), s.queued_on, s.queued_to);
        if now.after(to) {
            if let Some(s) = self.summoned_mut(m) {
                s.queued = String::new();
            }
            return false;
        }
        let t = self.unit(on, "").map(|v| v.id);
        let target = self
            .units
            .get(&m)
            .and_then(|u| u.class())
            .and_then(|c| c.ability(&queued))
            .map(|a| a.target.clone());
        let gone = match &target {
            None => true,
            Some(kind) => t.is_none() && (kind == "enemy" || kind == "ally"),
        };
        if gone {
            if let Some(s) = self.summoned_mut(m) {
                s.queued = String::new();
            }
            return false;
        }
        if !self.try_ability(m, t.unwrap_or(m), &queued, now) {
            return false; // it goes on chasing what it was told to attack, and tries again
        }
        if let Some(s) = self.summoned_mut(m) {
            s.queued = String::new();
        }
        true
    }

    /// Has a unit's summons, or those of its `units`, do an effect in its place: each does it with
    /// its own numbers, at whoever the effect reached.
    pub(crate) fn by_summons(&mut self, u: i64, cast: u64, e: &Effect, on: i64, count: i64, now: Time) {
        let mut theirs = e.clone();
        theirs.source = String::new();
        for m in self.summons_of(u, &e.units) {
            let at = if on == u && e.affects != "self" {
                m // what reached the caster reaches each of them
            } else {
                on
            };
            self.land(m, cast, &theirs, at, count, now);
        }
    }

    /// Dismisses or sacrifices a unit's summons, the oldest first: `count` of them, or all, of its
    /// `units` if it says.
    pub(crate) fn consume_summons(&mut self, u: i64, cast: u64, e: &Effect, now: Time) {
        let mut out = self.summons_of(u, &e.units);
        if e.count > 0 {
            out.truncate(e.count as usize);
        }
        for &m in &out {
            self.dismiss(m, now);
            if let Some(per) = &e.per_stack {
                self.land_nested(u, cast, per, u, now);
            }
        }
        if out.is_empty() {
            let name = self
                .casts
                .get(&cast)
                .map(|c| c.ability.name.clone())
                .unwrap_or_default();
            self.debug_line(u, format!("{name}: no summons to consume"));
        }
    }

    /// The `stat` or `modify` effects of a summoner's statuses that are for this summon: those
    /// whose `source` is summons or both, and whose `units`, if any, include it.
    pub(crate) fn for_summons(&self, m: i64, kind: &str, ctx: Option<&HitContext>, now: Time) -> Vec<Mod> {
        let mut mods = Vec::new();
        let Some(s) = self.summoned(m) else {
            return mods;
        };
        let Some(o) = self.units.get(&s.owner) else {
            return mods;
        };
        for (key, held) in &o.statuses {
            for e in &held.def.effects {
                if e.r#type != kind
                    || (e.source != "summons" && e.source != "both")
                    || (!e.units.is_empty() && !e.units.contains(&s.def.id))
                {
                    continue;
                }
                let mut theirs = (**e).clone();
                theirs.source = String::new();
                if (kind == "stat" && !theirs.applies(ctx, key.from)) || !self.holds(o.id, e, ctx, now) {
                    continue;
                }
                mods.push(Mod {
                    effect: Arc::new(theirs).at_level(o.base.level),
                    stacks: self.times_counted(o.id, e, held.stacks, now),
                    spent: held.spent,
                    ..Mod::default()
                });
            }
        }
        mods
    }

    /// The summons a unit has out that obey it, or just the one with id `pet` if it's not 0.
    fn obeying(&self, u: i64, pet: i64) -> Vec<i64> {
        self.summons_of(u, &[])
            .into_iter()
            .filter(|&m| self.summoned(m).is_some_and(|s| s.obeys) && (pet == 0 || m == pet))
            .collect()
    }

    /// Tells a player the summons that obey it, for its pet bar.
    pub(crate) fn tell_pets(&mut self, u: i64, now: Time) {
        if !self.units.get(&u).is_some_and(|v| v.player) {
            return;
        }
        let mut pets = Vec::new();
        for m in self.obeying(u, 0) {
            let Some(s) = self.summoned(m) else {
                continue;
            };
            let mut shown = ShownPet {
                id: m,
                unit: s.def.id.clone(),
                name: s.def.name.clone(),
                stance: s.stance.clone(),
                order: s.order.clone(),
                abilities: s.def.abilities.clone(),
                autocast: Vec::new(),
                until: 0.0,
            };
            for id in &s.def.abilities {
                if s.autocast.get(id).copied().unwrap_or(false) {
                    shown.autocast.push(id.clone());
                }
            }
            if !s.until.is_zero() {
                shown.until = (secs(s.until.sub(now)) * 10.0).round() / 10.0;
            }
            pets.push(shown);
        }
        self.send(u, &ServerMessage::Pets(PetsFromServer { pets }));
    }

    /// Does what a player tells the summons that obey it, or one of them (client.pet).
    pub fn pet_order(&mut self, u: i64, m: &PetFromClient, now: Time) {
        let pets = self.obeying(u, m.pet);
        if pets.is_empty() {
            self.refuse(u, "", "you have no pet");
            return;
        }
        let call_off = |s: &mut Summoned| {
            s.attack = 0;
            s.queued = String::new();
        };
        match m.order.as_str() {
            "attack" => {
                let continent = self
                    .units
                    .get(&u)
                    .map(|v| v.body.continent.clone())
                    .unwrap_or_default();
                let t = self.unit(m.target, &continent).map(|v| v.id);
                let ok = t.is_some_and(|t| self.enemies(t, u) && !self.dead(t) && !self.untargetable(t, now));
                let Some(t) = t.filter(|_| ok) else {
                    self.refuse(u, "", "you need an enemy targeted");
                    return;
                };
                for p in pets {
                    if let Some(s) = self.summoned_mut(p) {
                        s.attack = t;
                    }
                }
            }
            "follow" | "stay" | "moveTo" => {
                if m.order == "moveTo" && m.spot.is_none() {
                    self.refuse(u, "", "where to?");
                    return;
                }
                for p in pets {
                    let at = self.units[&p].body.at;
                    if let Some(d) = self.mob_mut(p) {
                        d.mind.path = None;
                        if let Some(s) = d.summon.as_mut() {
                            call_off(s);
                            s.order = m.order.clone();
                            match m.order.as_str() {
                                "stay" => s.spot = at,
                                "moveTo" => s.spot = m.spot.unwrap_or(at),
                                _ => {}
                            }
                        }
                    }
                }
            }
            "dismiss" => {
                for p in pets {
                    self.dismiss(p, now);
                }
                return;
            }
            "stance" => {
                if m.stance != "assist" && m.stance != "defensive" && m.stance != "passive" {
                    self.refuse(u, "", "no such stance");
                    return;
                }
                for p in pets {
                    if let Some(s) = self.summoned_mut(p) {
                        s.stance = m.stance.clone();
                        if m.stance == "passive" {
                            call_off(s);
                        }
                    }
                }
            }
            "autocast" | "use" => {
                let mut known = false;
                for p in pets {
                    if !self
                        .summoned(p)
                        .is_some_and(|s| s.def.abilities.contains(&m.ability))
                    {
                        continue;
                    }
                    known = true;
                    if m.order == "autocast" {
                        if let Some(s) = self.summoned_mut(p) {
                            s.autocast.insert(m.ability.clone(), m.on);
                        }
                    } else {
                        self.order(p, &m.ability, m.target, now);
                    }
                }
                if !known {
                    self.refuse(u, "", "your pet doesn't know that");
                    return;
                }
            }
            _ => {
                self.refuse(u, "", "no such order");
                return;
            }
        }
        self.tell_pets(u, now);
    }

    /// What's kept of a unit's summons that stay, those out and those away, to come back with it.
    pub fn staying(&self, u: i64) -> Vec<KeptSummon> {
        let mut out = self
            .units
            .get(&u)
            .and_then(|v| v.fighter.as_ref())
            .map(|f| f.away.clone())
            .unwrap_or_default();
        for m in self.summons_of(u, &[]) {
            if self.summoned(m).is_some_and(|s| s.until.is_zero()) {
                out.push(self.kept_of(m));
            }
        }
        out
    }

    /// What's kept of a summon that stays.
    fn kept_of(&self, m: i64) -> KeptSummon {
        let Some(u) = self.units.get(&m) else {
            return KeptSummon::default();
        };
        let Some(s) = summon_of(u) else {
            return KeptSummon::default();
        };
        KeptSummon {
            unit: s.def.id.clone(),
            ability: s.ability.clone(),
            obeys: s.obeys,
            health: (u.health / u.max_health.max(1.0) * 1000.0).round() / 1000.0,
            stance: s.stance.clone(),
            autocast: s
                .def
                .abilities
                .iter()
                .filter(|id| s.autocast.get(*id).copied().unwrap_or(false))
                .cloned()
                .collect(),
        }
    }

    /// Takes a unit's summons out of combat as it goes: those that stay wait to come back with it.
    pub fn put_away(&mut self, u: i64, now: Time) {
        let away = self.staying(u);
        let Some(f) = self.units.get_mut(&u).and_then(|v| v.fighter.as_mut()) else {
            return;
        };
        f.away = away;
        self.dismiss_all(u, now);
    }

    /// Brings back a player's summons that stay, once it's alive and here again, with the health
    /// they had. Those its class no longer has are gone.
    pub(crate) fn bring_back(&mut self, u: i64, now: Time) {
        let Some(v) = self.units.get(&u) else {
            return;
        };
        let Some(f) = &v.fighter else {
            return;
        };
        let Some(class) = f.class.clone() else {
            return;
        };
        if f.away.is_empty()
            || !self.present(u)
            || self.dead(u)
            || v.health <= 0.0
            || self.falling.contains(&u)
        {
            return;
        }
        let away = std::mem::take(
            &mut self
                .units
                .get_mut(&u)
                .and_then(|v| v.fighter.as_mut())
                .expect("a fighter")
                .away,
        );
        for kept in away {
            let Some(def) = class.unit(&kept.unit) else {
                continue;
            };
            let m = self.make_summon(u, Arc::new(def.clone()), kept.obeys, now);
            if let Some(s) = self.summoned_mut(m) {
                s.ability = kept.ability.clone();
                if !kept.stance.is_empty() {
                    s.stance = kept.stance.clone();
                }
                if !kept.autocast.is_empty() {
                    s.autocast = kept.autocast.iter().map(|id| (id.clone(), true)).collect();
                }
            }
            if let Some(v) = self.units.get_mut(&m) {
                v.health = (v.max_health * kept.health).round().max(1.0);
            }
            self.show_summon(m);
        }
        self.tell_pets(u, now);
    }
}

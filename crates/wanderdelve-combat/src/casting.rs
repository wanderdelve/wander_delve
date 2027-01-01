//! Using abilities: checking a use, paying for it, casts and channels, and what lands when
//! (casting.go).

use std::sync::Arc;

use serde::Serialize;
use serde::de::DeserializeOwned;
use tracing::warn;
use wanderdelve_protocol::messages::{ServerMessage, StoppedFromServer, UsedFromServer};
use wanderdelve_rules::combat::{
    Ability, Cost, Effect, GCD_SECONDS, HOMEWARD_ID, LOWEST_GCD, Mod, STEALTH_ID, all, blocked, class_for,
    max_resource,
};

use crate::combat::{
    CANT_SEE, Combat, MAX_CAST_DEPTH, Run, STRIKE_DELAY, UsingUp, cast_of, cooldown_key, distance, facing,
    live, moving_now,
};
use crate::effect_areas::EffectShape;
use crate::facts::{melee_reach, range_reach};
use crate::hits::schools_of;
use crate::state::CombatState;
use crate::time::{Time, seconds};
use crate::triggers::{Event, status_event};
use crate::unit::{Casting, Fighter, Unit, Use};

/// A value as another type with the same JSON, for the protocol's copies of class types.
pub(crate) fn as_protocol<T: Serialize, U: DeserializeOwned + Default>(t: &T) -> U {
    serde_json::to_value(t)
        .ok()
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

/// The creature type a unit counts as: a player's is humanoid.
pub(crate) fn creature_type_of(u: &Unit) -> &str {
    if u.player {
        "humanoid"
    } else {
        &u.body.creature_type
    }
}

/// Whether a unit is one of these creature types, as an ability or effect with `creatureTypes`
/// needs. No types means any, and a unit of no type is none of them.
pub(crate) fn of_types(u: &Unit, types: &[String]) -> bool {
    types.is_empty() || types.iter().any(|t| t == creature_type_of(u))
}

/// Why an ability won't go on a unit of another creature type.
pub(crate) fn wrong_type(u: &Unit) -> String {
    let kind = creature_type_of(u);
    if kind.is_empty() {
        return "you can't use that on that".to_string();
    }
    if kind.starts_with(['a', 'e', 'i', 'o', 'u']) {
        return format!("you can't use that on an {kind}");
    }
    format!("you can't use that on a {kind}")
}

/// Whether a spot and the rest are all numbers.
fn finite(at: [f64; 3]) -> bool {
    at.iter().all(|v| v.is_finite())
}

/// Whether an ability brings someone back to life.
fn raises(a: &Ability) -> bool {
    a.effects.iter().any(|e| e.r#type == "resurrect")
}

fn needs_facing(a: &Ability) -> bool {
    a.facing.unwrap_or(a.target == "enemy")
}

/// The cost that spends health, not a resource.
pub(crate) const HEALTH: &str = "health";

/// What a health cost takes: its percent of the most health, and its amount.
fn health_cost(v: &crate::unit::Unit, cost: &Cost) -> f64 {
    cost.amount + cost.percent / 100.0 * v.max_health
}

/// What a cost takes at least.
pub(crate) fn cost_of(f: &Fighter, cost: &Cost) -> f64 {
    if cost.percent <= 0.0 {
        return cost.amount;
    }
    for r in f.own_resources() {
        if r.key == cost.resource {
            return max_resource(&r, f.level) * cost.percent / 100.0;
        }
    }
    0.0
}

/// What a use takes of a cost, which can be more than the least it needs.
fn spend_for(f: &Fighter, a: &Ability, cost: &Cost) -> f64 {
    let least = cost_of(f, cost);
    let have = f.resources.get(&cost.resource).copied().unwrap_or(0.0);
    if cost.all {
        return have;
    }
    if cost.up_to > 0.0 || a.spends_up_to > 0.0 {
        return least.max(have.min(cost.up_to.max(least) + a.spends_up_to));
    }
    least
}

/// The least a cost needs and what a use would take of it, for the ability's numbers.
pub(crate) fn spend_for_numbers(f: &Fighter, a: &Ability, cost: &Cost) -> (f64, f64) {
    (cost_of(f, cost), spend_for(f, a, cost))
}

/// Notes what a use would spend, for the ability's numbers.
pub(crate) fn count_spent_for_numbers(least: f64, c: &mut Casting, cost: &Cost, spent: f64) {
    count_spent(least, c, cost, spent);
}

/// Notes how many points a use spent, for what goes by that, and how far past the least its
/// open-ended cost went, as a share.
fn count_spent(least: f64, c: &mut Casting, cost: &Cost, spent: f64) {
    let a = &c.ability;
    let open = cost.all || cost.up_to > 0.0 || a.spends_up_to > 0.0;
    if open && !c.spent_open {
        c.spent = 0.0;
        c.spent_open = true;
    }
    if open || !c.spent_open {
        c.spent += spent;
    }
    if !open {
        return;
    }
    let top = cost.up_to.max(least) + a.spends_up_to;
    if top > least {
        c.extra = ((spent - least) / (top - least)).min(1.0);
    }
}

/// Whether an effect lands when a projectile arrives, as the client's timeline has it.
pub(crate) fn arrives(a: &Ability, e: &Effect) -> bool {
    a.speed > 0.0 && e.affects == "target" && (a.target == "enemy" || a.target == "ally")
}

/// Whether a school an ability's in is locked out.
pub(crate) fn locked_out(f: &Fighter, a: &Ability, now: Time) -> bool {
    schools_of("", &[], Some(a))
        .iter()
        .any(|school| f.lockouts.get(school).is_some_and(|t| t.after(now)))
}

impl<S: CombatState> Combat<S> {
    /// Starts the ability a player or mob asks for, or says why it can't.
    pub fn use_ability(&mut self, u: i64, m: &Use) -> bool {
        self.use_then(u, m, None)
    }

    /// use_ability, spending `paid` as the cast lets go, which stops it when there's none left.
    pub fn use_then(&mut self, u: i64, m: &Use, paid: Option<crate::consumables::UseUp>) -> bool {
        if !self.casts_now(self.uref(u)) {
            return false;
        }
        if m.ability == STEALTH_ID {
            let key = crate::StatusKey::new(STEALTH_ID, u);
            if self.units.get(&u).is_some_and(|v| v.statuses.contains_key(&key)) {
                self.take_off(u, &key); // using it again ends it, whatever its cooldown
                return true;
            }
        }
        let now = self.now();
        let (ability, target) = match self.check(u, m, now) {
            Ok(found) => found,
            Err(why) => {
                if paid.is_none() && self.hold(u, m, &why, now) {
                    self.debug_line(u, format!("{}: waits: {why}", m.ability));
                    return false;
                }
                self.debug_line(u, format!("{}: refused: {why}", m.ability));
                self.refuse(u, &m.ability, &why);
                return false;
            }
        };
        self.state.acted(u, "you used an ability");
        self.break_statuses(
            u,
            "action",
            Some(&|s| s.kept_by.as_ref().is_some_and(|k| k.keeps(&ability))),
        );
        if !ability.keeps_stealth {
            self.unstealth(u, "action", now);
        }
        let gcd = ability.gcd.unwrap_or(GCD_SECONDS);
        let class_id = self
            .units
            .get(&u)
            .and_then(|v| v.class())
            .map(|c| c.id.clone())
            .unwrap_or_default();
        if gcd > 0.0
            && let Some(f) = self.units.get_mut(&u).and_then(|v| v.fighter.as_mut())
        {
            f.gcd_until = now.add(seconds(gcd));
        }
        self.tell_of(
            u,
            &ServerMessage::Used(UsedFromServer {
                id: u,
                class: class_for(&class_id, &ability.id),
                ability: ability.id.clone(),
                target,
                spot: m.spot,
                gcd,
                cast_time: ability.cast_time,
                channel: ability.channel.as_ref().map(as_protocol),
                cost: ability.cost.iter().map(as_protocol).collect(),
                school: ability.school.clone(),
                schools: ability.schools.clone(),
                animation: ability.animation.clone(),
            }),
        );
        if ability.range.melee && ability.target == "enemy" {
            self.start_attacking(u, target);
        }
        let mut c = Casting::new(ability.clone(), target, m.spot);
        c.release = now.add(seconds(ability.cast_time));
        c.channel = ability.channel.is_some();
        c.paid = paid;
        c.ends = c.release;
        if let Some(ch) = &ability.channel {
            c.ends = c.release.add(seconds(ch.duration));
        }
        let key = self.keep_cast(c);
        if ability.cast_time > 0.0 {
            if let Some(f) = self.units.get_mut(&u).and_then(|v| v.fighter.as_mut()) {
                f.cast = Some(key);
            }
            return true;
        }
        self.release(u, key, now);
        true
    }

    /// The ability a use of this one comes to: a `modify`'s `becomes` can turn it into another.
    pub(crate) fn in_force(&self, u: i64, a: &Ability, now: Time) -> Ability {
        let Some(class) = self.units.get(&u).and_then(|v| v.class()) else {
            return a.clone();
        };
        for m in self.modifiers_of(u, now) {
            let e = &m.effect;
            if !e.becomes.is_empty()
                && e.picks(a)
                && self.holds(u, e, None, now)
                && let Some(to) = class.ability(&e.becomes)
            {
                return to.clone();
            }
        }
        a.clone()
    }

    /// Does a `castAbility`: another of the class's abilities, at once.
    pub(crate) fn cast_now(&mut self, u: i64, cast: u64, e: &Effect, on: i64, now: Time) {
        let Some(c) = self.casts.get(&cast) else {
            return;
        };
        let (depth, spot, from) = (c.depth, c.spot, c.ability.clone());
        let Some(f) = self.units.get(&u).and_then(|v| v.fighter.as_ref()) else {
            return;
        };
        let Some(class) = f.class.clone() else {
            return;
        };
        if depth >= MAX_CAST_DEPTH || f.level < e.level {
            return;
        }
        let Some(found) = class.ability(&e.ability) else {
            warn!(
                "character {u}: ability {} casts one its class hasn't got: {}",
                from.id, e.ability
            );
            return;
        };
        let mut a = (*self.resolved(u, found, now)).clone();
        if e.strength != 0.0 && e.strength != 1.0 {
            for each in &mut a.effects {
                each.amount = each.amount.grown(e.strength);
            }
        }
        if e.free {
            a.cost = Vec::new();
        }
        let why = self.affordable(u, &a, on, now);
        if !why.is_empty() {
            self.debug_line(u, format!("{}: {}: {why}", from.name, a.name));
            return;
        }
        let a = Arc::new(a);
        let mut inner = Casting::new(a.clone(), on, spot);
        inner.depth = depth + 1;
        for cost in &a.cost {
            if !self.cost_counts(u, cost, on, now) {
                continue;
            }
            let Some(f) = self.units.get_mut(&u).and_then(|v| v.fighter.as_mut()) else {
                return;
            };
            let spent = spend_for(f, &a, cost);
            *f.resources.entry(cost.resource.clone()).or_insert(0.0) -= spent;
            f.res_changed = true;
            let least = cost_of(f, cost);
            count_spent(least, &mut inner, cost, spent);
        }
        inner.spent = self.counted_spent(u, &inner);
        self.tell_of(
            u,
            &ServerMessage::Used(UsedFromServer {
                id: u,
                class: class_for(&class.id, &a.id),
                ability: a.id.clone(),
                target: on,
                spot,
                school: a.school.clone(),
                schools: a.schools.clone(),
                animation: a.animation.clone(),
                ..UsedFromServer::default()
            }),
        );
        let key = self.keep_cast(inner);
        self.land_which(u, key, now, &|_, _| true);
    }

    /// The `modify` effects that count for a unit right now. What it gained last goes last, so
    /// with several `overrides` it wins; ties go by id, then by who put it on.
    pub(crate) fn modifiers_of(&self, v: i64, now: Time) -> Vec<Mod> {
        let Some(unit) = self.units.get(&v) else {
            return Vec::new();
        };
        let mut held: Vec<_> = unit.statuses.iter().collect();
        held.sort_by(|a, b| {
            a.1.since
                .cmp(&b.1.since)
                .then(a.0.id.cmp(&b.0.id))
                .then(a.0.from.cmp(&b.0.from))
        });
        let mut mods = Vec::new();
        let holds = self.holding(v, None, now);
        let level = unit.base.level;
        for (_, each) in held {
            for e in &each.def.effects {
                // One judged on a target counts as its ability lands (target_modifiers).
                if e.r#type == "modify" && !e.about_target() && holds(e) {
                    mods.push(Mod {
                        effect: e.at_level(level),
                        stacks: self.times_counted(v, e, each.stacks, now),
                        ..Mod::default()
                    });
                }
            }
        }
        mods.extend(self.for_summons(v, "modify", None, now)); // a summon's, from its summoner's statuses
        mods
    }

    /// The `modify` effects judged on a target that hold for this one, about this ability, with
    /// the holder's mastery.
    pub(crate) fn target_modifiers(&mut self, u: i64, on: i64, a: &Ability, now: Time) -> Vec<Mod> {
        let Some(unit) = self.units.get(&u) else {
            return Vec::new();
        };
        let level = unit.base.level;
        let mut found = Vec::new();
        for held in unit.statuses.values() {
            for e in &held.def.effects {
                if e.about_target() && e.picks(a) {
                    found.push((e.clone(), held.stacks));
                }
            }
        }
        if found.is_empty() {
            return Vec::new();
        }
        let facts = self.facts(u, on, now);
        let mastery = self.stats_of(u, None, now).mastery_percent();
        let mut mods = Vec::new();
        for (e, stacks) in found {
            if wanderdelve_rules::combat::all(&e.when, &facts).is_some()
                || (e.chance > 0.0 && (self.roll)() >= e.chance)
            {
                continue;
            }
            mods.push(Mod {
                stacks: self.times_counted(u, &e, stacks, now),
                effect: e.at_level(level),
                mastery,
                ..Mod::default()
            });
        }
        mods
    }

    /// An ability as this unit would use it now.
    pub(crate) fn resolved(&mut self, u: i64, a: &Ability, now: Time) -> Arc<Ability> {
        let mut mods = self.modifiers_of(u, now);
        let sheet = self.stats_of(u, None, now);
        let mastery = sheet.mastery_percent();
        for m in &mut mods {
            m.mastery = mastery;
        }
        let mut out = a.clone();
        if !mods.is_empty()
            && let Some(class) = self.units.get(&u).and_then(|v| v.class()).cloned()
        {
            out = class.resolve(a, &mods, mastery, &mut *self.roll).into_owned();
        }
        if sheet.haste() == 0.0 {
            return Arc::new(out);
        }
        let base = out.clone();
        if base.cooldown_hasted {
            out.cooldown = sheet.hasted(base.cooldown);
        }
        out.cast_time = sheet.hasted(base.cast_time);
        if let Some(ch) = &mut out.channel
            && ch.hasted.unwrap_or(true)
        {
            ch.duration = sheet.hasted(ch.duration);
        }
        let mut gcd = base.gcd.unwrap_or(GCD_SECONDS);
        if gcd > 0.0 && base.gcd_hasted.unwrap_or(true) {
            gcd = sheet.hasted_gcd(gcd).max(LOWEST_GCD);
            out.gcd = Some(gcd);
        }
        Arc::new(out)
    }

    /// Whether a unit can use an ability now: the ability and its target, or why not.
    pub(crate) fn check(&mut self, u: i64, m: &Use, now: Time) -> Result<(Arc<Ability>, i64), String> {
        let ability = self.ready(u, m, now)?;
        let (target, at) = self.aim(u, &ability, m, now)?;
        let Some(at) = at else {
            let why = self.unmet(u, &ability, 0, now);
            if !why.is_empty() {
                return Err(why);
            }
            return Ok((ability, 0));
        };
        let why = self.reachable(u, &ability, target, at);
        if !why.is_empty() {
            return Err(why);
        }
        let why = self.unmet(u, &ability, target, now);
        if !why.is_empty() {
            return Err(why);
        }
        Ok((ability, target))
    }

    /// The ability a use asks for as the unit's statuses change it, or why it can't use it now,
    /// whoever it's aimed at.
    fn ready(&mut self, u: i64, m: &Use, now: Time) -> Result<Arc<Ability>, String> {
        let Some(unit) = self.units.get(&u) else {
            return Err("you have no class".into());
        };
        let Some(f) = unit.fighter.as_ref() else {
            return Err("you have no class".into());
        };
        let Some(class) = f.class.clone() else {
            return Err("you have no class".into());
        };
        let found = class.ability(&m.ability);
        let Some(found) = found
            .filter(|a| class.knows(a, f.level, &f.build) && !(a.by_quest && !f.learned.contains(&a.id)))
        else {
            return Err("you don't know that".into());
        };
        let forced = self.in_force(u, found, now);
        let ability = self.resolved(u, &forced, now);
        let unit = &self.units[&u];
        let f = unit.fighter.as_ref().expect("a fighter");
        if f.cast.is_some() && !ability.while_casting {
            return Err("you're busy".into());
        }
        let gcd = ability.gcd.unwrap_or(GCD_SECONDS);
        if gcd > 0.0 && now.before(f.gcd_until) {
            return Err("not ready yet".into());
        }
        let charges = ability.charges.max(1) as usize;
        if !ability.ignores.iter().any(|i| i == "cooldown")
            && live(
                f.cooldowns.get(&cooldown_key(&ability)).map_or(&[][..], |v| v),
                now,
            )
            .len()
                >= charges
        {
            return Err("not ready yet".into());
        }
        let why = blocked(&self.controls_on(u), &ability);
        if !why.is_empty() {
            return Err(why.into());
        }
        if locked_out(f, &ability, now) {
            return Err("that school is locked out".into());
        }
        let why = self.affordable(u, &ability, m.target, now);
        if !why.is_empty() {
            return Err(why);
        }
        let waits = ability.cast_time > 0.0 || ability.channel.is_some();
        if waits && !ability.cast_while_moving && moving_now(&self.units[&u].body.mv) {
            return Err("you can't do that while moving".into());
        }
        Ok(ability)
    }

    /// Who and where a use goes. An ability with no target has no spot. One for an ally goes on
    /// the user when no ally is targeted.
    fn aim(&self, u: i64, ability: &Ability, m: &Use, now: Time) -> Result<(i64, Option<[f64; 3]>), String> {
        if ability.target == "ground" {
            return match m.spot {
                Some(spot) if finite(spot) => Ok((0, Some(spot))),
                _ => Err("you need to pick a spot".into()),
            };
        }
        if ability.target != "enemy" && ability.target != "ally" && ability.target != "any" {
            return Ok((0, None));
        }
        if raises(ability) {
            return self.aim_at_fallen(u, m.target);
        }
        let continent = self.units[&u].body.continent.clone();
        let mut t = self.unit(m.target, &continent).map(|t| t.id);
        // to a player or summon, mobs are enemies; to a mob, the other way round; a faction's as
        // standing says
        let enemy = t.is_some_and(|t| self.enemies(t, u));
        if ability.target == "enemy" && !enemy {
            return Err("you need an enemy targeted".into());
        }
        if (ability.target == "ally" && enemy) || t.is_none() {
            t = Some(u);
        }
        let t = t.unwrap_or(u);
        if t != u && self.untargetable(t, now) {
            return Err("you can't target that".into());
        }
        let tu = &self.units[&t];
        if !of_types(tu, &ability.creature_types) {
            return Err(wrong_type(tu));
        }
        Ok((t, Some(tu.body.at)))
    }

    /// Who an ability that brings someone back to life goes on: a player lying dead, or a ghost's
    /// body, where it lies.
    fn aim_at_fallen(&self, u: i64, target: i64) -> Result<(i64, Option<[f64; 3]>), String> {
        let t = match self.unit(target, "") {
            Some(t) => Some(t.id),
            None => self.body_of(target),
        };
        let Some(t) = t.filter(|t| *t != u && self.units.get(t).is_some_and(|v| v.player) && self.dead(*t))
        else {
            return Err("you need a dead ally targeted".into());
        };
        let Some((continent, at)) = self.lies_at(t) else {
            return Err("you need a dead ally targeted".into());
        };
        if continent != self.units[&u].body.continent {
            return Err("out of range".into());
        }
        Ok((t, Some(at)))
    }

    /// Why a unit can't reach a spot with an ability: too far, too near, facing away, or out of
    /// sight.
    fn reachable(&self, u: i64, ability: &Ability, target: i64, at: [f64; 3]) -> String {
        let me = &self.units[&u];
        let gap = distance(me.body.at, at);
        let them = if target != u {
            self.unit(target, &me.body.continent)
        } else {
            None
        };
        let mut reach = 0.0;
        if ability.range.melee {
            reach = melee_reach(Some(me), them);
        } else if ability.range.feet > 0.0 {
            reach = range_reach(ability.range.feet, Some(me), them);
        }
        if (reach > 0.0 && gap > reach)
            || (ability.min_range > 0.0 && gap < range_reach(ability.min_range, Some(me), them))
        {
            return "out of range".into();
        }
        if needs_facing(ability) && !facing(me.body.at, me.body.yaw, at) {
            return "you're not facing it".into();
        }
        if target != u && !self.sees_to(u, at) {
            return CANT_SEE.into();
        }
        String::new()
    }

    /// What the ability needs that the fighter hasn't got.
    pub(crate) fn affordable(&self, u: i64, a: &Ability, target: i64, now: Time) -> String {
        let Some(f) = self.units.get(&u).and_then(|v| v.fighter.as_ref()) else {
            return String::new();
        };
        for cost in &a.cost {
            if !self.cost_counts(u, cost, target, now) {
                continue;
            }
            if cost.resource == HEALTH {
                if let Some(v) = self.units.get(&u)
                    && v.health - health_cost(v, cost) < (cost.floor / 100.0 * v.max_health).max(1.0)
                {
                    return "not enough health".into();
                }
                continue;
            }
            if f.resources.get(&cost.resource).copied().unwrap_or(0.0) < cost_of(f, cost) {
                return format!("not enough {}", cost.resource);
            }
        }
        String::new()
    }

    /// Whether a cost's conditions hold.
    fn cost_counts(&self, u: i64, cost: &Cost, target: i64, now: Time) -> bool {
        if cost.when.is_empty() {
            return true;
        }
        all(&cost.when, &self.facts(u, target, now)).is_none()
    }

    /// What a use counts as having spent, after what a `modify` says.
    pub(crate) fn counted_spent(&self, u: i64, c: &Casting) -> f64 {
        let a = &c.ability;
        if a.spent_as_max {
            let mut most: f64 = 0.0;
            if let Some(f) = self.units.get(&u).and_then(|v| v.fighter.as_ref()) {
                for r in f.own_resources() {
                    for cost in &a.cost {
                        if cost.resource == r.key {
                            most = most.max(self.pool(u, &r).max);
                        }
                    }
                }
            }
            return most;
        }
        if a.spent_as != 0.0 {
            return a.spent_as;
        }
        c.spent
    }

    /// Rolls an effect's `chance`, if it has one.
    pub(crate) fn chance_holds(&mut self, cast: u64, e: &Effect) -> bool {
        if e.chance.is_none() && e.chance_per_spent == 0.0 {
            return true;
        }
        let chance = e.chance.unwrap_or(1.0);
        let spent = self.casts.get(&cast).map_or(0.0, |c| c.spent);
        (self.roll)() < chance + e.chance_per_spent * spent
    }

    /// Takes what a channel costs each tick, and says whether it could.
    pub(crate) fn pay_for_tick(&mut self, u: i64, cast: u64, ticks: i64) -> bool {
        let Some(c) = self.casts.get(&cast) else {
            return false;
        };
        let a = c.ability.clone();
        let Some(ch) = &a.channel else {
            return true;
        };
        let mut owed: Vec<(String, f64)> = Vec::new();
        for cost in &a.cost {
            if cost.per_second > 0.0 {
                owed.push((
                    cost.resource.clone(),
                    cost.per_second * ch.duration / ticks as f64,
                ));
            }
        }
        if let Some(each) = &ch.cost_per_tick {
            owed.push((each.resource.clone(), each.amount));
        }
        let Some(f) = self.units.get_mut(&u).and_then(|v| v.fighter.as_mut()) else {
            return false;
        };
        for (resource, amount) in &owed {
            if f.resources.get(resource).copied().unwrap_or(0.0) < *amount {
                let why = format!("not enough {resource}");
                self.refuse(u, &a.id, &why);
                return false;
            }
        }
        for (resource, amount) in &owed {
            *f.resources.entry(resource.clone()).or_insert(0.0) -= amount;
            f.res_changed = true;
        }
        true
    }

    /// Lets go of a cast: it spends what the ability costs, starts its cooldown, and sets off
    /// what lands.
    pub(crate) fn release(&mut self, u: i64, key: u64, now: Time) {
        let Some(c) = self.casts.get_mut(&key) else {
            return;
        };
        c.released = true;
        let (a, target, channel) = (c.ability.clone(), c.target, c.channel);
        let mut why = self.affordable(u, &a, target, now);
        if why.is_empty() && !channel && a.target != "self" && !self.sees_cast(u, key) {
            why = CANT_SEE.to_string();
        }
        if why.is_empty()
            && let Some(paid) = self.casts.get(&key).and_then(|c| c.paid.clone())
            && !self.use_up(u, &paid)
        {
            why = "you no longer have it".to_string();
        }
        if !why.is_empty() {
            if let Some(f) = self.units.get_mut(&u).and_then(|v| v.fighter.as_mut())
                && f.cast == Some(key)
            {
                f.cast = None;
            }
            self.refuse(u, &a.id, &why);
            self.tell_of(u, &ServerMessage::Stopped(StoppedFromServer { id: u }));
            return;
        }
        let ctx = cast_of(&a);
        for cost in &a.cost {
            if !self.cost_counts(u, cost, target, now) {
                continue;
            }
            if cost.resource == HEALTH {
                let Some(v) = self.units.get(&u) else {
                    return;
                };
                let (n, health) = (health_cost(v, cost), v.health);
                self.set_health(u, health - n);
                if let Some(c) = self.casts.get_mut(&key) {
                    c.health_spent += n;
                }
                continue;
            }
            let Some(f) = self.units.get_mut(&u).and_then(|v| v.fighter.as_mut()) else {
                return;
            };
            let spent = spend_for(f, &a, cost);
            if spent == 0.0 {
                continue;
            }
            *f.resources.entry(cost.resource.clone()).or_insert(0.0) -= spent;
            f.res_changed = true;
            let least = cost_of(f, cost);
            if let Some(c) = self.casts.get_mut(&key) {
                count_spent(least, c, cost, spent);
            }
            if self.debugs(u) {
                let line = format!(
                    "{}: spent {} {}",
                    a.name,
                    wanderdelve_rules::gomath::format_g(spent),
                    cost.resource
                );
                self.debug_line(u, line);
            }
            self.fire(
                Event::new("spend", u, target)
                    .ctx(&ctx)
                    .amount(spent)
                    .resource(&cost.resource),
                now,
            );
        }
        let spent = match self.casts.get(&key) {
            Some(c) => self.counted_spent(u, c),
            None => 0.0,
        };
        if let Some(c) = self.casts.get_mut(&key) {
            c.spent = spent;
        }
        self.fire(Event::new("cast", u, target).ctx(&ctx), now);
        self.credit_act(u, &a, target);
        self.state.cast_on(u, &a, target);
        if a.cooldown > 0.0
            && let Some(f) = self.units.get_mut(&u).and_then(|v| v.fighter.as_mut())
        {
            let k = cooldown_key(&a);
            let mut spent = live(f.cooldowns.get(&k).map_or(&[][..], |v| v), now);
            let from = spent.last().copied().unwrap_or(now);
            spent.push(from.add(seconds(a.cooldown)));
            f.cooldowns.insert(k, spent);
            self.tell_cooldown(u, &a, now);
        }
        let used = self.used_by(u, &a);
        let me = self.uref(u);
        if channel {
            self.spend(u, &used, now);
            if let Some(f) = self.units.get_mut(&u).and_then(|v| v.fighter.as_mut()) {
                f.cast = Some(key);
            }
            let ch = a.channel.clone().unwrap_or_default();
            let ticks = ch.ticks.max(1);
            for n in 1..=ticks {
                let at = now.add(seconds(ch.duration * n as f64 / ticks as f64));
                self.after(
                    at,
                    Some(key),
                    Run::ChannelTick {
                        u: me,
                        cast: key,
                        ticks,
                    },
                );
            }
            self.after(
                now.add(seconds(ch.duration)),
                Some(key),
                Run::ChannelEnd { u: me, cast: key },
            );
            return;
        }
        if let Some(f) = self.units.get_mut(&u).and_then(|v| v.fighter.as_mut())
            && f.cast == Some(key)
        {
            f.cast = None;
        }
        if a.id == HOMEWARD_ID {
            self.state.send_home(u);
            return;
        }
        let mut strike = now;
        if a.range.melee {
            strike = now.add(STRIKE_DELAY);
        }
        let mut flight = strike;
        if a.speed > 0.0 {
            let (at, ok) = self.point_of(key, u);
            if ok {
                flight = strike.add(seconds(distance(self.units[&u].body.at, at) / a.speed));
            }
        }
        // What flies lands when it arrives; the rest as it's let go.
        self.after(strike, None, Run::LandAll { u: me, cast: key });
        self.after(flight, None, Run::LandArriving { u: me, cast: key });
        self.after(strike, None, Run::Spend { u: me, used });
    }

    /// Starts an ability's cooldown for a player, or starts it over, as if it had just been used.
    pub fn start_cooldown(&mut self, u: i64, ability: &str) {
        let now = self.now();
        let Some(f) = self.units.get_mut(&u).and_then(|v| v.fighter.as_mut()) else {
            return;
        };
        let Some(a) = f.class.as_ref().and_then(|c| c.ability(ability)).cloned() else {
            return;
        };
        f.cooldowns
            .insert(cooldown_key(&a), vec![now.add(seconds(a.cooldown))]);
        self.tell_cooldown(u, &a, now);
    }

    /// Lands an ability's effects, other than those flying if `leave_flying` says so.
    pub(crate) fn land_all(&mut self, u: i64, cast: u64, now: Time, leave_flying: bool) {
        self.land_which(u, cast, now, &|a, e| !leave_flying || !arrives(a, e));
    }

    pub(crate) fn land_arriving(&mut self, u: i64, cast: u64, now: Time) {
        self.land_which(u, cast, now, &|a, e| arrives(a, e));
    }

    /// Lands the effects `which` picks. It reads all their conditions first, so one effect can't
    /// change whether another lands: one button can start a status or end it.
    fn land_which(&mut self, u: i64, cast: u64, now: Time, which: &dyn Fn(&Ability, &Effect) -> bool) {
        let Some(c) = self.casts.get(&cast) else {
            return;
        };
        if !self.casts_now(self.uref(u)) && !c.last {
            return;
        }
        let (a, target) = (c.ability.clone(), c.target);
        let mut plan: Vec<(usize, i64, i64)> = Vec::new();
        for (i, e) in a.effects.iter().enumerate() {
            if !which(&a, e) {
                continue;
            }
            if e.r#type == "effectArea" {
                match all(&e.when, &self.facts(u, target, now)) {
                    None => self.place_effect_area(u, cast, e, now),
                    Some(failed) => {
                        let why = self.why(u, failed);
                        self.debug_line(u, format!("{}: effect area skipped: {why}", a.name));
                    }
                }
                continue;
            }
            let reached = self.reached(u, cast, e);
            if reached.is_empty() {
                self.debug_line(u, format!("{}: {} reached no one", a.name, e.r#type));
            }
            let count = reached.len() as i64;
            for on in reached {
                let Some(v) = self.units.get(&on) else {
                    continue;
                };
                if !of_types(v, &e.creature_types) {
                    let kind = match creature_type_of(v) {
                        "" => "creature of no type".to_string(),
                        k => k.to_string(),
                    };
                    self.debug_line(u, format!("{}: {} skipped: not on a {kind}", a.name, e.r#type));
                    continue;
                }
                let mut aim = target;
                if e.affects == "enemies" || e.affects == "allies" {
                    aim = on; // an effect area's conditions ask about each one it reaches
                }
                if let Some(failed) = all(&e.when, &self.facts_in_use(u, cast, aim, count, now)) {
                    let why = self.why(u, failed);
                    self.debug_line(u, format!("{}: {} skipped: {why}", a.name, e.r#type));
                    continue;
                }
                plan.push((i, on, count));
            }
        }
        for (i, on, count) in plan {
            let e = &a.effects[i];
            // How a hit went is only known once it's landed, so what asks about that waits till now.
            if e.when.iter().any(|w| !w.outcome.is_empty())
                && all(&e.when, &self.facts_in_use(u, cast, on, count, now)).is_some()
            {
                continue;
            }
            self.land(u, cast, e, on, count, now);
        }
    }

    /// Why a unit can't use an ability on a target, going by its `requires`.
    fn unmet(&self, u: i64, a: &Ability, target: i64, now: Time) -> String {
        if a.ignores.iter().any(|i| i == "requires") {
            return String::new();
        }
        match all(&a.requires, &self.facts(u, target, now)) {
            Some(failed) => self.why(u, failed),
            None => String::new(),
        }
    }

    /// The statuses that using an ability spends.
    fn used_by(&self, u: i64, a: &Ability) -> Vec<UsingUp> {
        let Some(unit) = self.units.get(&u) else {
            return Vec::new();
        };
        unit.statuses
            .iter()
            .filter(|(_, h)| h.def.consumed_by.as_ref().is_some_and(|c| c.matches(a)))
            .map(|(key, h)| UsingUp {
                key: key.clone(),
                serial: h.serial,
            })
            .collect()
    }

    /// Takes a use or stacks from statuses an ability used, unless they've been put on afresh
    /// since.
    pub(crate) fn spend(&mut self, u: i64, used: &[UsingUp], now: Time) {
        if !self.casts_now(self.uref(u)) {
            return;
        }
        for up in used {
            let Some(held) = self.units.get(&u).and_then(|v| v.statuses.get(&up.key)) else {
                continue;
            };
            if held.serial != up.serial {
                continue;
            }
            let snapshot = held.clone();
            self.fire(status_event("statusConsumed", u, &up.key, &snapshot), now);
            // Go's pointer still counts on the status it held, even if the trigger took it off.
            let live = self.still_holds(u, &up.key, up.serial);
            let n = snapshot.def.consumed_by.as_ref().map_or(0, |c| c.stacks);
            if n > 0 {
                let stacks = match self.held_mut(u, &up.key).filter(|_| live) {
                    Some(h) => {
                        h.stacks -= n;
                        h.stacks
                    }
                    None => snapshot.stacks - n,
                };
                if stacks > 0 {
                    if live {
                        self.status_changed(u, &up.key, now);
                    }
                    continue;
                }
            } else {
                let uses = match self.held_mut(u, &up.key).filter(|_| live) {
                    Some(h) => {
                        h.uses -= 1;
                        h.uses
                    }
                    None => snapshot.uses - 1,
                };
                if uses > 0 {
                    continue;
                }
            }
            if live {
                self.take_off(u, &up.key);
            }
            self.debug_line(u, format!("{} is used up", snapshot.def.name));
        }
    }

    /// Who an effect lands on.
    pub(crate) fn reached(&self, u: i64, cast: u64, e: &Effect) -> Vec<i64> {
        if e.r#type == "summon" || e.r#type == "command" || e.affects == "summons" {
            return vec![u]; // it's the caster's to do, to its own summons
        }
        let Some(c) = self.casts.get(&cast) else {
            return Vec::new();
        };
        match e.affects.as_str() {
            "self" => return vec![u],
            "target" => {
                let t = &c.ability.target;
                if t != "enemy" && t != "ally" && t != "any" {
                    return vec![u];
                }
                return match self.unit(c.target, "") {
                    Some(v) => vec![v.id],
                    None => Vec::new(),
                };
            }
            _ => {}
        }
        let Some(me) = self.units.get(&u) else {
            return Vec::new();
        };
        let mut center = me.body.at;
        if e.around == "ground"
            && let Some(spot) = c.spot
        {
            center = spot;
        } else if e.around == "target" {
            let (at, ok) = self.point_of(cast, u);
            if ok {
                center = at;
            }
        } else if e.around == "landing"
            && let Some(at) = self.landing(u, cast)
        {
            center = at;
        } else if e.around == "summon"
            && let Some(&first) = self.summons_of(u, &[]).first()
        {
            center = self.units[&first].body.at;
        }
        let mut way = [0.0; 2];
        if e.line {
            way = crate::effect_areas::line_way(me.body.yaw, c.spot, e, center);
        }
        let mut a = EffectShape {
            center,
            continent: me.body.continent.clone(),
            yaw: me.body.yaw,
            affects: e.affects.clone(),
            radius: e.radius,
            cone: e.cone,
            line: e.line,
            width: e.width,
            dir: way,
            most: e.max,
            prefers: e.prefers.clone(),
            from: u,
            foe: me.foe(),
            holding: e.holding.clone(),
            ..EffectShape::default()
        };
        if e.r#type != "move" {
            a.height = e.height;
        }
        if e.except_target {
            a.except = c.target;
        }
        if e.attacking == "target" {
            a.attacking = if c.target == 0 { i64::MIN } else { c.target }; // with no target, no one
        }
        self.in_effect_area(&a)
    }

    /// Ends what a unit's casting.
    pub fn stop_cast(&mut self, u: i64) {
        let Some(f) = self.units.get_mut(&u).and_then(|v| v.fighter.as_mut()) else {
            return;
        };
        let Some(key) = f.cast.take() else {
            return;
        };
        if let Some(c) = self.casts.get_mut(&key) {
            c.stopped = true;
        }
        self.tell_of(u, &ServerMessage::Stopped(StoppedFromServer { id: u }));
    }

    /// Ends a cast its caster has moved during, and the statuses that break on moving.
    pub fn interrupt_moving(&mut self, u: i64) {
        let Some(unit) = self.units.get(&u) else {
            return;
        };
        let moving = moving_now(&unit.body.mv);
        if let Some(key) = unit.fighter.as_ref().and_then(|f| f.cast)
            && self.casts.get(&key).is_some_and(|c| !c.ability.cast_while_moving)
            && moving
        {
            self.stop_cast(u);
        }
        if moving {
            self.break_statuses(u, "move", None);
            self.state.acted(u, "you moved");
        }
    }
}

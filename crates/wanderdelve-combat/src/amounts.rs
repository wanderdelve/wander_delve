//! What effects' amounts come to as they land, with what the fight has kept track of, and
//! absorbs, stores and spills (amounts.go).

use std::sync::Arc;

use wanderdelve_protocol::messages::HitFromServer;
use wanderdelve_rules::combat::{
    Ability, Amount, Effect, ExtraTargets, HitContext, PerCount, ShareOf, Status, StatusEffect, all, roll,
};

use crate::combat::{Combat, hit};
use crate::effect_areas::EffectShape;
use crate::hits::schools_of;
use crate::state::CombatState;
use crate::time::{Time, seconds, secs};
use crate::unit::{Casting, Held, StatusKey, Taken};

/// What an effect's amount comes to in this use, with what it spent.
pub(crate) fn amount_of(c: &Casting, e: &Effect, count: i64) -> Amount {
    let mut out = e.amount_for(count).spending(c.spent);
    let mut by = e.by_extra_spent;
    if c.ability.by_extra_spent != 0.0 {
        by = c.ability.by_extra_spent;
    }
    if by != 0.0 && c.extra > 0.0 {
        out = out.grown(1.0 + (by - 1.0) * c.extra);
    }
    out
}

/// What a status's periodic effects have left to do, at their plain amounts.
pub(crate) fn left_to_do(held: &Held, now: Time) -> f64 {
    if held.until.is_zero() {
        return 0.0;
    }
    let mut total = 0.0;
    for (i, e) in held.def.effects.iter().enumerate() {
        let period = held.def.period(e);
        if e.r#type != "periodic" || period <= 0.0 {
            continue;
        }
        let next = held
            .ticks
            .get(&i)
            .copied()
            .unwrap_or(held.since.add(seconds(period)));
        let gap = next.sub(now);
        if gap <= held.until.sub(now) {
            let ticks = 1 + (secs(held.until.sub(now) - gap) / period) as i64;
            total += ticks as f64 * (e.amount.min + e.amount.max) / 2.0 * held.stacks as f64;
        }
    }
    total
}

/// Whether a status's absorbs catch a hit of these schools.
pub(crate) fn absorbs_from(s: &Status, schools: &[String]) -> bool {
    for e in &s.effects {
        if e.r#type != "absorb" {
            continue;
        }
        if e.schools.is_empty() && e.school.is_empty() {
            return true;
        }
        if schools.contains(&e.school) || e.schools.iter().any(|s| schools.contains(s)) {
            return true;
        }
    }
    false
}

/// Whether an effect's amount follows the level curves: damage, healing and what a status is
/// given, such as an absorb's size, do, and resources don't.
pub(crate) fn grows(effect: &str) -> bool {
    effect == "damage" || effect == "heal" || effect == "status"
}

impl<S: CombatState> Combat<S> {
    /// What an effect's amount comes to as it lands on someone, with what the fight has kept
    /// track of counted.
    pub(crate) fn amount_for(&self, u: i64, cast: u64, e: &Effect, on: i64, count: i64, now: Time) -> Amount {
        let Some(c) = self.casts.get(&cast) else {
            return Amount::default();
        };
        let mut out = amount_of(c, e, count);
        if c.status.is_none() && grows(&e.r#type) {
            // a status's trigger is levelled as it fires
            out = out.levelled(self.level_scale(
                u,
                Some(&c.ability),
                wanderdelve_rules::combat::heals(&e.r#type, ""),
            ));
        }
        if e.split && count > 1 {
            out = out.grown(1.0 / count as f64);
        }
        if e.others > 0.0 && c.target != 0 && on != c.target {
            out = out.grown(e.others);
        }
        if let Some(pc) = &e.per_count {
            let n = self.counted(u, pc, on, now);
            if pc.add != 0.0 {
                out.min += pc.add * n;
                out.max += pc.add * n;
            } else {
                out = out.grown(n);
            }
        }
        self.worked(u, c, out, on, now)
    }

    /// Adds a `shareOf` to an amount, and grows it by missing health.
    pub(crate) fn worked(&self, u: i64, c: &Casting, mut a: Amount, on: i64, now: Time) -> Amount {
        if let Some(s) = a.share_of.take() {
            let mut n = s.share * self.share_base(u, c, &s, on, now);
            if s.max_of_health > 0.0
                && let Some(v) = self.units.get(&on)
            {
                n = n.min(s.max_of_health * v.max_health);
            }
            a.min += n;
            a.max += n;
        }
        if let Some(d) = a.by_distance_moved.take()
            && let Some(me) = self.units.get(&u)
        {
            let mut by = 1.0 + d.per_foot * me.last_moved;
            if d.up_to > 0.0 {
                by = by.min(d.up_to);
            }
            a = a.grown(by);
        }
        if let Some(m) = a.by_missing_health.take() {
            let mut who = on;
            match m.of.as_str() {
                "self" => who = u,
                "target" => {
                    let continent = self
                        .units
                        .get(&u)
                        .map(|u| u.body.continent.clone())
                        .unwrap_or_default();
                    if self.unit(c.target, &continent).is_some() {
                        who = c.target;
                    }
                }
                _ => {}
            }
            if let Some(w) = self.units.get(&who)
                && w.max_health > 0.0
            {
                a = a.grown(1.0 + (m.up_to - 1.0) * (1.0 - w.health / w.max_health));
            }
        }
        a
    }

    /// What a `shareOf` is a share of.
    fn share_base(&self, u: i64, c: &Casting, s: &ShareOf, on: i64, now: Time) -> f64 {
        match s.of.as_str() {
            "recentDamage" | "recentHealthLost" => {
                let who = if s.on == "target" { on } else { u };
                let Some(w) = self.units.get(&who) else {
                    return 0.0;
                };
                let within = |list: &[Taken]| -> f64 {
                    let mut total = 0.0;
                    for each in list {
                        if secs(now.sub(each.at)) <= s.seconds {
                            total += each.n;
                        }
                    }
                    total
                };
                if s.of == "recentHealthLost" {
                    return (within(&w.recent) - within(&w.recent_healed)).max(0.0); // net: what healing hasn't put back
                }
                within(&w.recent)
            }
            "stored" => c.status.as_ref().map_or(0.0, |s| s.stored),
            "statusLeft" => {
                let mut total = 0.0;
                let Some(v) = self.units.get(&on) else {
                    return 0.0;
                };
                for (key, held) in &v.statuses {
                    if key.from != u {
                        continue;
                    }
                    if !s.statuses.is_empty() && !s.statuses.contains(&key.id) {
                        continue;
                    }
                    if s.statuses.is_empty() && c.status.as_ref().is_none_or(|r| r.serial != held.serial) {
                        continue;
                    }
                    total += left_to_do(held, now);
                }
                total
            }
            "effect" => c.last_done,
            "healthSpent" => c.health_spent,
            // The main hand weapon's swing time, before haste, so what a swing gives can even out
            // across weapons.
            "weaponSpeed" => self.units.get(&u).map_or(0.0, |u| u.base.hand().speed),
            "casterMaxHealth" => self.units.get(&u).map_or(0.0, |u| u.max_health),
            // A summon's summoner's, or for anyone else, its own.
            "summonerMaxHealth" => {
                let of = self.summoned(u).map_or(u, |s| s.owner);
                self.units.get(&of).map_or(0.0, |u| u.max_health)
            }
            "unitMaxHealth" => {
                let continent = self
                    .units
                    .get(&u)
                    .map(|u| u.body.continent.clone())
                    .unwrap_or_default();
                self.unit(c.target, &continent).map_or(0.0, |t| t.max_health)
            }
            "maxResource" => {
                let Some(f) = self.units.get(&u).and_then(|u| u.fighter.as_ref()) else {
                    return 0.0;
                };
                for r in f.own_resources() {
                    if r.key == s.resource {
                        return self.pool(u, &r).max;
                    }
                }
                0.0
            }
            _ => 0.0,
        }
    }

    /// How many times a status's stat or modify counts: once a stack, times what its `perCount`
    /// counts on the holder, if it has one.
    pub(crate) fn times_counted(&self, v: i64, e: &StatusEffect, stacks: i64, now: Time) -> i64 {
        let Some(pc) = &e.per_count else {
            return stacks;
        };
        if !pc.resource.is_empty() && self.units.get(&v).is_none_or(|u| u.fighter.is_none()) {
            return stacks;
        }
        stacks * self.counted(v, pc, v, now).floor() as i64
    }

    /// What a `perCount` comes to.
    pub(crate) fn counted(&self, u: i64, c: &PerCount, on: i64, _now: Time) -> f64 {
        let weigh = |id: &str| -> f64 { c.weights.get(id).copied().unwrap_or(1.0) };
        let mut n = 0.0;
        let target = self.units.get(&on);
        if !c.status_stacks.is_empty() {
            if let Some(held) = target.and_then(|v| v.statuses.get(&StatusKey::new(&c.status_stacks, u))) {
                n = held.stacks as f64;
            }
        } else if c.statuses_from_me {
            if let Some(v) = target {
                for key in v.statuses.keys() {
                    if key.from == u {
                        n += weigh(&key.id);
                    }
                }
            }
        } else if !c.statuses_on_target.is_empty() {
            for id in &c.statuses_on_target {
                if target.is_some_and(|v| v.statuses.contains_key(&StatusKey::new(id, u))) {
                    n += weigh(id);
                }
            }
        } else if !c.resource.is_empty() {
            n = self
                .units
                .get(&u)
                .and_then(|u| u.fighter.as_ref())
                .and_then(|f| f.resources.get(&c.resource).copied())
                .unwrap_or(0.0);
        } else if !c.units_out.is_empty() {
            n = self.summons_of(u, &c.units_out).len() as f64;
        } else if !c.holders.is_empty() {
            let continent = self
                .units
                .get(&u)
                .map(|u| u.body.continent.clone())
                .unwrap_or_default();
            let key = StatusKey::new(&c.holders, u);
            for v in self.unit_ids() {
                if let Some(v) = self.units.get(&v)
                    && v.body.continent == continent
                    && v.statuses.contains_key(&key)
                {
                    n += 1.0;
                }
            }
        }
        if c.max > 0.0 {
            n = n.min(c.max);
        }
        n
    }

    /// What an effect says about crits, for the hit it's landing.
    pub(crate) fn crit_rules(&self, u: i64, e: &Effect, on: i64, ctx: &mut HitContext, now: Time) {
        ctx.always_crit = e.always_crit;
        ctx.scales_with_crit = e.scales_with_crit;
        ctx.crit_multiplier = e.crit_multiplier;
        if !e.always_crit_when.is_empty() && all(&e.always_crit_when, &self.facts(u, on, now)).is_none() {
            ctx.always_crit = true;
        }
    }

    /// Takes what a unit's absorbs catch out of a hit, and says what's left.
    pub(crate) fn soak(
        &mut self,
        on: i64,
        mut n: f64,
        schools: &[String],
        h: &mut HitFromServer,
        _now: Time,
    ) -> f64 {
        let Some(v) = self.units.get(&on) else {
            return n;
        };
        let mut keys: Vec<(StatusKey, Time)> = v
            .statuses
            .iter()
            .filter(|(_, held)| held.absorb > 0.0)
            .map(|(k, held)| (k.clone(), held.since))
            .collect();
        // What ends soonest goes first, so less of it's wasted.
        keys.sort_by_key(|k| k.1);
        for (key, _) in keys {
            let Some(held) = self.held_mut(on, &key) else {
                continue;
            };
            if n <= 0.0 || !absorbs_from(&held.def, schools) {
                continue;
            }
            let caught = n.min(held.absorb);
            held.absorb -= caught;
            n -= caught;
            h.absorbed += caught.round();
            if held.absorb <= 0.0 {
                self.take_off(on, &key);
            }
        }
        n
    }

    /// Sizes a status's absorb as it goes on: its own amount, or what applied it says.
    pub(crate) fn start_absorb(
        &mut self,
        u: i64,
        on: i64,
        key: &StatusKey,
        given: Option<&Amount>,
        now: Time,
    ) {
        let stats = self.stats_of(u, None, now);
        let Some(held) = self.units.get(&on).and_then(|v| v.statuses.get(key)) else {
            return;
        };
        let held = held.clone();
        let most = self.units.get(&on).map_or(0.0, |v| v.max_health);
        let mut has = false;
        let mut absorb = 0.0;
        for e in &held.def.effects {
            if e.r#type != "absorb" {
                continue;
            }
            has = true;
            let mut amount = e.amount.levelled(self.level_scale_of(u, &held, true));
            if e.amount == Amount::default()
                && let Some(given) = given
            {
                amount = given.clone();
            }
            let (n, _) = roll(&amount.on(most), &stats, false, &mut *self.roll);
            absorb += n;
        }
        let mut stored = None;
        if !has && let Some(given) = given {
            let (n, _) = roll(&given.on(most), &stats, false, &mut *self.roll);
            stored = Some(n);
        }
        if let Some(h) = self.held_mut(on, key) {
            h.absorb += absorb;
            if let Some(n) = stored {
                h.stored = n;
            }
        }
    }

    /// Adds to what `store` effects hold, for what doer has just done to `to`.
    pub(crate) fn keep_share(&mut self, doer: i64, to: i64, on: &str, n: f64, ctx: &HitContext) {
        let mut adds: Vec<(i64, StatusKey, f64)> = Vec::new();
        for v in self.unit_ids() {
            let Some(unit) = self.units.get(&v) else {
                continue;
            };
            for (key, held) in &unit.statuses {
                for e in &held.def.effects {
                    if e.r#type != "store" || e.on != on {
                        continue;
                    }
                    if e.from == "holder" && v != doer {
                        continue;
                    }
                    if e.from != "holder" && key.from != doer {
                        continue;
                    }
                    if e.from == "casterOnHolder" && v != to {
                        continue;
                    }
                    if !e.applies(Some(ctx), key.from) {
                        continue;
                    }
                    adds.push((v, key.clone(), e.share * n));
                }
            }
        }
        for (v, key, n) in adds {
            if let Some(held) = self.held_mut(v, &key) {
                held.stored += n;
            }
        }
    }

    /// Lands a share of a hit on others near whoever it hit: a status's or an ability's
    /// `extraTargets`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn spill(
        &mut self,
        u: i64,
        ability: &Arc<Ability>,
        e: &Effect,
        on: i64,
        center: [f64; 3],
        continent: &str,
        n: f64,
        count: i64,
        now: Time,
    ) {
        if let Some(x) = &ability.extra_targets {
            self.spill_onto(u, ability, e, on, center, continent, n, count, x, now);
        }
        for key in self.status_keys(u) {
            let Some(held) = self.units.get(&u).and_then(|v| v.statuses.get(&key)) else {
                continue;
            };
            let (serial, def) = (held.serial, held.def.clone());
            for se in &def.effects {
                let Some(x) = &se.spill else {
                    continue;
                };
                if se.r#type != "extraTargets"
                    || !self.spill_onto(u, ability, e, on, center, continent, n, count, x, now)
                    || !se.spends_stack
                {
                    continue;
                }
                let Some(held) = self.held_mut(u, &key).filter(|h| h.serial == serial) else {
                    continue;
                };
                held.stacks -= 1;
                if held.stacks <= 0 {
                    self.take_off(u, &key);
                } else {
                    self.status_changed(u, &key, now);
                }
            }
        }
    }

    /// Lands one `extraTargets`, and says whether it reached anyone.
    #[allow(clippy::too_many_arguments)]
    fn spill_onto(
        &mut self,
        u: i64,
        ability: &Arc<Ability>,
        e: &Effect,
        on: i64,
        center: [f64; 3],
        continent: &str,
        n: f64,
        count: i64,
        x: &ExtraTargets,
        now: Time,
    ) -> bool {
        if x.hit == "single" && count > 1 {
            return false;
        }
        if all(&x.when, &self.facts(u, on, now)).is_some() {
            return false;
        }
        let foe = self.units.get(&u).is_some_and(|u| u.foe());
        let mut others = Vec::new();
        for v in self.in_effect_area(&EffectShape {
            center,
            continent: continent.to_string(),
            affects: "enemies".to_string(),
            radius: x.radius,
            from: u,
            foe,
            ..EffectShape::default()
        }) {
            if v != on && (x.max == 0 || (others.len() as i64) < x.max) {
                others.push(v);
            }
        }
        if others.is_empty() {
            return false;
        }
        let share = x.share * wanderdelve_rules::combat::past_cap(x.soft_cap, others.len() as i64);
        let schools = schools_of(&e.school, &e.schools, Some(ability));
        for other in others {
            let mut h = hit(u, other, "damage");
            h.ability = ability.id.clone();
            let soaked = self.soak(other, n * share, &schools, &mut h, now);
            self.harm(Some(u), other, soaked, &mut h, None, now);
            self.show_hit(u, other, h);
        }
        true
    }

    /// What a unit's ability amounts grow by at its level, for its class's own abilities: a
    /// player's by its class and specialization, and a summon's by its summoner's. Other mobs'
    /// numbers come from their level already, and an item's use or another's ability doesn't grow
    /// with a class. A heal or absorb grows by the heal curves, when `heals`.
    pub(crate) fn level_scale(&self, u: i64, a: Option<&Ability>, heals: bool) -> f64 {
        let u = self.summoned(u).map_or(u, |s| s.owner);
        let Some(f) = self.units.get(&u).and_then(|u| u.fighter.as_ref()) else {
            return 1.0;
        };
        let (Some(class), Some(a)) = (&f.class, a) else {
            return 1.0;
        };
        if !self.present(u) || class.ability(&a.id).is_none() {
            return 1.0;
        }
        class.scale_for(&self.game_curve, &f.build.specialization, Some(a), f.level, heals)
    }

    /// The level scale for what a held status does: the ability that applied it's, or with none,
    /// its class and specialization's alone, as for a passive.
    pub(crate) fn level_scale_of(&self, u: i64, held: &Held, heals: bool) -> f64 {
        let u = self.summoned(u).map_or(u, |s| s.owner);
        let Some(f) = self.units.get(&u).and_then(|u| u.fighter.as_ref()) else {
            return 1.0;
        };
        let Some(class) = &f.class else {
            return 1.0;
        };
        if !self.present(u) || !held.owner.as_ref().is_some_and(|o| Arc::ptr_eq(o, class)) {
            return 1.0;
        }
        class.scale_for(
            &self.game_curve,
            &f.build.specialization,
            class.ability(&held.ability),
            f.level,
            heals,
        )
    }

    /// What a player's swings grow by at its level, as an ability's amounts do: the game's, its
    /// class's and its specialization's level curves, and its class's autoAttackCurve in place of
    /// an ability's own.
    pub(crate) fn auto_attack_scale(&self, u: i64) -> f64 {
        let Some(f) = self.units.get(&u).and_then(|u| u.fighter.as_ref()) else {
            return 1.0;
        };
        let Some(class) = &f.class else {
            return 1.0;
        };
        if !self.present(u) {
            return 1.0;
        }
        let swing = Ability {
            level_curve: class.auto_attack_curve.clone(),
            ..Ability::default()
        };
        class.level_scale_on(&self.game_curve, &f.build.specialization, Some(&swing), f.level)
    }
}

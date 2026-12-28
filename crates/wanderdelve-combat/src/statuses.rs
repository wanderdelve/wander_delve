//! Statuses on units: putting them on, ticking, breaking and taking them off, and the immunities
//! and controls they give (statuses.go).

use std::collections::BTreeMap;
use std::sync::Arc;

use tracing::warn;
use wanderdelve_protocol::messages::{
    AbsorbFromServer, ControlsFromServer, HitFromServer, LookFromServer, MovedFromServer, ServerMessage,
    SizeFromServer, SpeedFromServer, StatusChangedFromServer, TargetableFromServer,
};
use wanderdelve_rules::combat::{
    Ability, HitContext, Status, StatusEffect, blocked, class_for, holds_still, pseudo_random_step, roll,
    shared,
};

use crate::combat::{Combat, Deferred, REFRESH_KEEPS, distance, hit};
use crate::effect_areas::{EffectShape, Reach};
use crate::facts::{absorb_on, look_on, posed_on, reach_of, size_of, size_on};
use crate::hits::schools_of;
use crate::state::CombatState;
use crate::stealth::effect_of;
use crate::time::{Time, seconds, secs};
use crate::triggers::status_event;
use crate::unit::{Casting, Held, StatusKey, StatusRef};

impl<S: CombatState> Combat<S> {
    /// A unit's status keys, in order: by id, then by who put each on (order.go's inOrder).
    pub(crate) fn status_keys(&self, id: i64) -> Vec<StatusKey> {
        self.units
            .get(&id)
            .map(|u| u.statuses.keys().cloned().collect())
            .unwrap_or_default()
    }

    /// Puts a status on a unit and notes it in the hit. It says whether the class has that status.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn apply_status(
        &mut self,
        u: i64,
        a: &Ability,
        id: &str,
        duration: f64,
        on: i64,
        h: &mut HitFromServer,
        now: Time,
    ) -> bool {
        let Some(class) = self.units.get(&u).and_then(|u| u.class().cloned()) else {
            return false;
        };
        let Some(s) = class.status(id) else {
            warn!(
                "character {u}: ability {} applies a status its class hasn't got: {id}",
                a.id
            );
            return false;
        };
        let mods = self.modifiers_of(u, now);
        let mastery = if mods.is_empty() {
            0.0
        } else {
            self.stats_of(u, None, now).mastery_percent()
        };
        let s = Arc::new(class.resolve_status(s, duration, &mods, mastery));
        if self.immune_to_status(on, &s, u, now) {
            h.missed = true;
            h.avoided = "immune".to_string();
            return true;
        }
        if effect_of(&s, "stealth").is_some() && self.in_combat_now(on, now) {
            self.debug_line(u, format!("{}: no stealth in combat", s.name));
            return true; // stealth can't start in combat
        }
        let mut lasts = s.duration;
        // An enemy's control on you is shorter by your controlReduction, and all of it is none.
        if lasts > 0.0 && on != u && !s.controls().is_empty() && self.enemies(u, on) {
            let cut = self.stats_of(on, None, now).other("controlReduction") / 100.0;
            if cut >= 1.0 {
                h.missed = true;
                h.avoided = "immune".to_string();
                return true;
            }
            lasts *= 1.0 - cut.max(0.0);
        }
        let key = StatusKey::new(&s.id, u);
        let was = self.units.get(&on).and_then(|v| v.statuses.get(&key)).cloned();
        if !s.group.is_empty() {
            for other in self.status_keys(on) {
                let same = self
                    .units
                    .get(&on)
                    .and_then(|v| v.statuses.get(&other))
                    .is_some_and(|each| each.def.group == s.group);
                if other != key && same {
                    self.take_off(on, &other);
                }
            }
        }
        if s.limit > 0 && was.is_none() {
            self.make_room(u, &s);
        }
        let mut held = Held::new(s.clone(), &class_for(&class.id, &s.id), Some(class.clone()), now);
        if class.ability(&a.id).is_some() {
            held.ability = a.id.clone();
        }
        if let Some(c) = &s.consumed_by
            && c.uses > 0
        {
            held.uses = c.uses;
        }
        if let Some(was) = &was {
            match s.stacking.as_str() {
                "stack" => {
                    held.stacks = was.stacks + 1;
                    if s.max_stacks > 0 {
                        held.stacks = held.stacks.min(s.max_stacks);
                    }
                }
                "refresh" if lasts > 0.0 && !was.until.is_zero() => {
                    lasts += secs(was.until.sub(now)).max(0.0).min(lasts * REFRESH_KEEPS);
                }
                _ => {}
            }
        }
        if lasts > 0.0 {
            held.until = now.add(seconds(lasts));
        }
        if let Some(was) = was {
            // putting it on again doesn't start these over
            held.ticks = was.ticks;
            held.fired = was.fired;
            held.counts = was.counts;
            held.effect_areas = was.effect_areas;
        }
        held.serial = self.serial();
        let stacks = held.stacks;
        let snapshot = held.clone();
        self.add_status(on, key.clone(), held, now);
        self.fire(status_event("statusGained", on, &key, &snapshot), now);
        h.status = s.id.clone();
        h.lasts = lasts;
        h.class = class.id.clone();
        h.stacks = stacks;
        true
    }

    /// Takes a status off the oldest units holding it from a player, so one more stays within its
    /// limit.
    fn make_room(&mut self, u: i64, s: &Status) {
        let key = StatusKey::new(&s.id, u);
        let mut holders: Vec<(i64, Time)> = Vec::new();
        for v in self.unit_ids() {
            if let Some(held) = self.units.get(&v).and_then(|v| v.statuses.get(&key)) {
                holders.push((v, held.since));
            }
        }
        holders.sort_by_key(|h| h.1);
        let mut i = 0i64;
        while i <= holders.len() as i64 - s.limit {
            self.take_off(holders[i as usize].0, &key);
            i += 1;
        }
    }

    /// Takes a status off a unit, says so, and fires what watches for it ending.
    pub fn take_off(&mut self, on: i64, key: &StatusKey) {
        if let Some(held) = self.remove_status(on, key) {
            let now = self.now();
            self.fire(status_event("statusEnds", on, key, &held), now);
        }
    }

    /// Takes off a status that's run its full time, and fires what watches for that, then for it
    /// ending.
    pub(crate) fn expire(&mut self, on: i64, key: &StatusKey) {
        if let Some(held) = self.remove_status(on, key) {
            let now = self.now();
            self.fire(status_event("statusExpires", on, key, &held), now);
            self.fire(status_event("statusEnds", on, key, &held), now);
        }
    }

    /// Takes off everything a unit put on, when it leaves: nothing's left to carry it on or end it.
    pub(crate) fn drop_from(&mut self, from: i64) {
        for v in self.unit_ids() {
            for key in self.status_keys(v) {
                if key.from == from && self.held_serial(v, &key).is_some() {
                    self.take_off(v, &key);
                }
            }
        }
    }

    /// Takes off a unit's statuses that end when this happens. Only an ability has anything to keep
    /// them on.
    pub(crate) fn break_statuses(&mut self, on: i64, what: &str, kept: Option<&dyn Fn(&Status) -> bool>) {
        for key in self.status_keys(on) {
            let Some(each) = self.units.get(&on).and_then(|u| u.statuses.get(&key)) else {
                continue;
            };
            let def = each.def.clone();
            if (def.breaks_on.iter().any(|b| b == what) || (what == "damage" && def.breaks_on_damage()))
                && kept.is_none_or(|k| !k(&def))
            {
                self.take_off(on, &key);
            }
        }
    }

    /// Takes off statuses that have run out or whose holder has gone too far from who put them on,
    /// and refits each unit to what it holds now.
    pub(crate) fn sweep(&mut self, now: Time) {
        for v in self.unit_ids() {
            let Some(u) = self.units.get(&v) else {
                continue;
            };
            let at = u.body.at;
            let continent = u.body.continent.clone();
            for key in self.status_keys(v) {
                let Some(serial) = self.held_serial(v, &key) else {
                    continue;
                };
                self.tick_status(v, &key, serial, at, &continent, now);
                let Some(each) = self.units.get(&v).and_then(|u| u.statuses.get(&key)) else {
                    continue;
                };
                if each.serial != serial {
                    continue;
                }
                let expired = !each.until.is_zero() && !now.before(each.until);
                let mut over = expired;
                if each.def.leash > 0.0 && !over {
                    let leash = each.def.leash;
                    over = match self.caster(key.from) {
                        None => true,
                        Some(from) => from.body.continent != continent || distance(from.body.at, at) > leash,
                    };
                }
                if expired {
                    self.expire(v, &key);
                } else if over {
                    self.take_off(v, &key);
                }
            }
            self.refit(v, now);
        }
        self.sweep_effect_areas(now);
    }

    /// Lands whatever's due of a status's periodic effects. A last tick due as it ends still lands.
    fn tick_status(
        &mut self,
        v: i64,
        key: &StatusKey,
        serial: u64,
        at: [f64; 3],
        continent: &str,
        now: Time,
    ) {
        if self.caster(key.from).is_none() {
            return;
        }
        let p = key.from;
        let Some(held) = self.units.get(&v).and_then(|u| u.statuses.get(key)) else {
            return;
        };
        let def = held.def.clone();
        for (i, e) in def.effects.iter().enumerate() {
            if e.r#type != "periodic" || def.period(e) <= 0.0 {
                continue;
            }
            let period = self.stats_of(p, None, now).hasted(def.period(e));
            let Some(held) = self.units.get(&v).and_then(|u| u.statuses.get(key)) else {
                return;
            };
            if held.serial != serial {
                return;
            }
            let mut next = held
                .ticks
                .get(&i)
                .copied()
                .unwrap_or(held.since.add(seconds(period)));
            // Ticks it's missed are dropped, not caught up: a status held for good from the start
            // would otherwise tick for all time before it.
            let every = seconds(period);
            if every > 0 && now.sub(next) >= every {
                next = now;
            }
            while let Some(held) = self.units.get(&v).and_then(|u| u.statuses.get(key)) {
                if now.before(next)
                    || (!held.until.is_zero() && next.after(held.until))
                    || held.serial != serial
                {
                    break;
                }
                let snapshot = held.clone();
                self.tick_of(p, v, &key.id, key, &snapshot, i, at, continent, now);
                next = next.add(seconds(period));
            }
            if let Some(held) = self.held_mut(v, key)
                && held.serial == serial
            {
                held.ticks.insert(i, next);
            }
        }
    }

    /// Lands one tick of a periodic effect, from the one who applied it. Ticks don't miss.
    #[allow(clippy::too_many_arguments)]
    fn tick_of(
        &mut self,
        u: i64,
        holder: i64,
        id: &str,
        key: &StatusKey,
        held: &Held,
        place: usize,
        at: [f64; 3],
        continent: &str,
        now: Time,
    ) {
        let e = held.def.effects[place].clone();
        if !e.when.is_empty() {
            let facts = self.facts(holder, u, now);
            if wanderdelve_rules::combat::all(&e.when, &facts).is_some() {
                return; // its conditions, about the holder, don't hold for this tick
            }
        }
        if e.chance > 0.0
            && e.chance < 1.0
            && !self.chance_comes_on(holder, key, held.serial, place, e.pseudo_random, e.chance)
        {
            return; // a tick with a `chance` lands only that often
        }
        let mut targets = vec![holder];
        if e.affects == "enemies" || e.affects == "allies" {
            targets = self.around(&e, u, at, continent);
        }
        let mut base = e.amount.clone();
        if e.does != "resource" {
            base = base.levelled(self.level_scale_of(
                u,
                held,
                wanderdelve_rules::combat::heals(&e.r#type, &e.does),
            ));
        }
        let base = base.spending(held.spent);
        // A share of something or of missing health is worked out as each tick lands.
        let working =
            (base.share_of.is_some() || base.by_missing_health.is_some() || base.by_distance_moved.is_some())
                .then(|| {
                    let mut c = Casting::new(Arc::new(Ability::default()), holder, None);
                    c.status = Some(StatusRef {
                        serial: held.serial,
                        stored: held.stored,
                    });
                    c
                });
        if e.spends_stored
            && let Some(s) = base.share_of.as_ref().filter(|s| s.of == "stored")
        {
            let spent = s.share * held.stored * held.stacks as f64;
            if let Some(h) = self.held_mut(holder, key) {
                h.stored = (h.stored - spent).max(0.0);
            }
        }
        let count = targets.len() as i64;
        let ctx = HitContext {
            schools: schools_of(&e.school, &e.schools, None),
            category: e.category.clone(),
            status: id.to_string(),
            kinds: vec!["periodic".to_string()],
            no_crit: held.def.no_crit,
            ..HitContext::default()
        };
        let mut deferred: Vec<Deferred<Self>> = Vec::new();
        for &on in &targets {
            let mut amount = base.clone();
            if let Some(c) = &working {
                amount = self.worked(u, c, amount, on, now);
            }
            let amount = shared(&amount, e.soft_cap, count).scaled(held.stacks as f64);
            let mut h = hit(u, on, &e.does);
            h.ticked = id.to_string();
            h.class = held.class.clone();
            match e.does.as_str() {
                "damage" => {
                    if on != u {
                        self.attacked(u, now);
                    }
                    if self.immune_to_damage(on, &ctx.schools, now) {
                        continue;
                    }
                    let (n, crit) = self.roll_damage(u, on, &amount, &ctx, now);
                    h.crit = crit;
                    let soaked = self.soak(on, n, &ctx.schools, &mut h, now);
                    self.harm(Some(u), on, soaked, &mut h, Some(&ctx), now);
                    self.leech(u, on, n, &ctx, "", now);
                    self.drain(u, n, e.drain, "");
                    let ctx = ctx.clone();
                    deferred.push(Box::new(move |cm: &mut Self| {
                        cm.damaged(u, on, n, crit, &ctx, now)
                    }));
                }
                "heal" => {
                    let (n, crit) = self.roll_heal(u, on, &amount, &ctx, now);
                    h.crit = crit;
                    let Some(v) = self.units.get(&on) else {
                        continue;
                    };
                    let over = (v.health + n - v.max_health).max(0.0);
                    let health = v.health;
                    self.set_health(on, health + n);
                    h.amount = n.round();
                    h.overhealed = over.round();
                    let ctx = ctx.clone();
                    deferred.push(Box::new(move |cm: &mut Self| {
                        cm.healed_by(u, on, n, over, &ctx, now)
                    }));
                }
                "resource" => {
                    if !self.present(on) {
                        continue;
                    }
                    let stats = self.stats_of(u, None, now);
                    let (n, _) = roll(&amount, &stats, false, &mut *self.roll);
                    let Some(given) = self.add_resource(on, &e.resource, n) else {
                        continue;
                    };
                    h.amount = given.round();
                    h.resource = e.resource.clone();
                }
                _ => {
                    self.debug_line(
                        u,
                        format!("{id}: a periodic that does {} does nothing yet", e.does),
                    );
                    continue;
                }
            }
            if self.debugs(u) {
                let line = format!("{id} on {} ticks: {} {}", self.name_of(on), e.does, h.amount);
                self.debug_line(u, line);
            }
            self.show_hit(on, on, h);
        }
        while let Some(f) = deferred.pop() {
            f(self);
        }
    }

    /// Who an area periodic from `u` reaches around its holder, nearest first.
    fn around(&self, e: &StatusEffect, u: i64, at: [f64; 3], continent: &str) -> Vec<i64> {
        let mut found = Vec::new();
        for v in self.unit_ids() {
            let is_enemy = self.enemies(v, u);
            let Some(unit) = self.units.get(&v) else {
                continue;
            };
            if unit.body.continent != continent || is_enemy != (e.affects == "enemies") {
                continue;
            }
            let gap = distance(at, unit.body.at);
            if e.radius <= 0.0 || gap - reach_of(Some(unit)) <= e.radius {
                found.push(Reach { v, gap });
            }
        }
        EffectShape {
            most: e.max,
            ..EffectShape::default()
        }
        .ranked(self, found)
    }

    /// Tells those near a unit how a status on it stands now.
    pub(crate) fn status_changed(&mut self, unit: i64, key: &StatusKey, now: Time) {
        let Some(held) = self.units.get(&unit).and_then(|u| u.statuses.get(key)) else {
            return;
        };
        let lasts = if held.until.is_zero() {
            0.0
        } else {
            secs(held.until.sub(now))
        };
        let m = ServerMessage::StatusChanged(StatusChangedFromServer {
            id: unit,
            status: key.id.clone(),
            from: key.from,
            stacks: held.stacks,
            lasts,
        });
        self.tell_of(unit, &m);
    }

    /// Brings what's kept from a unit's stats up to date: its most health, keeping the share it
    /// has, and a player's speed.
    pub(crate) fn refit(&mut self, v: i64, now: Time) {
        let o = self.present(v);
        let Some(u) = self.units.get_mut(&v) else {
            return;
        };
        let look = look_on(u);
        if look != u.look_shown {
            u.look_shown = look.clone();
            let m = ServerMessage::Look(LookFromServer {
                id: v,
                look: look.unwrap_or(serde_json::Value::Null),
            });
            self.tell_of(v, &m);
        }
        let Some(u) = self.units.get_mut(&v) else {
            return;
        };
        let posed = posed_on(u);
        if posed != u.posed {
            u.posed = posed;
            u.sat = u.sat && posed; // what sat it down ending, such as Eating broken by a hit, gets it up
            u.body.mv.sit = posed || u.sat;
            let m = ServerMessage::Moved(MovedFromServer {
                id: v,
                at: u.body.at,
                yaw: u.body.yaw,
                r#move: u.body.mv.clone(),
            });
            self.tell_of(v, &m);
        }
        let Some(u) = self.units.get_mut(&v) else {
            return;
        };
        let size = size_on(u);
        if size != size_of(Some(u)) {
            u.size_shown = size;
            self.tell_of(v, &ServerMessage::Size(SizeFromServer { id: v, size }));
        }
        let Some(u) = self.units.get_mut(&v) else {
            return;
        };
        let left = absorb_on(u).round();
        if left != u.absorb_shown {
            u.absorb_shown = left;
            self.tell_of(
                v,
                &ServerMessage::Absorb(AbsorbFromServer { id: v, absorb: left }),
            );
        }
        let Some(u) = self.units.get(&v) else {
            return;
        };
        let quiet = u.statuses.is_empty()
            && u.max_health == u.base.max_health
            && !u.untargetable
            && !self.out_of_reach(v, now)
            && (!o
                || (self.state.motion_settled(v)
                    && u.fighter.as_ref().is_none_or(|f| f.controls.is_empty())));
        if quiet {
            return;
        }
        let out = self.untargetable(v, now);
        if let Some(u) = self.units.get_mut(&v)
            && out != u.untargetable
        {
            u.untargetable = out;
            self.tell_of(
                v,
                &ServerMessage::Targetable(TargetableFromServer {
                    id: v,
                    targetable: !out,
                }),
            );
        }
        let stats = self.stats_of(v, None, now);
        let most = stats.max_health.max(1.0);
        if let Some(u) = self.units.get(&v)
            && most != u.max_health
        {
            let n = u.health * most / u.max_health;
            self.resize_health(v, n, most);
        }
        if !o {
            // A mob's cast stops when what's on it stops it, as a player's does.
            if let Some(a) = self.cast_ability(v)
                && !blocked(&self.controls_on(v), &a).is_empty()
            {
                self.stop_cast(v);
            }
            return;
        }
        let mut speed = stats.movement_speed.max(0.0);
        let controls = self.controls_on(v);
        let had = self
            .units
            .get(&v)
            .and_then(|u| u.fighter.as_ref())
            .map(|f| f.controls.clone())
            .unwrap_or_default();
        if controls != had {
            if let Some(f) = self.units.get_mut(&v).and_then(|u| u.fighter.as_mut()) {
                f.controls = controls.clone();
            }
            self.send(
                v,
                &ServerMessage::Controls(ControlsFromServer {
                    controls: controls.clone(),
                }),
            );
            if let Some(a) = self.cast_ability(v)
                && !blocked(&controls, &a).is_empty()
            {
                self.stop_cast(v);
            }
        }
        if holds_still(&controls) {
            speed = 0.0;
        }
        let swim = stats.swim_speed.max(0.0);
        if self.state.set_speed(v, speed / 100.0, swim / 100.0, now) {
            self.send(
                v,
                &ServerMessage::Speed(SpeedFromServer {
                    movement_speed: speed,
                    swim_speed: swim,
                }),
            );
        }
    }

    /// The ability a unit's casting, if it's casting.
    pub(crate) fn cast_ability(&self, v: i64) -> Option<Arc<Ability>> {
        let key = self.units.get(&v)?.fighter.as_ref()?.cast?;
        self.casts.get(&key).map(|c| c.ability.clone())
    }

    /// The controls a unit's statuses hold it with, sorted, each once, less those it's immune to.
    pub(crate) fn controls_on(&self, v: i64) -> Vec<String> {
        let mut out = Vec::new();
        let now = self.now();
        let Some(u) = self.units.get(&v) else {
            return out;
        };
        for held in u.statuses.values() {
            for c in held.def.controls() {
                if !self.immune_to(v, &c, now) {
                    out.push(c);
                }
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// Calls f with each `immune` effect a unit holds right now, until it says true, and says
    /// whether it did.
    fn immunities(&self, v: i64, now: Time, f: &dyn Fn(&StatusEffect) -> bool) -> bool {
        let Some(u) = self.units.get(&v) else {
            return false;
        };
        for held in u.statuses.values() {
            for e in &held.def.effects {
                if e.r#type == "immune" && self.holds(v, e, None, now) && f(e) {
                    return true;
                }
            }
        }
        false
    }

    /// Whether a unit is immune to a kind of control.
    pub(crate) fn immune_to(&self, v: i64, control: &str, now: Time) -> bool {
        self.immunities(v, now, &|e| e.all || e.controls.iter().any(|c| c == control))
    }

    /// Whether a unit takes nothing from a hit of these schools.
    pub(crate) fn immune_to_damage(&self, v: i64, schools: &[String], now: Time) -> bool {
        self.immunities(v, now, &|e| {
            e.all || e.schools.iter().any(|s| schools.contains(s))
        })
    }

    /// Whether a status from someone else bounces off a unit: it's harmful, or holds with a control
    /// it's immune to. You can always do it to yourself.
    pub(crate) fn immune_to_status(&self, v: i64, s: &Status, from: i64, now: Time) -> bool {
        if v == from {
            return false;
        }
        if self.out_of_reach(v, now) && self.enemies(v, from) {
            return true;
        }
        if s.kind == "debuff" && self.immunities(v, now, &|e| e.all || e.harmful) {
            return true;
        }
        if s.controls().iter().any(|c| self.immune_to(v, c, now)) {
            return true;
        }
        s.slows() && self.immune_to(v, "slow", now)
    }

    /// Whether nothing can pick a unit as a target right now.
    pub(crate) fn untargetable(&self, v: i64, now: Time) -> bool {
        let Some(u) = self.units.get(&v) else {
            return false;
        };
        // A player lying dead can be picked, to bring it back.
        if (self.dead(v) && (!u.player || u.death.state != crate::death::Life::Dead))
            || u.mob.as_ref().is_some_and(|m| m.mind.mode == "home")
            || self.out_of_reach(v, now)
        {
            return true;
        }
        for held in u.statuses.values() {
            for e in &held.def.effects {
                if e.r#type != "untargetable"
                    || !self.holds(v, e, None, now)
                    || secs(now.sub(held.since)) < e.after_seconds
                {
                    continue;
                }
                if e.only_below == 0.0
                    || (u.max_health > 0.0 && u.health / u.max_health * 100.0 < e.only_below)
                {
                    return true;
                }
            }
        }
        false
    }

    /// Rolls a status effect's chance on a status a unit holds (chanceComes).
    pub(crate) fn chance_comes_on(
        &mut self,
        on: i64,
        key: &StatusKey,
        serial: u64,
        place: usize,
        pseudo: bool,
        chance: f64,
    ) -> bool {
        let roll = &mut self.roll;
        match self
            .units
            .get_mut(&on)
            .and_then(|u| u.statuses.get_mut(key))
            .filter(|h| h.serial == serial)
        {
            Some(held) => chance_comes(&mut **roll, &mut held.misses, place, pseudo, chance),
            None => chance_comes(&mut **roll, &mut BTreeMap::new(), place, pseudo, chance),
        }
    }
}

/// Rolls a status effect's chance. A pseudo-random one, at its place in the status, comes at
/// pseudo_random_step times one more than the times it's missed running, which it counts.
pub(crate) fn chance_comes(
    roll: &mut dyn FnMut() -> f64,
    misses: &mut BTreeMap<usize, i64>,
    place: usize,
    pseudo: bool,
    chance: f64,
) -> bool {
    if !pseudo {
        return roll() < chance;
    }
    let tries = misses.get(&place).copied().unwrap_or(0) + 1;
    if roll() < pseudo_random_step(chance) * tries as f64 {
        misses.remove(&place);
        return true;
    }
    misses.insert(place, tries);
    false
}

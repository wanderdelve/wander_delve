//! What an ability's effects do as they land: damage and healing, dispels, interrupts, cooldowns,
//! consuming and extending statuses (effects.go).

use wanderdelve_protocol::messages::{CooldownFromServer, HitFromServer, LockoutFromServer, ServerMessage};
use wanderdelve_rules::combat::{Ability, Amount, Effect, HitContext, class_for, from_item, roll};
use wanderdelve_rules::gomath::format_g;
use wanderdelve_rules::items::Entry;

use crate::combat::{Combat, Deferred, cast_of, cooldown_key, hit, live, ready_in};
use crate::hits::{hit_of, schools_of};
use crate::state::CombatState;
use crate::time::{Duration, Time, earlier, seconds, secs};
use crate::triggers::{Event, status_event};
use crate::unit::{Held, StatusKey};

/// An ability's spent charges after a `cooldown` effect. They come back one after another, so
/// taking time off moves them all, and giving a charge back drops the last to come.
pub(crate) fn sooner(spent: &[Time], e: &Effect, now: Time) -> Vec<Time> {
    if e.reset {
        return Vec::new();
    }
    let moved: Vec<Time> = spent.iter().map(|t| t.add(-seconds(e.by))).collect();
    let mut moved = live(&moved, now);
    let keep = (moved.len() as i64 - e.charges).max(0) as usize;
    moved.truncate(keep);
    moved
}

impl<S: CombatState> Combat<S> {
    /// Does one effect to one unit. Effects that aren't here yet do nothing.
    pub(crate) fn land(&mut self, u: i64, cast: u64, e: &Effect, on: i64, count: i64, now: Time) {
        if e.r#type == "resurrect" {
            if self.dead(on) && on != u {
                self.offer_resurrect(u, on, e.health, now);
            }
            return;
        }
        if self.dead(on) || !self.chance_holds(cast, e) {
            return;
        }
        if e.source == "summons" {
            self.by_summons(u, cast, e, on, count, now);
            return;
        }
        if self.resists(u, cast, on, now) {
            return;
        }
        let Some(c) = self.casts.get(&cast) else {
            return;
        };
        let a = c.ability.clone();
        let mut h = hit(u, on, &e.r#type);
        h.ability = a.id.clone();
        if from_item(&a.id) {
            h.class = class_for("", &a.id); // so the client can name what it was
        }
        let mut deferred: Option<Deferred<Self>> = None;
        match e.r#type.as_str() {
            "damage" => {
                let mut ctx = hit_of(&a, c.target, e, on, count);
                self.crit_rules(u, e, on, &mut ctx, now);
                let amount = self.amount_for(u, cast, e, on, count, now);
                let amount = self.for_target(u, &a, e, on, amount, now);
                self.strike(u, on, amount, ctx, &mut h, now);
                if !h.missed {
                    let alive = self.units.get(&on).is_some_and(|v| v.health > 0.0);
                    if let Some(c) = self.casts.get_mut(&cast) {
                        c.landed = true;
                        c.crit = h.crit;
                        c.survived = alive;
                        c.last_done = h.amount;
                    }
                    self.drain(u, h.amount, e.drain, &a.id);
                    if let Some(v) = self.unit(on, "") {
                        let (center, continent) = (v.body.at, v.body.continent.clone());
                        let (e, n, a) = (e.clone(), h.amount, a.clone());
                        deferred = Some(Box::new(move |cm: &mut Self| {
                            cm.spill(u, &a, &e, on, center, &continent, n, count, now)
                        }));
                    }
                }
            }
            "summon" if !e.creature.is_empty() => {
                self.summon_adds(u, e, now);
                return;
            }
            "summon" => {
                self.summon(u, cast, e, now);
                return;
            }
            "command" => {
                self.command(u, cast, e, now);
                return;
            }
            "consume" => {
                if e.affects != "summons" {
                    self.consume(u, cast, e, on, now);
                    return;
                }
                self.consume_summons(u, cast, e, now);
                return;
            }
            "extend" => {
                self.extend(u, cast, e, on, now);
                return;
            }
            "cooldown" => {
                self.change_cooldowns(u, cast, e, now);
                return;
            }
            "dispel" => {
                self.dispel(u, cast, e, on, now);
                return;
            }
            "reveal" => {
                self.unstealth(on, "reveal", now);
                return;
            }
            "mark" => {
                self.mark_spot(e, on, now);
                return;
            }
            "makeItem" => {
                if self.present(on) && !e.item.is_empty() {
                    let entry = Entry {
                        item: self.loot.items.item_id(&e.item).to_string(),
                        ..Entry::default()
                    };
                    if let Err(why) = self.give(on, &entry, e.count.max(1)) {
                        self.refuse(u, &a.id, &why);
                    }
                }
                return;
            }
            "castAbility" => {
                self.cast_now(u, cast, e, on, now);
                return;
            }
            "move" => {
                self.force_move(u, cast, e, on, now);
                return;
            }
            "taunt" => {
                if !self.taunt(u, e, on, now) {
                    let name = self.name_of(on);
                    self.debug_line(u, format!("{}: {name} can't be taunted", a.name));
                    return;
                }
            }
            "threat" => {
                if !self.change_threat(u, e, on, now) {
                    let name = self.name_of(on);
                    self.debug_line(u, format!("{}: {name} isn't fighting you", a.name));
                    return;
                }
            }
            "interrupt" => {
                if !self.interrupt(u, e, on, &mut h, now) {
                    let name = self.name_of(on);
                    self.debug_line(u, format!("{}: {name} isn't casting", a.name));
                    return;
                }
            }
            "heal" => {
                let mut healing = hit_of(&a, c.target, e, on, count);
                self.crit_rules(u, e, on, &mut healing, now);
                let amount = self.amount_for(u, cast, e, on, count, now);
                let amount = self.for_target(u, &a, e, on, amount, now);
                let (n, crit) = self.roll_heal(u, on, &amount, &healing, now);
                if let Some(c) = self.casts.get_mut(&cast) {
                    c.last_done = n;
                }
                let Some(v) = self.units.get(&on) else {
                    return;
                };
                let over = (v.health + n - v.max_health).max(0.0);
                let health = v.health;
                self.set_health(on, health + n);
                h.amount = n.round();
                h.crit = crit;
                h.overhealed = over.round();
                let a = a.clone();
                let target = self.casts.get(&cast).map_or(0, |c| c.target);
                let e = e.clone();
                deferred = Some(Box::new(move |cm: &mut Self| {
                    let ctx = hit_of(&a, target, &e, on, count);
                    cm.healed_by(u, on, n, over, &ctx, now)
                }));
            }
            "resource" => {
                let amount = self.amount_for(u, cast, e, on, count, now);
                let stats = self.stats_of(u, None, now);
                let (n, _) = roll(&amount, &stats, false, &mut *self.roll);
                if let Some(given) = self.add_resource(u, &e.resource, n) {
                    h.amount = given.round();
                    h.resource = e.resource.clone();
                }
            }
            "status" => {
                let mut duration = e.duration;
                let spent = c.spent;
                let target = c.target;
                if e.duration_per_spent != 0.0 {
                    if duration == 0.0
                        && let Some(s) = self
                            .units
                            .get(&u)
                            .and_then(|v| v.class())
                            .and_then(|c| c.status(&e.status))
                    {
                        duration = s.duration;
                    }
                    duration += e.duration_per_spent * spent;
                }
                if !self.apply_status(u, &a, &e.status, duration, on, &mut h, now) {
                    return;
                }
                // A status put on a mob, such as a slow, draws it in as a hit would.
                if on != u && self.enemies(u, on) {
                    self.draw_in(on, u, now);
                }
                let key = StatusKey::new(&e.status, u);
                if let Some(held) = self.held_mut(on, &key) {
                    held.spent = spent;
                    held.aimed_at = target;
                    let mut given = None;
                    if e.amount != Amount::default() {
                        given = Some(self.amount_for(u, cast, e, on, count, now));
                    }
                    self.start_absorb(u, on, &key, given.as_ref(), now);
                }
            }
            _ => {
                self.debug_line(u, format!("{}: {} does nothing yet", a.name, e.r#type));
                return;
            }
        }
        if self.debugs(u) {
            let line = self.debug_hit(u, &a.name, e, on, &h);
            self.debug_line(u, line);
        }
        self.show_hit(u, on, h);
        if let Some(f) = deferred {
            f(self);
        }
    }

    /// An effect's amount as it lands on one target, changed by the modifies judged on it.
    fn for_target(
        &mut self,
        u: i64,
        a: &Ability,
        e: &Effect,
        on: i64,
        mut amount: Amount,
        now: Time,
    ) -> Amount {
        for m in self.target_modifiers(u, on, a, now) {
            e.on_target(&m, m.mastery, &mut amount);
        }
        amount
    }

    /// Whether an enemy resists a spell entirely, by its `spellResist` chance, rolled the first
    /// time the cast lands on it and kept for the rest of its effects. A resist shows once.
    /// Physical abilities aren't resisted.
    fn resists(&mut self, u: i64, cast: u64, on: i64, now: Time) -> bool {
        if on == u || !self.enemies(u, on) {
            return false;
        }
        let Some(c) = self.casts.get(&cast) else {
            return false;
        };
        if let Some(r) = c.resisted.get(&on) {
            return *r;
        }
        let a = c.ability.clone();
        let chance = match a.is_physical() {
            true => 0.0,
            false => self.stats_of(on, None, now).other("spellResist") / 100.0,
        };
        let resisted = chance > 0.0 && (self.roll)() < chance;
        if let Some(c) = self.casts.get_mut(&cast) {
            c.resisted.insert(on, resisted);
        }
        if resisted {
            let mut h = hit(u, on, "damage");
            h.ability = a.id.clone();
            h.missed = true;
            h.avoided = "resist".to_string();
            self.show_hit(u, on, h);
            self.draw_in(on, u, now);
        }
        resisted
    }

    /// Takes statuses off a unit by kind, control or tag, up to `count`, oldest first. It takes
    /// what harms a friend, and what helps an enemy.
    fn dispel(&mut self, u: i64, cast: u64, e: &Effect, on: i64, now: Time) {
        let Some(a) = self.casts.get(&cast).map(|c| c.ability.clone()) else {
            return;
        };
        let keeps = if self.enemies(on, u) { "debuff" } else { "buff" };
        let Some(v) = self.units.get(&on) else {
            return;
        };
        let mut found: Vec<(StatusKey, Time)> = v
            .statuses
            .iter()
            .filter(|(_, h)| h.def.kind != keeps && h.def.dispelled(e))
            .map(|(k, h)| (k.clone(), h.since))
            .collect();
        found.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
        if found.is_empty() {
            let name = self.name_of(on);
            self.debug_line(u, format!("{}: {name} has nothing it removes", a.name));
        }
        let most = (e.count.max(1) as usize).min(found.len());
        let ctx = cast_of(&a);
        for (key, _) in found.into_iter().take(most) {
            let Some(held) = self.units.get(&on).and_then(|v| v.statuses.get(&key)).cloned() else {
                continue; // something ending just now took this one with it
            };
            self.fire(
                Event::new("dispel", u, on).ctx(&ctx).status(&key.id, held.stacks),
                now,
            );
            self.fire(status_event("dispelled", on, &key, &held), now);
            if !self.still_holds(on, &key, held.serial) {
                continue;
            }
            self.take_off(on, &key);
            let name = self.name_of(on);
            self.debug_line(u, format!("{}: took {} off {name}", a.name, key.id));
            let mut h = hit(u, on, &e.r#type);
            h.ability = a.id.clone();
            h.removed = key.id.clone();
            h.class = held.class.clone();
            self.show_hit(u, on, h);
        }
    }

    /// Stops a player's cast and locks it out of the cast's school. It says whether there was one.
    fn interrupt(&mut self, u: i64, e: &Effect, on: i64, h: &mut HitFromServer, now: Time) -> bool {
        if !self.present(on) {
            return false;
        }
        let Some(key) = self
            .units
            .get(&on)
            .and_then(|v| v.fighter.as_ref())
            .and_then(|f| f.cast)
        else {
            return false;
        };
        let Some(stopped) = self.casts.get(&key).map(|c| c.ability.clone()) else {
            return false;
        };
        if stopped.uninterruptible || self.immune_to(on, "interrupt", now) {
            h.missed = true;
            h.avoided = "immune".to_string();
            return true;
        }
        self.stop_cast(on);
        for school in schools_of("", &[], Some(&stopped)) {
            if e.lockout > 0.0 {
                if let Some(f) = self.units.get_mut(&on).and_then(|v| v.fighter.as_mut()) {
                    f.lockouts.insert(school.clone(), now.add(seconds(e.lockout)));
                }
                self.send(
                    on,
                    &ServerMessage::Lockout(LockoutFromServer {
                        school,
                        seconds: e.lockout,
                    }),
                );
            }
        }
        h.stopped = stopped.id.clone();
        h.class = self
            .units
            .get(&on)
            .and_then(|v| v.class())
            .map(|c| c.id.clone())
            .unwrap_or_default();
        let ctx = cast_of(&stopped);
        self.fire(Event::new("interrupt", u, on).ctx(&ctx), now);
        true
    }

    /// Does a `cooldown` effect, on the caster's own cooldowns, and tells it where they stand.
    fn change_cooldowns(&mut self, u: i64, cast: u64, e: &Effect, now: Time) {
        let Some(name) = self.casts.get(&cast).map(|c| c.ability.name.clone()) else {
            return;
        };
        let Some(class) = self.units.get(&u).and_then(|v| v.class()).cloned() else {
            return;
        };
        for a in &class.abilities {
            if !e.abilities.contains(&a.id) && (e.tag.is_empty() || !a.tags.contains(&e.tag)) {
                continue;
            }
            let Some(f) = self.units.get_mut(&u).and_then(|v| v.fighter.as_mut()) else {
                return;
            };
            let k = cooldown_key(a);
            let spent = live(f.cooldowns.get(&k).map_or(&[][..], |v| v), now);
            if spent.is_empty() {
                continue;
            }
            f.cooldowns.insert(k, sooner(&spent, e, now));
            let resolved = self.resolved(u, a, now);
            let Some(f) = self.units.get(&u).and_then(|v| v.fighter.as_ref()) else {
                return;
            };
            let left = ready_in(f, &resolved, now);
            self.debug_line(u, format!("{name}: {} is ready in {left:.1} s", a.name));
            self.send(
                u,
                &ServerMessage::Cooldown(CooldownFromServer {
                    ability: a.id.clone(),
                    seconds: left,
                }),
            );
        }
    }

    /// Takes statuses off a unit, or stacks or seconds of them, and does what that's worth.
    fn consume(&mut self, u: i64, cast: u64, e: &Effect, on: i64, now: Time) {
        let Some(name) = self.casts.get(&cast).map(|c| c.ability.name.clone()) else {
            return;
        };
        for id in e.status_ids() {
            let key = StatusKey::new(&id, u);
            let Some(held) = self.units.get(&on).and_then(|v| v.statuses.get(&key)).cloned() else {
                let who = self.name_of(on);
                self.debug_line(u, format!("{name}: {who} has no {id} to consume"));
                continue;
            };
            self.fire(status_event("statusConsumed", on, &key, &held), now);
            let Some(held) = self
                .units
                .get(&on)
                .and_then(|v| v.statuses.get(&key))
                .filter(|h| h.serial == held.serial)
                .cloned()
            else {
                continue;
            };
            let mut taken = held.stacks;
            let mut window: Duration = 0;
            if e.stacks > 0 {
                taken = e.stacks.min(held.stacks);
            }
            if !held.until.is_zero() {
                window = held.until.sub(now).max(0);
                if e.seconds > 0.0 {
                    window = window.min(seconds(e.seconds));
                }
            }
            if e.deals_left > 0.0 {
                self.deal_left(u, cast, &id, &held, e.deals_left, taken, window, on, now);
            }
            let who = self.name_of(on);
            // What dealing what was left did can't have changed the status, short of taking it
            // off; Go's pointer would still be changed then, to no effect.
            let live = self.still_holds(on, &key, held.serial);
            if e.keeps {
                self.debug_line(u, format!("{name}: {who} keeps {id}"));
            } else if e.stacks > 0 && taken < held.stacks {
                if live && let Some(h) = self.held_mut(on, &key) {
                    h.stacks -= taken;
                    let left = h.stacks;
                    self.status_changed(on, &key, now);
                    self.debug_line(
                        u,
                        format!("{name}: took {taken} stacks of {id} off {who}, {left} left"),
                    );
                }
            } else if e.seconds > 0.0 && !held.until.is_zero() && window < held.until.sub(now) {
                if live && let Some(h) = self.held_mut(on, &key) {
                    h.until = h.until.add(-window);
                    self.status_changed(on, &key, now);
                }
                self.debug_line(
                    u,
                    format!("{name}: took {} s of {id} off {who}", format_g(secs(window))),
                );
            } else if e.seconds > 0.0 && held.until.is_zero() {
                self.debug_line(u, format!("{name}: {id} has no time to take off {who}"));
            } else {
                self.take_off(on, &key);
                self.debug_line(u, format!("{name}: took {id} off {who}"));
            }
            if let Some(per) = &e.per_stack {
                for _ in 0..taken {
                    self.land_nested(u, cast, per, on, now);
                }
            }
        }
    }

    /// Lands an effect inside another, on the same unit unless it says who it affects.
    pub(crate) fn land_nested(&mut self, u: i64, cast: u64, e: &Effect, on: i64, now: Time) {
        if e.affects.is_empty() {
            self.land(u, cast, e, on, 1, now);
            return;
        }
        let reached = self.reached(u, cast, e);
        let count = reached.len() as i64;
        for each in reached {
            self.land(u, cast, e, each, count, now);
        }
    }

    /// Does a share of what a status had left to do over a stretch of its time, all at once. Each
    /// tick comes to what it would have landing by itself now (`tick_of`): its `when` is judged by
    /// how its holder is before any of them lands.
    #[allow(clippy::too_many_arguments)]
    fn deal_left(
        &mut self,
        u: i64,
        cast: u64,
        id: &str,
        held: &Held,
        share: f64,
        stacks: i64,
        window: Duration,
        on: i64,
        now: Time,
    ) {
        let Some(a) = self.casts.get(&cast).map(|c| c.ability.clone()) else {
            return;
        };
        let key = StatusKey::new(id, u);
        let facts = self.facts(on, u, now);
        let scales = [false, true].map(|h| self.level_scale_of(u, held, h));
        for (i, each) in held.def.effects.iter().enumerate() {
            let period = held.def.period(each);
            if each.r#type != "periodic" || period <= 0.0 {
                continue;
            }
            if wanderdelve_rules::combat::all(&each.when, &facts).is_some() {
                continue;
            }
            let period = self.stats_of(u, None, now).hasted(period);
            let next = held
                .ticks
                .get(&i)
                .copied()
                .unwrap_or(held.since.add(seconds(period)));
            let mut ticks = 0;
            let gap = next.sub(now);
            if gap <= window {
                ticks = 1 + (secs(window - gap) / period) as i64;
            }
            if ticks == 0 {
                continue;
            }
            let ctx = HitContext {
                schools: schools_of(&each.school, &each.schools, None),
                category: each.category.clone(),
                status: id.to_string(),
                kinds: vec!["periodic".to_string()],
                no_crit: held.def.no_crit,
                ..HitContext::default()
            };
            let amount = each
                .amount
                .levelled(scales[wanderdelve_rules::combat::heals(&each.r#type, &each.does) as usize])
                .spending(held.spent)
                .scaled(stacks as f64);
            let (mut total, mut crit) = (0.0, false);
            for _ in 0..ticks {
                if each.chance > 0.0
                    && each.chance < 1.0
                    && !self.chance_comes_on(on, &key, held.serial, i, each.pseudo_random, each.chance)
                {
                    continue;
                }
                let (rolled, critical) = match each.does.as_str() {
                    "damage" => self.roll_damage(u, on, &amount, &ctx, now),
                    "heal" => self.roll_heal(u, on, &amount, &ctx, now),
                    _ => (0.0, false),
                };
                total += rolled;
                crit = crit || critical;
            }
            total *= share;
            let mut h = hit(u, on, &each.does);
            h.ability = a.id.clone();
            h.crit = crit;
            match each.does.as_str() {
                "damage" => {
                    if self.immune_to_damage(on, &ctx.schools, now) {
                        h.missed = true;
                        h.avoided = "immune".to_string();
                        h.crit = false;
                    } else {
                        let soaked = self.soak(on, total, &ctx.schools, &mut h, now);
                        self.harm(Some(u), on, soaked, &mut h, Some(&ctx), now);
                        self.leech(u, on, total, &ctx, &a.id, now);
                        self.drain(u, total, each.drain, &a.id);
                    }
                }
                "heal" => {
                    let health = self.units.get(&on).map_or(0.0, |v| v.health);
                    self.set_health(on, health + total);
                    h.amount = total.round();
                }
                _ => continue,
            }
            self.debug_line(
                u,
                format!(
                    "{}: {id} had {} ticks left, {} {}",
                    a.name,
                    ticks * stacks,
                    format_g(h.amount),
                    each.does
                ),
            );
            self.show_hit(on, on, h);
            if each.does == "damage" {
                self.damaged(u, on, total, crit, &ctx, now);
            } else {
                self.healed_by(u, on, total, 0.0, &ctx, now);
            }
        }
    }

    /// Adds time to statuses on a unit, starts them over, or puts them on if they're missing.
    fn extend(&mut self, u: i64, cast: u64, e: &Effect, on: i64, now: Time) {
        let Some(c) = self.casts.get(&cast) else {
            return;
        };
        let (a, spent) = (c.ability.clone(), c.spent);
        let Some(class) = self.units.get(&u).and_then(|v| v.class()).cloned() else {
            return;
        };
        for id in e.status_ids() {
            let s = class.status(&id);
            let key = StatusKey::new(&id, u);
            let Some(held) = self.units.get(&on).and_then(|v| v.statuses.get(&key)) else {
                if !e.apply {
                    let who = self.name_of(on);
                    self.debug_line(u, format!("{}: {who} has no {id} to extend", a.name));
                    continue;
                }
                let mut h = hit(u, on, "status");
                h.ability = a.id.clone();
                if self.apply_status(u, &a, &id, e.duration, on, &mut h, now) {
                    if self.debugs(u) {
                        let shown = Effect {
                            r#type: "status".to_string(),
                            ..Effect::default()
                        };
                        let line = self.debug_hit(u, &a.name, &shown, on, &h);
                        self.debug_line(u, line);
                    }
                    self.show_hit(on, on, h);
                }
                continue;
            };
            if held.until.is_zero() {
                self.debug_line(u, format!("{}: {id} has no end to move", a.name));
                continue;
            }
            let mut full = s.map_or(0.0, |s| s.duration);
            if e.duration > 0.0 {
                full = e.duration;
            }
            let was = held.until;
            let mut until = was;
            if e.refresh {
                if full > 0.0 {
                    until = now.add(seconds(full));
                }
            } else {
                let mut later = was.add(seconds(e.seconds + e.per_spent * spent));
                if e.max_total > 0.0 {
                    later = earlier(later, now.add(seconds(e.max_total)));
                }
                if e.max_share > 0.0 && full > 0.0 {
                    later = earlier(later, now.add(seconds(full * e.max_share)));
                }
                if later.after(was) {
                    until = later;
                }
            }
            if let Some(h) = self.held_mut(on, &key) {
                h.until = until;
            }
            self.status_changed(on, &key, now);
            let who = self.name_of(on);
            self.debug_line(
                u,
                format!(
                    "{}: {id} on {who} now has {} s left",
                    a.name,
                    format_g(secs(until.sub(now)))
                ),
            );
        }
    }
}

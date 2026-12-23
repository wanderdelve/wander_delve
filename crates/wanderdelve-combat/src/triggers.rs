//! Triggers: what statuses do when something happens to whoever holds them (triggers.go).

use std::sync::Arc;

use wanderdelve_rules::combat::{Ability, HitContext, StatusEffect, all};

use crate::amounts::grows;
use crate::combat::Combat;
use crate::hits::RECENT_DAMAGE_LASTS;
use crate::state::CombatState;
use crate::statuses::chance_comes;
use crate::time::{Time, seconds};
use crate::unit::{Casting, Held, StatusKey, StatusRef, Taken};

/// How many triggers can set each other off in a row, so two can't go on for ever.
pub const FIRING_DEPTH: i64 = 4;

/// Something a `trigger` can watch for.
#[derive(Clone)]
pub struct Event<'a> {
    pub on: String,
    /// Whose event it is.
    pub who: i64,
    /// The unit at the other end of it.
    pub other: i64,
    /// The hit or ability it's about, if any.
    pub ctx: Option<HitContext<'a>>,
    /// What it did, or spent.
    pub amount: f64,
    /// The status it's about, if any.
    pub status: String,
    /// How many stacks that has.
    pub stacks: i64,
    /// What it spent.
    pub resource: String,
    /// For health: the share it fell from, in percent.
    pub below: f64,
    /// And the share it fell to.
    pub above: f64,
    /// A status this is the end of, whose own triggers still count: its holder, key and what it
    /// held as it ended.
    pub ending: Option<(i64, StatusKey, Held)>,
}

impl<'a> Event<'a> {
    pub fn new(on: &str, who: i64, other: i64) -> Event<'a> {
        Event {
            on: on.to_string(),
            who,
            other,
            ctx: None,
            amount: 0.0,
            status: String::new(),
            stacks: 0,
            resource: String::new(),
            below: 0.0,
            above: 0.0,
            ending: None,
        }
    }

    pub fn ctx(mut self, ctx: &HitContext<'a>) -> Event<'a> {
        self.ctx = Some(ctx.clone());
        self
    }

    pub fn amount(mut self, n: f64) -> Event<'a> {
        self.amount = n;
        self
    }

    pub fn health(mut self, below: f64, above: f64) -> Event<'a> {
        self.below = below;
        self.above = above;
        self
    }

    pub fn status(mut self, id: &str, stacks: i64) -> Event<'a> {
        self.status = id.to_string();
        self.stacks = stacks;
        self
    }

    pub fn resource(mut self, r: &str) -> Event<'a> {
        self.resource = r.to_string();
        self
    }
}

/// Something happening in a status's life.
pub(crate) fn status_event<'a>(on: &str, holder: i64, key: &StatusKey, held: &Held) -> Event<'a> {
    let mut ev = Event::new(on, holder, key.from).status(&key.id, held.stacks);
    ev.ending = Some((holder, key.clone(), held.clone()));
    ev
}

/// One trigger that might fire.
struct Watcher {
    on: i64,
    key: StatusKey,
    /// The status's serial, or None for one that's ended and isn't held any more.
    serial: Option<u64>,
    place: usize,
    e: Arc<StatusEffect>,
    /// What the status held when the event came.
    snap: Held,
}

/// A stat or trigger without its `source`, for checking its other filters once it's known whose
/// it is.
fn sourceless(e: &StatusEffect) -> std::borrow::Cow<'_, StatusEffect> {
    if e.source.is_empty() {
        return std::borrow::Cow::Borrowed(e);
    }
    let mut theirs = e.clone();
    theirs.source.clear();
    std::borrow::Cow::Owned(theirs)
}

/// The statuses a trigger on a status's life watches: those it names, or its own.
fn statuses_or_own(e: &StatusEffect, held: &Held) -> Vec<String> {
    if !e.statuses.is_empty() {
        return Vec::new();
    }
    vec![held.def.id.clone()]
}

impl<S: CombatState> Combat<S> {
    /// Every trigger that's watching whoever an event belongs to.
    fn watchers(&self, ev: &Event) -> Vec<Watcher> {
        let mut out = Vec::new();
        let who_foe = self.units.get(&ev.who).is_some_and(|u| u.foe());
        // Whose summon it is, if it's one, and of which unit.
        let summoner = self
            .owner_of(ev.who)
            .zip(self.summoned(ev.who).map(|s| s.def.id.clone()));
        let look = |out: &mut Vec<Watcher>,
                    v: i64,
                    v_foe: bool,
                    key: &StatusKey,
                    held: &Held,
                    serial: Option<u64>| {
            for (i, e) in held.def.effects.iter().enumerate() {
                if e.r#type != "trigger" || e.effect.is_none() || (e.on != ev.on && e.reset_on != ev.on) {
                    continue;
                }
                let mut mine = v == ev.who;
                if ev.on == "allyHealthBelow" {
                    mine = v != ev.who && v_foe == who_foe;
                }
                if e.of == "caster" {
                    mine = key.from == ev.who;
                } else if ev.on != "allyHealthBelow" && !e.source.is_empty() && e.source != "self" {
                    let theirs = summoner
                        .as_ref()
                        .is_some_and(|(o, unit)| *o == v && (e.units.is_empty() || e.units.contains(unit)));
                    mine = theirs || (mine && e.source == "both"); // its summons' events, or both theirs and its own
                }
                if mine {
                    out.push(Watcher {
                        on: v,
                        key: key.clone(),
                        serial,
                        place: i,
                        e: e.clone(),
                        snap: held.clone(),
                    });
                }
            }
        };
        for v in self.unit_ids() {
            let Some(unit) = self.units.get(&v) else {
                continue;
            };
            let v_foe = unit.foe();
            for (key, held) in &unit.statuses {
                look(&mut out, v, v_foe, key, held, Some(held.serial));
            }
        }
        if let Some((on, key, held)) = &ev.ending {
            let current = self
                .units
                .get(on)
                .and_then(|u| u.statuses.get(key))
                .map(|h| h.serial);
            if current != Some(held.serial) {
                let v_foe = self.units.get(on).is_some_and(|u| u.foe());
                look(&mut out, *on, v_foe, key, held, None);
            }
        }
        // Go sorts with an unstable sort; this one keeps ties in the order they were found,
        // which is what Go's sort does for the few watchers an event has.
        out.sort_by(|a, b| {
            a.key
                .id
                .cmp(&b.key.id)
                .then(a.on.cmp(&b.on))
                .then(a.place.cmp(&b.place))
        });
        out
    }

    /// Sets off the triggers watching for an event.
    pub(crate) fn fire(&mut self, ev: Event, now: Time) {
        if self.firing >= FIRING_DEPTH {
            return;
        }
        self.firing += 1;
        // An ended status's own triggers keep their counts on what it held as it ended.
        let mut ending = ev.ending.as_ref().map(|(_, _, h)| h.clone());
        for w in self.watchers(&ev) {
            let mut held = match w.serial {
                Some(serial) => match self.units.get(&w.on).and_then(|u| u.statuses.get(&w.key)) {
                    Some(h) if h.serial == serial => h.clone(),
                    // Something before it took it off: it still runs, on what it held, as Go's
                    // does.
                    _ => w.snap.clone(),
                },
                None => match &ending {
                    Some(h) => h.clone(),
                    None => continue,
                },
            };
            if w.e.reset_on == ev.on {
                held.counts.remove(&w.place);
            }
            let mut times = 0;
            if w.e.on == ev.on && self.trigger_matches(&w, &held, &ev, now) {
                times = self.trigger_due(&w, &mut held, &ev, now);
            }
            // Keep what the checks counted.
            match w.serial {
                Some(serial) => {
                    if let Some(h) = self.held_mut(w.on, &w.key)
                        && h.serial == serial
                    {
                        h.counts = held.counts.clone();
                        h.fired = held.fired.clone();
                        h.misses = held.misses.clone();
                    }
                }
                None => ending = Some(held.clone()),
            }
            for _ in 0..times {
                self.run_trigger(&w, &held, &ev, now);
            }
        }
        self.firing -= 1;
    }

    /// Checks a trigger's filters.
    fn trigger_matches(&self, w: &Watcher, held: &Held, ev: &Event, now: Time) -> bool {
        let e = &w.e;
        let mut ctx = match &ev.ctx {
            Some(c) => c.clone(),
            None => HitContext {
                status: ev.status.clone(),
                ..HitContext::default()
            },
        };
        ctx.other = ev.other;
        let is_status_event = [
            "statusGained",
            "statusConsumed",
            "statusEnds",
            "statusExpires",
            "dispelled",
            "holderDies",
        ]
        .contains(&ev.on.as_str());
        let mut watched = e.statuses.clone();
        watched.extend(statuses_or_own(e, held));
        if is_status_event && !ev.status.is_empty() && !watched.contains(&ev.status) {
            return false;
        }
        if !is_status_event && !sourceless(e).applies(Some(&ctx), w.key.from) {
            return false;
        }
        if e.not_on_holder && ev.other == w.on {
            return false;
        }
        let with_caster = ev.other == w.key.from;
        if (e.other_is == "caster" && !with_caster) || (e.other_is == "notCaster" && with_caster) {
            return false;
        }
        if !e.resource.is_empty() && e.resource != ev.resource {
            return false;
        }
        if e.at_stacks > 0 && ev.stacks < e.at_stacks {
            return false;
        }
        if e.at_max && (held.def.max_stacks <= 0 || ev.stacks < held.def.max_stacks) {
            return false;
        }
        if e.at_targets > 0 && ctx.hits < e.at_targets {
            return false;
        }
        if e.threshold > 0.0 && (ev.below < e.threshold || ev.above >= e.threshold) {
            return false;
        }
        self.holds(w.on, e, Some(&ctx), now)
    }

    /// Checks what limits how often a trigger fires, and keeps its count: how many times it fires
    /// now. With `every`, it's once for each time the count gets there, so a spend of several
    /// points can fire it several times.
    fn trigger_due(&mut self, w: &Watcher, held: &mut Held, ev: &Event, now: Time) -> u32 {
        let e = &w.e;
        if let Some(at) = held.fired.get(&w.place)
            && e.cooldown > 0.0
            && now.before(at.add(seconds(e.cooldown)))
        {
            return 0;
        }
        let mut times = 1;
        if e.every > 0.0 {
            let by = if ev.on == "spend" { ev.amount } else { 1.0 };
            let count = held.counts.entry(w.place).or_insert(0.0);
            *count += by;
            if *count < e.every {
                return 0;
            }
            times = (*count / e.every).floor() as u32;
            *count -= e.every * times as f64;
            if e.cooldown > 0.0 {
                times = 1; // a cooldown lets it fire once at most
            }
        }
        let mut chance = e.chance;
        if chance == 0.0 && e.mastery == 0.0 {
            chance = 1.0; // with `mastery` and no `chance`, the chance comes from mastery alone
        }
        if e.mastery != 0.0 {
            chance += e.mastery * self.stats_of(w.on, None, now).mastery_percent() / 100.0;
        }
        if chance < 1.0 {
            let tries = times;
            times = 0;
            for _ in 0..tries {
                if chance_comes(
                    &mut *self.roll,
                    &mut held.misses,
                    w.place,
                    e.pseudo_random,
                    chance,
                ) {
                    times += 1;
                }
            }
        }
        if times > 0 {
            held.fired.insert(w.place, now);
        }
        times
    }

    /// Does what a trigger does. Whoever applied the status does it.
    fn run_trigger(&mut self, w: &Watcher, held: &Held, ev: &Event, now: Time) {
        let Some(caster) = self.caster(w.key.from) else {
            return;
        };
        let caster_id = caster.id;
        let continent = caster.body.continent.clone();
        let Some(inner) = &w.e.effect else {
            return;
        };
        let mut effect = (**inner).clone();
        if grows(&effect.r#type) {
            let heals = wanderdelve_rules::combat::heals(&effect.r#type, "");
            effect.amount = effect
                .amount
                .levelled(self.level_scale_of(caster_id, held, heals));
        }
        effect.amount.min += effect.amount.share_of_trigger * ev.amount;
        effect.amount.max += effect.amount.share_of_trigger * ev.amount;
        effect.amount.share_of_trigger = 0.0;
        // Its target is the other unit the event names, for what it lands in turn too, such as a
        // consume's perStack.
        let ability = Arc::new(Ability {
            id: held.def.id.clone(),
            name: held.def.name.clone(),
            target: "any".into(),
            ..Ability::default()
        });
        let mut c = Casting::new(ability, ev.other, None);
        c.status = Some(StatusRef {
            serial: held.serial,
            stored: held.stored,
        });
        let cast = self.keep_cast(c);
        let targets = match effect.affects.as_str() {
            "" | "self" | "holder" => vec![w.on],
            "caster" => vec![caster_id],
            "target" => match self.unit(ev.other, &continent) {
                Some(_) => vec![ev.other],
                None => Vec::new(),
            },
            _ => self.reached(caster_id, cast, &effect),
        };
        let count = targets.len() as i64;
        for on in targets {
            if all(&effect.when, &self.facts(caster_id, on, now)).is_some() {
                continue;
            }
            let mut runner = caster_id;
            if self.present(on) && effect.r#type == "resource" {
                runner = on; // what it gives goes to the one it lands on
            }
            if self.debugs(caster_id) {
                self.debug_line(caster_id, format!("{} fires on {}", held.def.name, ev.on));
            }
            self.land(runner, cast, &effect, on, count, now);
        }
        if self
            .units
            .get(&w.on)
            .and_then(|u| u.statuses.get(&w.key))
            .is_none_or(|h| Some(h.serial) != w.serial)
        {
            return;
        }
        if w.e.resets {
            self.take_off(w.on, &w.key);
        } else if w.e.spends_stack {
            let Some(h) = self.held_mut(w.on, &w.key) else {
                return;
            };
            h.stacks -= 1;
            if h.stacks <= 0 {
                self.take_off(w.on, &w.key);
            } else {
                self.status_changed(w.on, &w.key, now);
            }
        }
    }

    /// Says a unit did damage, for what's watching. `n` has already come off.
    pub(crate) fn damaged(&mut self, u: i64, on: i64, n: f64, crit: bool, ctx: &HitContext, now: Time) {
        let mine = u;
        self.keep_share(mine, on, "dealDamage", n, ctx);
        let outcome = if crit { "crit" } else { "nonCrit" };
        self.fire(Event::new("dealDamage", mine, on).ctx(ctx).amount(n), now);
        self.fire(Event::new(outcome, mine, on).ctx(ctx).amount(n), now);
        self.fire(Event::new("takeDamage", on, u).ctx(ctx).amount(n), now);
        let Some(v) = self.units.get(&on) else {
            return;
        };
        if v.max_health > 0.0 {
            let before = 100.0 * (v.health + n).min(v.max_health) / v.max_health;
            let after = 100.0 * v.health / v.max_health;
            let foe = v.foe();
            self.fire(
                Event::new("healthBelow", on, u)
                    .ctx(ctx)
                    .amount(n)
                    .health(before, after),
                now,
            );
            if !foe {
                self.fire(
                    Event::new("allyHealthBelow", on, on)
                        .ctx(ctx)
                        .amount(n)
                        .health(before, after),
                    now,
                );
            }
        }
    }

    /// Says a unit healed another, for what's watching. `over` is the part past full health.
    pub(crate) fn healed_by(&mut self, u: i64, on: i64, n: f64, over: f64, ctx: &HitContext, now: Time) {
        if n - over > 0.0
            && let Some(v) = self.units.get_mut(&on)
        {
            v.recent_healed.push(Taken { at: now, n: n - over });
            while v
                .recent_healed
                .first()
                .is_some_and(|t| now.sub(t.at) > RECENT_DAMAGE_LASTS)
            {
                v.recent_healed.remove(0);
            }
        }
        self.keep_share(u, on, "heal", n, ctx);
        self.heal_threat_of(u, on, n - over, ctx, now);
        self.fire(Event::new("heal", u, on).ctx(ctx).amount(n), now);
        self.fire(Event::new("healed", on, u).ctx(ctx).amount(n), now);
        if over > 0.0 {
            self.fire(Event::new("overheal", u, on).ctx(ctx).amount(over), now);
        }
    }
}

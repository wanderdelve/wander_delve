//! Hits: avoiding, rolling damage and healing against stats and mods, leech and drain, harm, and
//! the smoothing and wear that come with them (hits.go, smoothing.go, durability.go).

use std::sync::Arc;

use wanderdelve_protocol::messages::HitFromServer;
use wanderdelve_rules::combat::{
    Ability, Amount, Effect, HitContext, Mod, Stats, StatusEffect, attack_roll, blocks, describe_amount,
    mob_up, roll, sheet, with_crit_rules,
};
use wanderdelve_rules::gomath::format_g;

use crate::combat::{Combat, hit};
use crate::state::CombatState;
use crate::time::{SECOND, Time, seconds, secs};
use crate::triggers::Event;
use crate::unit::{Smoothed, Taken};

/// How long a unit's damage taken is kept, for `recentDamage`.
pub const RECENT_DAMAGE_LASTS: i64 = 60 * SECOND;
/// The most of a hit smoothing can hold back.
pub const SMOOTH_MOST: f64 = 0.9;
/// Each hit you take wears a piece of armor, and each you land your weapon, a point.
pub const WEAR_CHANCE: f64 = 0.005;
/// Each parry wears your weapon, and each block your shield, a point.
pub const AVOID_WEAR_CHANCE: f64 = 0.0005;

impl<S: CombatState> Combat<S> {
    /// What an effect came to and how, for the debug log.
    pub(crate) fn debug_hit(&self, u: i64, ability: &str, e: &Effect, on: i64, h: &HitFromServer) -> String {
        let mut line = format!("{ability} on {}: {}", self.name_of(on), e.r#type);
        if h.missed {
            return line + " missed";
        }
        match e.r#type.as_str() {
            "damage" | "heal" | "resource" => {
                let stats = self
                    .units
                    .get(&u)
                    .and_then(|u| u.fighter.as_ref())
                    .map(|f| f.stats.clone())
                    .unwrap_or_default();
                line += &format!(
                    " {} from {}",
                    format_g(h.amount),
                    describe_amount(&e.amount, &stats)
                );
                if e.r#type != "resource" {
                    line += &format!(", crit {}", h.crit);
                }
                if !e.resource.is_empty() {
                    line += &format!(" {}", e.resource);
                }
            }
            "status" => line += &format!(" {} for {} s", h.status, format_g(h.lasts)),
            _ => {}
        }
        line
    }

    /// A unit's name, for the log.
    pub(crate) fn name_of(&self, id: i64) -> String {
        match self.units.get(&id) {
            Some(u) => u.body.name.clone(),
            None => "someone".to_string(),
        }
    }

    /// Puts an attacker on the table of the mob it attacked, as a miss does: the mob fights it as
    /// for a hit.
    pub(crate) fn draw_in(&mut self, on: i64, u: i64, now: Time) {
        let Some(m) = self.units.get(&on).and_then(|u| u.mob.as_ref()) else {
            return;
        };
        if m.training {
            self.hit_dummy(on, Some(u), now);
        } else if u != on {
            self.add_threat(on, Some(u), 0.0, now);
        }
    }

    /// Rolls an attack on an enemy and does what it comes to, noting it in the hit.
    pub(crate) fn strike(
        &mut self,
        u: i64,
        on: i64,
        amount: Amount,
        ctx: HitContext<'_>,
        h: &mut HitFromServer,
        now: Time,
    ) {
        let mut blocked = false;
        let mut block_share = 0.0;
        if on != u {
            self.attacked(u, now);
            let theirs = self.stats_of(on, Some(&with_other(&ctx, u)), now);
            let melee = ctx.kinds.iter().any(|k| k == "melee");
            let at = self.units.get(&u).map_or([0.0; 3], |u| u.body.at);
            let front = self.sees_from_front(on, at);
            if self.avoided(on, u, &theirs, melee, front, &ctx, h, now) {
                self.draw_in(on, u, now);
                return;
            }
            blocked = blocks(&theirs, melee, front, &mut *self.roll);
            block_share = theirs.block_share();
        }
        if self.immune_to_damage(on, &ctx.schools, now) {
            h.missed = true;
            h.avoided = "immune".to_string();
            self.draw_in(on, u, now);
            return;
        }
        let (mut n, crit) = self.roll_damage(u, on, &amount, &ctx, now);
        h.crit = crit;
        if blocked {
            n *= 1.0 - block_share;
            h.blocked = true;
        }
        let soaked = self.soak(on, n, &ctx.schools, h, now);
        self.harm(Some(u), on, soaked, h, Some(&ctx), now);
        if blocked {
            self.fire(Event::new("block", on, u).ctx(&ctx).amount(n), now);
            self.wear_in(Some(on), "blocked", AVOID_WEAR_CHANCE);
        }
        let ability = ctx.ability.map(|a| a.id.clone()).unwrap_or_default();
        self.leech(u, on, n, &ctx, &ability, now);
        self.damaged(u, on, n, crit, &ctx, now);
    }

    /// Rolls an attack on a unit, and says whether it came to nothing. A unit that dodges or
    /// parries is still in the fight.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn avoided(
        &mut self,
        on: i64,
        from: i64,
        theirs: &Stats,
        melee: bool,
        front: bool,
        ctx: &HitContext,
        h: &mut HitFromServer,
        now: Time,
    ) -> bool {
        let over = match self.caster(from) {
            Some(o) => theirs.level - o.base.level,
            None => 0,
        };
        let outcome = attack_roll(theirs, melee, front, ctx.extra_miss, over, &mut *self.roll);
        if outcome.is_empty() {
            return false;
        }
        h.missed = true;
        if outcome == "miss" {
            return true;
        }
        h.avoided = outcome.to_string();
        if outcome == "parry" {
            self.wear_in(Some(on), "parried", AVOID_WEAR_CHANCE);
        }
        if self.present(on)
            && let Some(f) = self.units.get_mut(&on).and_then(|u| u.fighter.as_mut())
        {
            f.since.insert("damageTaken".to_string(), now);
            if outcome == "dodge" || outcome == "parry" {
                f.since.insert(outcome.to_string(), now);
            }
        }
        self.fire(Event::new(outcome, on, from).ctx(ctx), now);
        true
    }

    /// A unit's stats with what it holds counted. With a hit, stats narrowed to some hits count if
    /// they match it, and otherwise they don't.
    pub(crate) fn stats_of(&self, v: i64, ctx: Option<&HitContext>, now: Time) -> Stats {
        let Some(u) = self.units.get(&v) else {
            return Stats::default();
        };
        sheet(&u.base, &u.primary, &self.mods_of(v, ctx, now))
    }

    /// The stat effects that count for a unit right now.
    pub(crate) fn mods_of(&self, v: i64, ctx: Option<&HitContext>, now: Time) -> Vec<Mod> {
        let mut mods = Vec::new();
        let Some(u) = self.units.get(&v) else {
            return mods;
        };
        for m in &u.gear {
            if m.effect.applies(ctx, v) {
                mods.push(m.clone());
            }
        }
        let holds = self.holding(v, ctx, now);
        for (key, held) in &u.statuses {
            for e in &held.def.effects {
                if e.r#type != "stat" || !e.applies(ctx, key.from) || !holds(e) {
                    continue;
                }
                let mut m = Mod {
                    effect: e.at_level(u.base.level),
                    stacks: self.times_counted(v, e, held.stacks, now),
                    spent: held.spent,
                    ..Mod::default()
                };
                // Only `ofCaster` reads the caster's stats, so only it is given them.
                if e.of_caster
                    && let Some(o) = self.caster(key.from)
                {
                    m.caster = Some(Arc::new(o.base.clone()));
                }
                mods.push(m);
            }
        }
        mods.extend(self.for_summons(v, "stat", ctx, now)); // a summon's, from its summoner's statuses
        mods
    }

    /// Whether a stat's own conditions hold for the unit holding it.
    pub(crate) fn holds(&self, v: i64, e: &StatusEffect, ctx: Option<&HitContext>, now: Time) -> bool {
        self.holding(v, ctx, now)(e)
    }

    /// `holds`, to ask of many of a unit's effects: what their conditions are read against is the
    /// same for each and slow to work out, so it's worked out once, when one needs it.
    pub(crate) fn holding<'a>(
        &'a self,
        v: i64,
        ctx: Option<&'a HitContext>,
        now: Time,
    ) -> impl Fn(&StatusEffect) -> bool + 'a {
        let facts = std::cell::OnceCell::new();
        move |e| {
            let read = || self.facts_held(v, ctx, now);
            e.when.is_empty() || wanderdelve_rules::combat::all(&e.when, facts.get_or_init(read)).is_none()
        }
    }

    /// What the conditions on a unit's own stats are read against.
    fn facts_held(&self, v: i64, ctx: Option<&HitContext>, now: Time) -> wanderdelve_rules::combat::Facts {
        if self.present(v) {
            self.facts(v, ctx.map_or(0, |c| c.other), now)
        } else {
            match self.units.get(&v) {
                Some(u) => wanderdelve_rules::combat::Facts {
                    self_: crate::facts::unit_of(u, v, Vec::new(), now),
                    ..Default::default()
                },
                None => Default::default(),
            }
        }
    }

    /// What a hit comes to, by the stats of who does it and who takes it.
    pub(crate) fn roll_damage(
        &mut self,
        u: i64,
        on: i64,
        amount: &Amount,
        ctx: &HitContext,
        now: Time,
    ) -> (f64, bool) {
        let most = self.units.get(&on).map_or(0.0, |v| v.max_health);
        let amount = amount.on(most / self.mob_level_scale(u, false));
        let mine = self.stats_of(u, Some(&with_other(ctx, on)), now);
        let theirs = self.stats_of(on, Some(&with_other(ctx, u)), now);
        let mut rolled = mine.clone();
        rolled.crit_chance += theirs.crit_taken + ctx.crit_chance;
        rolled.crit_damage += ctx.crit_damage;
        let (amount, rolled) = with_crit_rules(&amount, &rolled, ctx);
        let (mut n, crit) = roll(&amount, &rolled, true, &mut *self.roll);
        let before = n;
        n = theirs.taken(
            n * mine.damage_done * (1.0 + mine.versatility() / 100.0),
            ctx,
            mine.level,
        ) * self.mob_up(u, on, mine.level, theirs.level);
        if n != before {
            self.debug_line(
                u,
                format!("damage {} comes to {} from stats", format_g(before), format_g(n)),
            );
        }
        (n, crit)
    }

    /// What a mob's own level multiplies its abilities' damage (or healing) by, or 1 for anyone
    /// else. A share of a unit's health is already as big as that unit, so it's divided by this
    /// before the mob's stats multiply it, and comes to the share written at any level.
    pub(crate) fn mob_level_scale(&self, u: i64, heal: bool) -> f64 {
        let Some(v) = self.units.get(&u).filter(|v| v.mob.is_some()) else {
            return 1.0;
        };
        let by = if heal {
            v.base.healing_done
        } else {
            v.base.damage_done
        };
        if by > 0.0 { by } else { 1.0 }
    }

    /// What damage from u to on is multiplied by for a mob above a player's level: a mob's hits on
    /// a player below it do more, and a player's hits on a mob above it do less.
    fn mob_up(&self, u: i64, on: i64, from: i64, to: i64) -> f64 {
        match (self.present(u), self.present(on)) {
            (false, true) => mob_up(from - to).0,
            (true, false) => mob_up(to - from).1,
            _ => 1.0,
        }
    }

    /// What a heal comes to, by the stats of who does it and who takes it.
    pub(crate) fn roll_heal(
        &mut self,
        u: i64,
        on: i64,
        amount: &Amount,
        ctx: &HitContext,
        now: Time,
    ) -> (f64, bool) {
        let most = self.units.get(&on).map_or(0.0, |v| v.max_health);
        let amount = amount.on(most / self.mob_level_scale(u, true));
        let mine = self.stats_of(u, Some(&with_other(ctx, on)), now);
        let theirs = self.stats_of(on, Some(&with_other(ctx, u)), now);
        let mut rolled = mine.clone();
        rolled.crit_chance += ctx.crit_chance;
        rolled.crit_damage = mine.crit_healing + ctx.crit_damage;
        let (amount, rolled) = with_crit_rules(&amount, &rolled, ctx);
        let (mut n, crit) = roll(&amount, &rolled, true, &mut *self.roll);
        let times = mine.healing_done * theirs.healing_taken * (1.0 + mine.versatility() / 100.0);
        if times != 1.0 {
            self.debug_line(
                u,
                format!("healing {} x {} from stats", format_g(n), format_g(times)),
            );
            n *= times;
        }
        (n, crit)
    }

    /// Heals a unit by its share of the damage it did to another.
    pub(crate) fn leech(&mut self, u: i64, on: i64, n: f64, ctx: &HitContext, ability: &str, now: Time) {
        if on == u {
            return;
        }
        let share = self.stats_of(u, Some(&with_other(ctx, on)), now).leech / 100.0;
        self.drain(u, n, share, ability);
    }

    /// Heals a unit by a share of what it did.
    pub(crate) fn drain(&mut self, u: i64, n: f64, share: f64, ability: &str) {
        let Some(f) = self.units.get(&u) else {
            return;
        };
        let back = (n * share).min(f.max_health - f.health);
        if back <= 0.0 {
            return;
        }
        let health = f.health;
        self.set_health(u, health + back);
        let mut h = hit(u, u, "heal");
        h.ability = ability.to_string();
        h.amount = back.round();
        self.show_hit(u, u, h);
    }

    /// Takes health off a unit, noting it in the hit.
    pub(crate) fn harm(
        &mut self,
        u: Option<i64>,
        on: i64,
        mut n: f64,
        h: &mut HitFromServer,
        ctx: Option<&HitContext>,
        now: Time,
    ) {
        if n > 0.0 && u != Some(on) && self.out_of_reach(on, now) {
            h.avoided = "immune".to_string();
            return;
        }
        let Some(v) = self.units.get(&on) else {
            return;
        };
        if n > 0.0 && !v.smoothing_now {
            n = self.before_hit(u, on, n, h, ctx, now);
            if h.environment.is_empty() {
                n = self.smooth(u, on, n, now); // the world's harm isn't spread
            }
        }
        if n > 0.0
            && let Some(v) = self.units.get_mut(&on)
        {
            v.recent.push(Taken { at: now, n });
            while v
                .recent
                .first()
                .is_some_and(|t| now.sub(t.at) > RECENT_DAMAGE_LASTS)
            {
                v.recent.remove(0);
            }
        }
        if let Some(v) = self.units.get(&on) {
            n = crate::summons::spared(v, n); // a spirit is never taken below 1 health
        }
        let u_mob = u.and_then(|u| self.units.get(&u)).and_then(|u| u.mob.as_ref());
        let u_hurts = u_mob.is_some_and(|m| !m.training);
        let u_npc = u_mob.is_some_and(|m| m.npc());
        if self.present(on) {
            if let Some(f) = self.units.get_mut(&on).and_then(|v| v.fighter.as_mut()) {
                f.since.insert("damageTaken".to_string(), now);
            }
            if let Some(u) = u
                && u_hurts
            {
                self.add_threat(u, Some(on), 0.0, now); // a mob that hurts you has you on its table
                self.fight_back(on, u, now);
            }
        }
        if u_npc && let Some(v) = self.units.get_mut(&on) {
            let health = v.health;
            if let Some(d) = v.mob.as_mut() {
                d.npc_damage += n.min(health); // what NPCs do counts against whoever'd get credit for it
            }
        }
        let health = self.units.get(&on).map_or(0.0, |v| v.health);
        self.set_health(on, health - n);
        h.amount = n.round();
        if n > 0.0
            && let Some(u) = u
            && u != on
        {
            self.wear_in(Some(on), "hurt", WEAR_CHANCE);
            self.wear_in(Some(u), "hit", WEAR_CHANCE);
        }
        self.break_statuses(on, "damage", None);
        self.unstealth(on, "damage", now);
        if n > 0.0 && u.is_some_and(|u| u != on) && h.ticked.is_empty() && h.environment.is_empty() {
            self.push_back(on, now);
        }
        let Some(v) = self.units.get(&on) else {
            return;
        };
        let training = v.mob.as_ref().is_some_and(|d| d.training);
        if training {
            self.hit_dummy(on, u, now);
            if let Some(v) = self.units.get_mut(&on) {
                let most = v.max_health;
                if let Some(d) = v.mob.as_mut() {
                    tally(d, n, now);
                    h.dps = dps(d, now).round();
                }
                v.health = most; // it's always at full health
            }
        }
        let Some(v) = self.units.get(&on) else {
            return;
        };
        let (mob, dead) = (v.mob.is_some(), v.health <= 0.0);
        if mob && !training && dead {
            self.credit_kill(on, u);
            self.dies(on, now);
        } else if mob {
            let n = n * self.threat_multiplier(u, ctx, now);
            self.add_threat(on, u, n, now);
            if let Some(u) = u
                && self.units.get(&u).is_some_and(|u| u.fighter.is_some())
                && self.enemies(on, u)
                && let Some(f) = self.units.get_mut(&u).and_then(|u| u.fighter.as_mut())
            {
                f.harmed = on; // its summons assist on it
                f.harmed_at = now;
            }
        } else if dead && self.present(on) {
            self.player_dies(on, now);
        }
    }

    /// Fires what watches for a hit before it lands: wouldFallBelow, when it would take the unit
    /// below a share of its health, and wouldDie, when it would kill it. What they put on the unit,
    /// like a shield or a smoothing, takes this hit too, so it gives back what's left of the hit
    /// after any new shield.
    fn before_hit(
        &mut self,
        u: Option<i64>,
        on: i64,
        n: f64,
        h: &mut HitFromServer,
        ctx: Option<&HitContext>,
        now: Time,
    ) -> f64 {
        let Some(v) = self.units.get(&on) else {
            return n;
        };
        if v.max_health <= 0.0 || v.health <= 0.0 {
            return n;
        }
        let hc = ctx.cloned().unwrap_or_default();
        let from = u.unwrap_or(0);
        let before = 100.0 * v.health.min(v.max_health) / v.max_health;
        let after = 100.0 * (v.health - n).max(0.0) / v.max_health;
        self.fire(
            Event::new("wouldFallBelow", on, from)
                .ctx(&hc)
                .amount(n)
                .health(before, after),
            now,
        );
        if self.units.get(&on).is_some_and(|v| v.health - n <= 0.0) {
            self.fire(Event::new("wouldDie", on, from).ctx(&hc).amount(n), now);
        }
        if !h.environment.is_empty() {
            return n; // absorbs don't stop the world's harm
        }
        self.soak(on, n, &hc.schools, h, now)
    }

    /// Takes the share of a hit the holder's `smooth` effects spread, to land over their seconds,
    /// and gives back what lands now.
    fn smooth(&mut self, u: Option<i64>, on: i64, n: f64, now: Time) -> f64 {
        let (mut share, mut lasts) = (0.0, 0.0f64);
        let Some(v) = self.units.get(&on) else {
            return n;
        };
        for held in v.statuses.values() {
            for e in &held.def.effects {
                if e.r#type != "smooth" || e.seconds <= 0.0 {
                    continue;
                }
                if !e.when.is_empty()
                    && wanderdelve_rules::combat::all(&e.when, &self.facts(on, 0, now)).is_some()
                {
                    continue;
                }
                share += e.share * held.stacks as f64;
                if e.mastery != 0.0 {
                    share += e.mastery * self.stats_of(on, None, now).mastery_percent() / 100.0;
                }
                lasts = lasts.max(e.seconds);
            }
        }
        share = share.min(SMOOTH_MOST);
        if share <= 0.0 {
            return n;
        }
        let held = n * share;
        if let Some(v) = self.units.get_mut(&on) {
            v.smoothing.push(Smoothed {
                from: u,
                left: held,
                rate: held / lasts,
                last: now,
                until: now.add(seconds(lasts)),
            });
        }
        n - held
    }

    /// Lands what's due of a unit's smoothed damage, as one hit that isn't smoothed again.
    pub(crate) fn land_smoothed(&mut self, on: i64, now: Time) {
        let Some(v) = self.units.get_mut(&on) else {
            return;
        };
        if v.smoothing.is_empty() {
            return;
        }
        if v.health <= 0.0 {
            v.smoothing.clear();
            return;
        }
        let mut kept = Vec::new();
        let mut due = 0.0;
        let mut from = None;
        for mut s in std::mem::take(&mut v.smoothing) {
            let mut x = (s.rate * secs(now.sub(s.last))).min(s.left);
            if !now.before(s.until) {
                x = s.left;
            }
            s.left -= x;
            s.last = now;
            due += x;
            from = s.from;
            if s.left > 1e-9 {
                kept.push(s);
            }
        }
        v.smoothing = kept;
        if due <= 0.0 {
            return;
        }
        v.smoothing_now = true;
        let mut h = hit(0, on, "damage");
        self.harm(from, on, due, &mut h, None, now);
        if let Some(v) = self.units.get_mut(&on) {
            v.smoothing_now = false;
        }
    }

    /// Wears a unit's gear a point, by chance, for what happened in a fight: `hurt` a piece of its
    /// armor, `hit` and `parried` its main hand, `blocked` its off hand.
    pub(crate) fn wear_in(&mut self, u: Option<i64>, kind: &str, chance: f64) {
        let Some(u) = u else {
            return;
        };
        if !self.units.get(&u).is_some_and(|u| u.player) || (self.wear_rolls)() >= chance {
            return;
        }
        self.wear(u, kind);
    }
}

/// How much damage a unit's smoothing has yet to land.
pub fn smoothed_left(on: &crate::unit::Unit) -> f64 {
    on.smoothing.iter().fold(0.0, |n, s| n + s.left)
}

/// A hit as seen by one end of it, with `other` at the far end.
pub(crate) fn with_other<'a>(ctx: &HitContext<'a>, other: i64) -> HitContext<'a> {
    let mut out = ctx.clone();
    out.other = other;
    out
}

/// The schools a hit counts as: its own, or else its ability's.
pub(crate) fn schools_of(school: &str, schools: &[String], a: Option<&Ability>) -> Vec<String> {
    if !schools.is_empty() {
        return schools.to_vec();
    }
    if !school.is_empty() {
        return vec![school.to_string()];
    }
    if let Some(a) = a {
        if !a.schools.is_empty() {
            return a.schools.clone();
        }
        if !a.school.is_empty() {
            return vec![a.school.clone()];
        }
    }
    Vec::new()
}

/// An ability's effect landing on a unit, out of `count` it reached.
pub(crate) fn hit_of<'a>(a: &'a Ability, target: i64, e: &Effect, on: i64, count: i64) -> HitContext<'a> {
    let mut kinds = vec!["ability".to_string(), "direct".to_string()];
    if a.range.melee {
        kinds.push("melee".to_string());
    } else {
        kinds.push("ranged".to_string());
    }
    if e.affects == "enemies" || e.affects == "allies" {
        kinds.push("effectArea".to_string());
    }
    if on == target || e.affects == "self" || e.affects == "target" {
        kinds.push("main".to_string());
    } else {
        kinds.push("others".to_string());
    }
    if count == 1 {
        kinds.push("single".to_string());
    }
    HitContext {
        schools: schools_of(&e.school, &e.schools, Some(a)),
        category: e.category.clone(),
        ability: Some(a),
        kinds,
        hits: count,
        crit_chance: e.crit_chance,
        crit_damage: e.crit_damage,
        ..HitContext::default()
    }
}

/// A training dummy's tally of what hit it.
pub(crate) fn tally(d: &mut crate::unit::MobPart, n: f64, now: Time) {
    if d.first_hit.is_zero() {
        d.first_hit = now;
    }
    d.last_hit = now;
    d.damage += n;
}

/// Damage a second since the first hit, counting that first hit as a full second.
pub(crate) fn dps(d: &crate::unit::MobPart, now: Time) -> f64 {
    d.damage / secs(now.sub(d.first_hit)).max(1.0)
}

#[cfg(test)]
mod tests {
    use wanderdelve_rules::combat::{Ability, Effect};

    #[test]
    fn an_abilitys_hit_is_melee_or_ranged_by_its_range() {
        let mut a: Ability =
            serde_json::from_value(serde_json::json!({"id": "cut", "range": "melee"})).unwrap();
        let e = Effect::default();
        let kinds = super::hit_of(&a, 1, &e, 1, 1).kinds;
        assert!(kinds.contains(&"melee".into()) && !kinds.contains(&"ranged".into()));
        a = serde_json::from_value(serde_json::json!({"id": "bolt", "range": 30})).unwrap();
        let kinds = super::hit_of(&a, 1, &e, 1, 1).kinds;
        assert!(kinds.contains(&"ranged".into()) && !kinds.contains(&"melee".into()));
    }
}

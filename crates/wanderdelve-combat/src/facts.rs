//! The facts conditions are judged on: units, their statuses and the fighter's state, and what
//! statuses make of a unit's look, size and reach (facts.go).

use std::collections::BTreeMap;

use serde_json::Value;
use wanderdelve_rules::combat::{
    Facts, MELEE_FT, MELEE_GAP_FT, PLAYER_REACH, ResourceAmount, UseSoFar, helpless,
};
use wanderdelve_rules::gomath;

use crate::combat::{Combat, facing, ready_in};
use crate::gear::unit_wielding;
use crate::state::CombatState;
use crate::stealth::{counts_as_stealthed, stealthed};
use crate::time::{Time, secs};
use crate::unit::Unit;

/// Sizes a `size` status effect can bring a unit to, at most and least.
pub const BIGGEST_SIZE: f64 = 2.0;
pub const SMALLEST_SIZE: f64 = 0.5;

impl<S: CombatState> Combat<S> {
    /// A status's name by id, for what a player reads.
    pub(crate) fn status_name(&self, u: i64, id: &str) -> String {
        if let Some(class) = self.units.get(&u).and_then(|u| u.class()) {
            if let Some(s) = class.status(id) {
                return s.name.clone();
            }
            if let Some(v) = class.unit(id) {
                return v.name.clone();
            }
            if let Some(a) = class.ability(id) {
                return a.name.clone();
            }
        }
        id.to_string()
    }

    /// Why a condition that failed failed, as a player reads it.
    pub(crate) fn why(&self, u: i64, failed: &wanderdelve_rules::combat::Condition) -> String {
        failed.why(&|id: &str| self.status_name(u, id))
    }

    /// What an ability's effects are read against, with how the use is going.
    pub(crate) fn facts_in_use(&self, u: i64, cast: u64, target: i64, hits: i64, now: Time) -> Facts {
        let mut out = self.facts(u, target, now);
        if let Some(c) = self.casts.get(&cast) {
            out.used = Some(UseSoFar {
                spent: c.spent,
                hits,
                crit: c.crit,
                survived: c.survived,
                landed: c.landed,
            });
        }
        out
    }

    /// What conditions are read against, for a player and its target.
    pub(crate) fn facts(&self, u: i64, target: i64, now: Time) -> Facts {
        let Some(unit) = self.units.get(&u) else {
            return Facts::default();
        };
        let state = self.fighter_state(u, now);
        let mut out = Facts {
            self_: unit_of(unit, u, state, now),
            wielding: unit_wielding(unit),
            ..Facts::default()
        };
        if let Some(f) = &unit.fighter {
            for (what, at) in &f.since {
                out.since.insert(what.clone(), secs(now.sub(*at)));
            }
        }
        if stealthed(unit) {
            out.since.insert("stealth".to_string(), 0.0);
        }
        let mut holders = BTreeMap::new();
        let mut in_areas = BTreeMap::new();
        let summons = self.summons_of(u, &[]);
        let mut units_out = BTreeMap::new();
        for m in &summons {
            if let Some(s) = self.summoned(*m) {
                *units_out.entry(s.def.id.clone()).or_insert(0) += 1;
            }
        }
        out.units_out = Some(units_out);
        out.groups = Some(groups_on(unit));
        for v in self.unit_ids() {
            if let Some(v) = self.units.get(&v) {
                for key in v.statuses.keys() {
                    if key.from == u {
                        *holders.entry(key.id.clone()).or_insert(0) += 1;
                    }
                }
            }
        }
        for z in &self.ground_areas {
            if let Some(z) = self.areas.get(z)
                && z.from.id == u
                && z.inside.contains_key(&target)
            {
                in_areas.insert(z.kind.clone(), true);
            }
        }
        out.holders = Some(holders);
        out.in_effect_areas = Some(in_areas);
        let continent = unit.body.continent.as_str();
        if let Some(t) = self.unit(target, continent) {
            out.target_groups = Some(groups_on(t));
            let mut near = BTreeMap::new();
            for m in &summons {
                if let (Some(s), Some(mu)) = (self.summoned(*m), self.units.get(m)) {
                    let ft = crate::combat::distance(mu.body.at, t.body.at);
                    let was = near.entry(s.def.id.clone()).or_insert(ft);
                    *was = was.min(ft);
                }
            }
            out.target_near = Some(near);
        }
        if let Some(f) = &unit.fighter
            && let Some(class) = &f.class
        {
            for r in f.own_resources() {
                out.resources.insert(
                    r.key.clone(),
                    ResourceAmount {
                        have: f.resources.get(&r.key).copied().unwrap_or(0.0),
                        max: self.pool(u, &r).max,
                    },
                );
            }
            out.cooling = Vec::new();
            for a in &class.abilities {
                if ready_in(f, a, now) > 0.0 {
                    out.cooling.push(a.id.clone());
                }
            }
        }
        if let Some(d) = self.mob(target, continent) {
            let mut state = Vec::new();
            if self.mob_fighting(target, now) {
                state.push("inCombat".to_string());
            }
            out.target = Some(unit_of(d, u, state, now));
            out.target_is = vec!["enemy".into(), "other".into(), "nonPlayer".into()];
            out.position = position_of(unit.body.at, d.body.at, d.body.yaw).to_string();
        } else if target != 0
            && let Some(o) = self.caster(target)
        {
            out.target = Some(unit_of(o, u, self.fighter_state(target, now), now));
            out.target_is = vec!["ally".into(), "player".into()];
            if target == u {
                out.target_is.push("self".into());
            } else {
                out.target_is.push("other".into());
            }
            out.position = position_of(unit.body.at, o.body.at, o.body.yaw).to_string();
        }
        if unit.foe() {
            // to a mob, players and summons are enemies and mobs allies
            for is in &mut out.target_is {
                match is.as_str() {
                    "enemy" => *is = "ally".into(),
                    "ally" => *is = "enemy".into(),
                    _ => {}
                }
            }
            // and the one it fights, the top of its threat, is its tank
            if target != 0 && unit.mob.as_ref().is_some_and(|d| d.mind.target == target) {
                out.target_is.push("tank".into());
            }
        }
        out
    }

    /// Which of a `state` condition's words are true of a player, or a mob that casts. Everywhere
    /// counts as outdoors.
    pub(crate) fn fighter_state(&self, u: i64, now: Time) -> Vec<String> {
        let mut state = vec!["outdoors".to_string()];
        let Some(unit) = self.units.get(&u) else {
            return state;
        };
        let controls = self.controls_on(u);
        if helpless(&controls) {
            state.push("controlled".into());
        }
        if controls.iter().any(|c| c == "stun") {
            state.push("stunned".into());
        }
        let player = unit.player;
        if player && self.state.slowed(u) {
            state.push("slowed".into());
        }
        if unit.fighter.as_ref().is_some_and(|f| f.cast.is_some()) {
            state.push("casting".into());
        }
        if player && self.state.aloft(u) {
            state.push("airborne".into());
            state.push("falling".into());
        }
        if self.in_combat(u, now) {
            state.push("inCombat".into());
        }
        // Not running: a player standing or walking, for what only counts unhurried.
        if player && (unit.body.mv.gait == "walk" || (unit.body.mv.forward == 0 && unit.body.mv.strafe == 0))
        {
            state.push("notRunning".into());
        }
        if counts_as_stealthed(unit, now) {
            state.push("stealthed".into());
        }
        state
    }
}

/// A unit as one reader's conditions see it: its statuses are the ones that reader put on.
pub(crate) fn unit_of(
    v: &Unit,
    reader: i64,
    state: Vec<String>,
    now: Time,
) -> wanderdelve_rules::combat::Unit {
    let mut stacks = BTreeMap::new();
    let mut ends = BTreeMap::new();
    let (mut anyones, mut anyones_ends) = (BTreeMap::new(), BTreeMap::new());
    for (key, s) in &v.statuses {
        let left = (!s.until.is_zero()).then(|| secs(s.until.sub(now)));
        if key.from == reader {
            stacks.insert(key.id.clone(), s.stacks);
            if let Some(left) = left {
                ends.insert(key.id.clone(), left);
            }
        }
        most(&mut anyones, &key.id, s.stacks);
        if let Some(left) = left {
            most(&mut anyones_ends, &key.id, left);
        }
    }
    let mut out = wanderdelve_rules::combat::Unit {
        health: v.health,
        max_health: v.max_health,
        statuses: stacks,
        anyones,
        state,
        ends: Some(ends),
        anyones_ends: Some(anyones_ends),
        classification: String::new(),
        attacking: Some(String::new()),
    };
    if let Some(m) = v.mob.as_ref()
        && m.mind.mode == "fight"
        && m.mind.target != 0
    {
        out.attacking = Some(if m.mind.target == reader { "you" } else { "other" }.to_string());
    }
    if let Some(c) = v.mob.as_ref().and_then(|m| m.creature.as_ref()) {
        out.classification = if c.classification.is_empty() {
            "normal".to_string()
        } else {
            c.classification.clone()
        };
    }
    out
}

/// How much bigger or smaller a unit's statuses make it: each `size` effect's `multiply` for each
/// stack, all multiplied, within the least and most, to two places.
pub(crate) fn size_on(v: &Unit) -> f64 {
    let mut size = 1.0;
    for held in v.statuses.values() {
        for e in &held.def.effects {
            if e.r#type == "size"
                && let Some(m) = e.multiply
                && m > 0.0
            {
                size *= gomath::pow(m, held.stacks.max(1) as f64);
            }
        }
    }
    (size.clamp(SMALLEST_SIZE, BIGGEST_SIZE) * 100.0).round() / 100.0
}

/// A unit's size as last told, 1 being its own.
pub(crate) fn size_of(v: Option<&Unit>) -> f64 {
    match v {
        Some(v) if v.size_shown != 0.0 => v.size_shown,
        _ => 1.0,
    }
}

/// How far a unit's body reaches from its center, at the size its statuses make it.
pub(crate) fn reach_of(v: Option<&Unit>) -> f64 {
    match v {
        None => PLAYER_REACH,
        Some(u) => own_reach(u) * size_of(v),
    }
}

fn own_reach(u: &Unit) -> f64 {
    if u.reach != 0.0 { u.reach } else { PLAYER_REACH }
}

/// How far a unit reaches out from its center, at others: its body's reach, and when its statuses
/// grow it, twice what that added again, so growing reaches further than its body.
pub(crate) fn reach_from(v: Option<&Unit>) -> f64 {
    let own = reach_of(v);
    let body = v.map_or(PLAYER_REACH, own_reach);
    own + 2.0 * (own - body).max(0.0)
}

/// How far a's melee reaches to b, center to center: a's reach out, b's body and a little more,
/// and never less than MELEE_FT.
pub(crate) fn melee_reach(a: Option<&Unit>, b: Option<&Unit>) -> f64 {
    MELEE_FT.max(reach_from(a) + reach_of(b) + MELEE_GAP_FT)
}

/// How far an ability's range of `feet` reaches from a to b, center to center, since it runs from
/// one's edge to the other's. b is None for a spot on the ground.
pub(crate) fn range_reach(feet: f64, a: Option<&Unit>, b: Option<&Unit>) -> f64 {
    let mut out = feet + reach_from(a);
    if b.is_some() {
        out += reach_of(b);
    }
    out
}

/// The look a unit's holding a `transform` gives it, the latest put on, or None for its own.
pub(crate) fn look_on(v: &Unit) -> Option<Value> {
    let mut look = None;
    let mut since = Time::ZERO;
    for held in v.statuses.values() {
        for e in &held.def.effects {
            if e.r#type == "transform"
                && !held.since.before(since)
                && let Some(owner) = &held.owner
                && let Some(unit) = owner.unit(&e.into)
            {
                look = unit
                    .look
                    .as_ref()
                    .and_then(|raw| serde_json::from_str(raw.get()).ok());
                since = held.since;
            }
        }
    }
    look
}

/// The status groups a unit holds something of.
pub(crate) fn groups_on(v: &Unit) -> BTreeMap<String, bool> {
    let mut out = BTreeMap::new();
    for held in v.statuses.values() {
        if !held.def.group.is_empty() {
            out.insert(held.def.group.clone(), true);
        }
    }
    out
}

/// Whether someone at `from` is behind or in front of a unit at `at` facing `yaw`.
pub(crate) fn position_of(from: [f64; 3], at: [f64; 3], yaw: f64) -> &'static str {
    if facing(at, yaw, from) {
        "inFront"
    } else {
        "behind"
    }
}

/// Whether a status a unit holds sits it down.
pub(crate) fn posed_on(u: &Unit) -> bool {
    u.statuses.values().any(|h| h.def.pose == "sit")
}

/// How much a unit's absorbs have left.
pub(crate) fn absorb_on(v: &Unit) -> f64 {
    v.statuses.values().fold(0.0, |n, h| n + h.absorb)
}

/// Keeps the larger of what `by` holds for `id` and `n`.
fn most<T: PartialOrd + Copy>(by: &mut BTreeMap<String, T>, id: &str, n: T) {
    if by.get(id).is_none_or(|&had| n > had) {
        by.insert(id.to_string(), n);
    }
}

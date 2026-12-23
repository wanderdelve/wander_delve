//! `modify`s: what statuses held change about the abilities their holder uses and the statuses
//! it puts on.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use serde::de::DeserializeOwned;
use serde_json::Value;

use super::{Ability, Amount, Class, Condition, Cost, Effect, Mod, Status, StatusEffect, shared};
use crate::gomath;

/// How a `modify` changes a number, in the order they go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum How {
    Setting,
    Adding,
    Multiplying,
}

const HOWS: [How; 3] = [How::Setting, How::Adding, How::Multiplying];

/// One `modify` changing whatever it picks, by one of those. add is `addAmount`, which goes with
/// `add`s.
#[derive(Debug, Clone, Copy)]
struct Edit<'a> {
    how: How,
    n: f64,
    add: Option<&'a Amount>,
}

impl Edit<'_> {
    fn number(&self, p: &mut f64) {
        match self.how {
            How::Setting => *p = self.n,
            How::Adding => *p += self.n,
            How::Multiplying => *p *= self.n,
        }
    }

    fn whole(&self, p: &mut i64) {
        let mut n = *p as f64;
        self.number(&mut n);
        *p = n.round() as i64;
    }

    fn amount(&self, a: &mut Amount) {
        match self.how {
            How::Setting => {
                *a = Amount {
                    min: self.n,
                    max: self.n,
                    ..Amount::default()
                }
            }
            How::Adding => {
                a.min += self.n;
                a.max += self.n;
                if let Some(add) = self.add {
                    a.min += add.min;
                    a.max += add.max;
                    a.attack_power += add.attack_power;
                    a.spell_power += add.spell_power;
                    a.weapon += add.weapon;
                    a.mast += add.mast;
                    a.max_health += add.max_health;
                }
            }
            How::Multiplying => a.scale(self.n),
        }
    }
}

impl Amount {
    pub(crate) fn scale(&mut self, by: f64) {
        self.min *= by;
        self.max *= by;
        self.attack_power *= by;
        self.spell_power *= by;
        self.weapon *= by;
        self.off_hand *= by;
        self.mast *= by;
        self.max_health *= by;
        if let Some(m) = &mut self.minimum {
            **m = m.grown(by);
        }
        if let Some(m) = &mut self.maximum {
            **m = m.grown(by);
        }
        if let Some(per) = &mut self.per_spent {
            per.scale(by);
        }
    }

    /// An amount made this many times bigger.
    pub fn grown(&self, by: f64) -> Amount {
        let mut a = self.clone();
        a.scale(by);
        a
    }
}

/// What a `modify` does at each stage, if anything. `mastery` grows what it picks as a `multiply`
/// does, and stacks scale them all.
fn edits(m: &Mod, mastery: f64, how: How) -> Option<Edit<'_>> {
    let (e, stacks) = (&*m.effect, m.stacks as f64);
    match how {
        How::Setting => e.set.map(|n| Edit { how, n, add: None }),
        How::Adding => (e.add != 0.0 || e.add_amount.is_some()).then_some(Edit {
            how,
            n: e.add * stacks,
            add: e.add_amount.as_ref(),
        }),
        How::Multiplying => {
            let mut n = 1.0;
            if let Some(by) = e.multiply {
                n = gomath::pow(by, stacks);
            }
            n *= 1.0 + e.mastery * mastery * stacks / 100.0;
            (n != 1.0).then_some(Edit { how, n, add: None })
        }
    }
}

impl StatusEffect {
    /// Whether a `modify` is about this ability.
    pub fn picks(&self, a: &Ability) -> bool {
        // the holder's summons have those (game.forSummons)
        if self.r#type != "modify" || self.source == "summons" || !self.statuses.is_empty() {
            return false;
        }
        let own;
        let schools: &[String] = if a.schools.is_empty() && !a.school.is_empty() {
            own = [a.school.clone()];
            &own
        } else {
            &a.schools
        };
        if !self.school.is_empty() && !schools.contains(&self.school) {
            return false;
        }
        if !self.schools.is_empty() && !self.schools.iter().any(|s| schools.contains(s)) {
            return false;
        }
        if self.abilities.is_empty() && self.tag.is_empty() {
            return true;
        }
        self.abilities.contains(&a.id) || (!self.tag.is_empty() && a.tags.contains(&self.tag))
    }

    /// Whether a `modify` waits to see how many the ability hits.
    fn by_hits(&self) -> bool {
        (self.at_targets > 0 || self.per_target_hit != 0.0)
            && ["amount", "damage", "healing"].contains(&self.change.as_str())
    }

    /// Whether a `modify` does anything to an ability as it's used.
    fn changes_ability(&self) -> bool {
        !self.change.is_empty()
            || !self.add_effects.is_empty()
            || !self.overrides.is_empty()
            || !self.ignores.is_empty()
            || self.spent_as != 0.0
            || self.spent_as_max
            || self.spends_up_to != 0.0
            || self.by_extra_spent != 0.0
            || self.changes_crits()
    }

    /// Whether a `modify` changes how its ability's effects crit.
    fn changes_crits(&self) -> bool {
        self.always_crit
            || !self.always_crit_when.is_empty()
            || self.scales_with_crit
            || self.crit_multiplier != 0.0
    }
}

impl Class {
    /// An ability with what its user holds counted. It gives back the same ability, borrowed, if
    /// nothing changes it. `roll` gives numbers in [0, 1), for a `modify` with a `chance`.
    pub fn resolve<'a>(
        &self,
        a: &'a Ability,
        mods: &[Mod],
        mastery: f64,
        roll: &mut dyn FnMut() -> f64,
    ) -> Cow<'a, Ability> {
        let mut out = Cow::Borrowed(a);
        // Tags come first, as what they add can bring other changes in.
        for m in mods {
            if !m.effect.add_tags.is_empty() && m.effect.picks(&out) {
                out.to_mut().tags.extend(m.effect.add_tags.iter().cloned());
            }
        }
        let mut picked: Vec<&Mod> = Vec::new();
        for m in mods {
            if m.effect.picks(&out)
                && m.effect.changes_ability()
                && (m.effect.chance <= 0.0 || roll() < m.effect.chance)
            {
                picked.push(m);
            }
        }
        if picked.is_empty() && matches!(out, Cow::Borrowed(_)) {
            return out;
        }
        let o = out.to_mut();
        // What changes the ability's shape comes before its numbers, so they cover what's added.
        for m in &picked {
            o.reshape(&m.effect);
        }
        for e in &mut o.effects {
            if e.r#type == "status"
                && e.duration == 0.0
                && let Some(s) = self.status(&e.status)
            {
                e.duration = s.duration;
            }
        }
        for how in HOWS {
            for m in &picked {
                if let Some(d) = edits(m, mastery, how)
                    && !m.effect.change.is_empty()
                    && !m.effect.by_hits()
                {
                    o.change(&m.effect.change, &m.effect.resource, d);
                }
            }
        }
        for m in &picked {
            if m.effect.by_hits() {
                for e in &mut o.effects {
                    if e.is_changed_by(&m.effect.change) {
                        e.by_hits.push((*m).clone());
                    }
                }
            }
        }
        o.no_negatives();
        out
    }
}

impl Ability {
    /// Makes a `modify`'s changes to what an ability does, before its numbers change.
    fn reshape(&mut self, e: &StatusEffect) {
        override_ability(self, &e.overrides);
        self.effects.extend(e.add_effects.iter().cloned());
        self.ignores.extend(e.ignores.iter().cloned());
        if e.spent_as != 0.0 {
            self.spent_as = e.spent_as;
        }
        self.spent_as_max = self.spent_as_max || e.spent_as_max;
        self.spends_up_to += e.spends_up_to;
        if e.changes_crits() {
            for o in &mut self.effects {
                o.always_crit = o.always_crit || e.always_crit;
                o.always_crit_when.extend(e.always_crit_when.iter().cloned());
                o.scales_with_crit = o.scales_with_crit || e.scales_with_crit;
                if e.crit_multiplier != 0.0 {
                    o.crit_multiplier = e.crit_multiplier;
                }
            }
        }
        if e.by_extra_spent != 0.0 {
            self.by_extra_spent = e.by_extra_spent;
        }
    }

    /// Raises what changes took below nothing back to nothing.
    fn no_negatives(&mut self) {
        self.cooldown = self.cooldown.max(0.0);
        self.cast_time = self.cast_time.max(0.0);
        self.range.feet = self.range.feet.max(0.0);
        for c in &mut self.cost {
            c.amount = c.amount.max(0.0);
            c.percent = c.percent.max(0.0);
        }
        for e in &mut self.effects {
            e.radius = e.radius.max(0.0);
            e.cone = e.cone.max(0.0);
            e.duration = e.duration.max(0.0);
        }
    }
}

impl Effect {
    /// Whether a `change` of amounts covers this effect.
    fn is_changed_by(&self, change: &str) -> bool {
        let t = self.r#type.as_str();
        match change {
            "amount" => t == "damage" || t == "heal" || t == "resource" || t == "absorb",
            "damage" => t == "damage",
            "healing" => t == "heal",
            "absorb" => t == "absorb",
            "resourceGain" => t == "resource",
            _ => false,
        }
    }
}

impl StatusEffect {
    /// Whether a `modify` is judged on each target as its ability lands, since its conditions
    /// ask about the target.
    pub fn about_target(&self) -> bool {
        self.r#type == "modify" && self.when.iter().any(Condition::about_target)
    }
}

impl Effect {
    /// Makes a `modify` judged on the target change this effect's amount as it lands on one, if
    /// it changes this effect.
    pub fn on_target(&self, m: &Mod, mastery: f64, amount: &mut Amount) {
        let change = m.effect.change.as_str();
        if !self.is_changed_by(change) && (self.param.is_empty() || self.param != change) {
            return;
        }
        for how in HOWS {
            if let Some(d) = edits(m, mastery, how) {
                d.amount(amount);
            }
        }
    }
}

impl Ability {
    /// Makes one change to the numbers of an ability. A name it doesn't have is an effect's
    /// `param`.
    fn change(&mut self, name: &str, resource: &str, d: Edit) {
        match name {
            "cost" => {
                let mut found = false;
                for cost in &mut self.cost {
                    if resource.is_empty() || cost.resource == resource {
                        found = true;
                        if cost.percent > 0.0 {
                            d.number(&mut cost.percent);
                        } else {
                            d.number(&mut cost.amount);
                        }
                    }
                }
                if !found && !resource.is_empty() && d.how == How::Setting {
                    self.cost.push(Cost {
                        resource: resource.to_string(),
                        amount: d.n,
                        ..Cost::default()
                    });
                }
                return;
            }
            "cooldown" => return d.number(&mut self.cooldown),
            "castTime" => return d.number(&mut self.cast_time),
            "charges" => {
                self.charges = self.charges.max(1);
                return d.whole(&mut self.charges);
            }
            "range" => {
                d.number(&mut self.range.feet);
                if d.how == How::Setting {
                    self.range.melee = false;
                }
                return;
            }
            "channelDuration" | "channelTicks" => {
                if let Some(channel) = &mut self.channel {
                    if name == "channelDuration" {
                        d.number(&mut channel.duration);
                    } else {
                        d.whole(&mut channel.ticks);
                    }
                }
                return;
            }
            _ => {}
        }
        for e in &mut self.effects {
            match name {
                "amount" | "damage" | "healing" | "absorb" | "resourceGain" => {
                    if e.is_changed_by(name) {
                        d.amount(&mut e.amount);
                    }
                }
                "cone" => d.number(&mut e.cone),
                "radius" => d.number(&mut e.radius),
                "maxTargets" => {
                    if e.max > 0 {
                        d.whole(&mut e.max);
                    }
                }
                "duration" => {
                    if e.r#type == "status" {
                        d.number(&mut e.duration);
                    }
                }
                "critChance" => d.number(&mut e.crit_chance),
                "critDamage" => d.number(&mut e.crit_damage),
                _ => {
                    if e.param == name {
                        d.amount(&mut e.amount);
                    }
                }
            }
        }
    }
}

impl Effect {
    /// An effect's amount when its ability hit `count` units.
    pub fn amount_for(&self, count: i64) -> Amount {
        let mut out = shared(&self.amount, self.soft_cap, count);
        for m in &self.by_hits {
            if count < m.effect.at_targets {
                continue;
            }
            if m.effect.at_targets > 0 {
                for how in HOWS {
                    if let Some(d) = edits(m, m.mastery, how) {
                        d.amount(&mut out);
                    }
                }
            }
            if m.effect.per_target_hit != 0.0 {
                let mut more = m.effect.per_target_hit * count as f64;
                if m.effect.max_total > 0.0 {
                    more = more.min(m.effect.max_total);
                }
                out.scale(1.0 + more);
            }
        }
        out
    }
}

impl Class {
    /// A status with what the one applying it holds counted. `duration` takes the place of the
    /// status's own, if it's given.
    pub fn resolve_status(&self, s: &Status, duration: f64, mods: &[Mod], mastery: f64) -> Status {
        let mut out = s.clone();
        if duration > 0.0 {
            out.duration = duration;
        }
        let picked: Vec<&Mod> = mods
            .iter()
            .filter(|m| m.effect.r#type == "modify" && m.effect.statuses.contains(&s.id))
            .collect();
        if picked.is_empty() {
            return out;
        }
        let lasts = out.duration;
        for m in &picked {
            override_status(&mut out, &m.effect.overrides);
            out.effects.extend(m.effect.status_effects.iter().cloned());
        }
        if duration > 0.0 {
            out.duration = duration;
        } else if out.duration == 0.0 {
            out.duration = lasts;
        }
        for how in HOWS {
            for m in &picked {
                let Some(d) = edits(m, mastery, how) else {
                    continue;
                };
                if m.effect.change.is_empty() {
                    continue;
                }
                match m.effect.change.as_str() {
                    "duration" => d.number(&mut out.duration),
                    "maxStacks" => d.whole(&mut out.max_stacks),
                    "tickRate" => {
                        out.tick_rate = out.tick_rate.max(0.0);
                        if out.tick_rate == 0.0 {
                            out.tick_rate = 1.0;
                        }
                        d.number(&mut out.tick_rate);
                    }
                    change => {
                        for e in &mut out.effects {
                            if e.param == change {
                                Arc::make_mut(e).change_param(d);
                            }
                        }
                    }
                }
            }
        }
        out.duration = out.duration.max(0.0);
        out
    }
}

/// Puts an override's JSON in place of a field: `null` leaves it empty, and JSON that doesn't read
/// as the field is logged and leaves it empty too.
fn put<T: DeserializeOwned + Default>(field: &mut T, name: &str, text: &Value) {
    *field = T::default();
    if text.is_null() {
        return;
    }
    match T::deserialize(text) {
        Ok(v) => *field = v,
        Err(e) => eprintln!("combat: bad override of {name}: {e}"),
    }
}

/// Replaces those keys of a definition, by their names in its JSON. `null` removes one, and a key
/// it hasn't got means nothing: the game doesn't read that key yet.
macro_rules! overrides {
    ($into:expr, $keys:expr, { $($name:literal => $field:ident),* $(,)? }) => {
        $(
            if let Some(text) = $keys.get($name) {
                put(&mut $into.$field, $name, text);
            }
        )*
    };
}

fn override_ability(a: &mut Ability, keys: &BTreeMap<String, Value>) {
    if keys.is_empty() {
        return;
    }
    overrides!(a, keys, {
        "id" => id,
        "name" => name,
        "description" => description,
        "level" => level,
        "school" => school,
        "schools" => schools,
        "target" => target,
        "range" => range,
        "minRange" => min_range,
        "facing" => facing,
        "creatureTypes" => creature_types,
        "castTime" => cast_time,
        "castWhileMoving" => cast_while_moving,
        "keepsStealth" => keeps_stealth,
        "byQuest" => by_quest,
        "noCrit" => no_crit,
        "channel" => channel,
        "gcd" => gcd,
        "gcdHasted" => gcd_hasted,
        "cooldown" => cooldown,
        "cooldownHasted" => cooldown_hasted,
        "cooldownGroup" => cooldown_group,
        "charges" => charges,
        "cost" => cost,
        "speed" => speed,
        "effects" => effects,
        "requires" => requires,
        "tags" => tags,
        "animation" => animation,
        "extraTargets" => extra_targets,
        "whileCasting" => while_casting,
        "whileControlled" => while_controlled,
        "replaces" => replaces,
        "levelCurve" => level_curve,
    });
}

fn override_status(s: &mut Status, keys: &BTreeMap<String, Value>) {
    if keys.is_empty() {
        return;
    }
    overrides!(s, keys, {
        "id" => id,
        "name" => name,
        "kind" => kind,
        "dispel" => dispel,
        "tags" => tags,
        "duration" => duration,
        "effects" => effects,
        "stacking" => stacking,
        "maxStacks" => max_stacks,
        "limit" => limit,
        "leash" => leash,
        "group" => group,
        "breaksOn" => breaks_on,
        "pose" => pose,
        "noCrit" => no_crit,
        "keptThroughDeath" => kept_through_death,
        "keptBy" => kept_by,
        "consumedBy" => consumed_by,
    });
}

impl StatusEffect {
    /// Changes the number a status effect's `param` names.
    fn change_param(&mut self, d: Edit) {
        if self.r#type == "periodic" {
            d.amount(&mut self.amount);
        } else if !self.from_stat.is_empty() {
            d.number(&mut self.share);
        } else if let Some(n) = &mut self.multiply {
            d.number(n);
        } else {
            d.number(&mut self.add);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;
    use std::sync::Arc;

    use super::super::testutil::*;
    use super::super::*;

    const STRIKE_JSON: &str = r#"{"id":"hit","tags":["spender"],"school":"holy","castTime":2,"cooldown":10,"range":10,
	"cost":[{"resource":"grit","amount":3},{"resource":"mana","percent":10}],
	"effects":[{"type":"damage","param":"blow","amount":{"base":100,"attackPower":1}},{"type":"heal","amount":50},{"type":"status","status":"mark"}]}"#;

    fn never_called() -> impl FnMut() -> f64 {
        || panic!("rolled for a modify with no chance")
    }

    #[test]
    fn resolve_changes_numbers() {
        let c = Class {
            statuses: vec![Status {
                id: "mark".into(),
                duration: 6.0,
                ..Status::default()
            }],
            ..Class::default()
        };
        let a = ability(STRIKE_JSON);
        let got = c.resolve(
            &a,
            &mods_from(&[
                r#"{"type":"modify","abilities":["hit"],"change":"castTime","add":-0.5}"#,
                r#"{"type":"modify","tag":"spender","change":"cooldown","multiply":0.5}"#,
                r#"{"type":"modify","tag":"spender","change":"cost","resource":"grit","add":1}"#,
                r#"{"type":"modify","tag":"spender","change":"cost","multiply":2}"#,
                r#"{"type":"modify","tag":"spender","change":"cost","resource":"rage","set":7}"#,
                r#"{"type":"modify","tag":"spender","change":"damage","multiply":2}"#,
                r#"{"type":"modify","tag":"spender","change":"healing","add":5}"#,
                r#"{"type":"modify","tag":"spender","change":"range","set":30}"#,
                r#"{"type":"modify","tag":"spender","change":"duration","add":4}"#,
                r#"{"type":"modify","tag":"spender","change":"critChance","add":15}"#,
                r#"{"type":"modify","tag":"spender","change":"charges","add":1}"#,
                r#"{"type":"modify","tag":"other","change":"cooldown","set":1}"#,
                r#"{"type":"modify","tag":"spender","change":"cooldown","add":1,"chance":0.5}"#,
            ]),
            0.0,
            &mut always(0.99),
        );
        assert!(matches!(got, Cow::Owned(_)), "gave back the same ability");
        assert!(
            got.cast_time == 1.5 && got.cooldown == 5.0 && got.range.feet == 30.0 && got.charges == 2,
            "{got:?}"
        );
        assert!(
            got.cost[0].amount == 8.0
                && got.cost[1].percent == 20.0
                && got.cost.len() == 3
                && got.cost[2].amount == 14.0,
            "cost {:?}",
            got.cost
        );
        let hit = &got.effects[0];
        assert!(
            hit.amount.min == 200.0 && hit.amount.attack_power == 2.0 && hit.crit_chance == 15.0,
            "damage {hit:?}"
        );
        assert!(
            got.effects[1].amount.min == 55.0 && got.effects[2].duration == 10.0,
            "effects {:?}",
            got.effects
        );
        assert!(
            a.cast_time == 2.0
                && a.cost[0].amount == 3.0
                && a.effects[0].amount.min == 100.0
                && a.cost.len() == 2,
            "changed the class's own ability: {a:?}"
        );
    }

    #[test]
    fn resolve_leaves_alone_what_it_does_not_pick() {
        let a = ability(STRIKE_JSON);
        let got = Class::default().resolve(
            &a,
            &mods_from(&[
                r#"{"type":"modify","tag":"other","change":"cooldown","set":1}"#,
                r#"{"type":"modify","school":"frost","change":"cooldown","set":1}"#,
                r#"{"type":"modify","statuses":["hit"],"change":"cooldown","set":1}"#,
                r#"{"type":"modify","tag":"spender"}"#,
            ]),
            0.0,
            &mut never_called(),
        );
        assert!(matches!(got, Cow::Borrowed(b) if std::ptr::eq(b, &a)), "{got:?}");
    }

    #[test]
    fn resolve_order_mastery_and_param() {
        let a = ability(STRIKE_JSON);
        let got = Class::default().resolve(
            &a,
            &mods_from(&[
                r#"{"type":"modify","tag":"spender","change":"cooldown","multiply":2}"#,
                r#"{"type":"modify","tag":"spender","change":"cooldown","add":1}"#,
                r#"{"type":"modify","tag":"spender","change":"cooldown","set":4}"#,
                r#"{"type":"modify","tag":"spender","change":"damage","mastery":1}"#,
                r#"{"type":"modify","tag":"spender","change":"blow","multiply":2}"#,
                r#"{"type":"modify","tag":"spender","change":"healing","addAmount":{"attackPower":0.5}}"#,
                r#"{"type":"modify","tag":"spender","change":"castTime","add":-9}"#,
                r#"{"type":"modify","tag":"spender","addTags":["late"]}"#,
                r#"{"type":"modify","tag":"late","change":"charges","set":3}"#,
            ]),
            10.0,
            &mut always(0.0),
        );
        assert_eq!(got.cooldown, 10.0, "cooldown, want (4 + 1) x 2");
        assert!(
            (got.effects[0].amount.min - 220.0).abs() <= 1e-9,
            "amount = {}, want 100 x 1.1 x 2",
            got.effects[0].amount.min
        );
        assert!(
            got.effects[1].amount.attack_power == 0.5 && got.cast_time == 0.0 && got.charges == 3,
            "{got:?}"
        );
    }

    #[test]
    fn amount_for_counts_hits() {
        let a = ability(STRIKE_JSON);
        let got = Class::default().resolve(
            &a,
            &mods_from(&[
                r#"{"type":"modify","tag":"spender","change":"damage","atTargets":3,"multiply":2}"#,
                r#"{"type":"modify","tag":"spender","change":"damage","perTargetHit":0.1,"maxTotal":0.3}"#,
            ]),
            0.0,
            &mut never_called(),
        );
        for (count, want) in [(1, 110.0), (2, 120.0), (3, 260.0), (5, 260.0)] {
            let n = got.effects[0].amount_for(count);
            assert!(
                (n.min - want).abs() <= 1e-9,
                "{count} hit: {}, want {want}",
                n.min
            );
        }
        assert_eq!(got.effects[1].amount_for(5).min, 50.0, "changed a heal");
    }

    #[test]
    fn resolve_status_changes_numbers() {
        let effect = |stat: &str, multiply: Option<f64>, add: f64, param: &str| {
            Arc::new(StatusEffect {
                r#type: "stat".into(),
                stat: stat.into(),
                multiply,
                add,
                param: param.into(),
                ..StatusEffect::default()
            })
        };
        let s = Status {
            id: "slow".into(),
            duration: 6.0,
            max_stacks: 3,
            effects: vec![
                effect("damageTaken", Some(2.0), 0.0, "hurt"),
                effect("armor", None, 5.0, "plate"),
            ],
            ..Status::default()
        };
        let got = Class::default().resolve_status(
            &s,
            0.0,
            &mods_from(&[
                r#"{"type":"modify","statuses":["slow"],"change":"duration","add":4}"#,
                r#"{"type":"modify","statuses":["slow"],"change":"maxStacks","set":5}"#,
                r#"{"type":"modify","statuses":["slow"],"change":"hurt","add":1}"#,
                r#"{"type":"modify","statuses":["slow"],"change":"plate","multiply":2}"#,
                r#"{"type":"modify","statuses":["other"],"change":"duration","set":1}"#,
            ]),
            0.0,
        );
        assert!(
            got.duration == 10.0
                && got.max_stacks == 5
                && got.effects[0].multiply == Some(3.0)
                && got.effects[1].add == 10.0,
            "{got:?}"
        );
        assert!(
            s.duration == 6.0 && s.effects[0].multiply == Some(2.0) && s.effects[1].add == 5.0,
            "changed the class's own status: {s:?}"
        );
        assert_eq!(
            Class::default().resolve_status(&s, 9.0, &[], 0.0).duration,
            9.0,
            "given duration"
        );
    }

    #[test]
    fn resolve_changes_what_an_ability_is() {
        let a = ability(STRIKE_JSON);
        let got = Class::default().resolve(
            &a,
            &mods_from(&[
                r#"{"type":"modify","tag":"spender","overrides":{"school":"physical","animation":"dualAttack"}}"#,
                r#"{"type":"modify","tag":"spender","overrides":{"school":"frost","tags":["spender","cold"]}}"#,
                r#"{"type":"modify","tag":"spender","overrides":{"cost":null,"whileControlled":true}}"#,
                r#"{"type":"modify","tag":"spender","addEffects":[{"type":"damage","affects":"self","amount":10}]}"#,
                r#"{"type":"modify","tag":"spender","change":"damage","multiply":2}"#,
                r#"{"type":"modify","tag":"spender","ignores":["cooldown","requires"]}"#,
            ]),
            0.0,
            &mut never_called(),
        );
        assert!(
            got.school == "frost"
                && got.animation == "dualAttack"
                && got.tags.len() == 2
                && got.cost.is_empty()
                && got.while_controlled,
            "{got:?}"
        );
        assert!(
            got.effects.len() == 4 && got.effects[3].affects == "self" && got.effects[3].amount.min == 20.0,
            "effects {:?}",
            got.effects
        );
        assert_eq!(got.ignores.len(), 2, "{got:?}");
        assert!(
            a.school == "holy" && a.effects.len() == 3 && a.cost.len() == 2 && a.ignores.is_empty(),
            "changed the class's own ability: {a:?}"
        );
    }

    #[test]
    fn resolve_status_changes_what_it_is() {
        let s = Status {
            id: "slow".into(),
            duration: 6.0,
            stacking: "refresh".into(),
            ..Status::default()
        };
        let got = Class::default().resolve_status(
            &s,
            0.0,
            &mods_from(&[
                r#"{"type":"modify","statuses":["slow"],"overrides":{"stacking":"stack","maxStacks":3,"dispel":null}}"#,
                r#"{"type":"modify","statuses":["slow"],"statusEffects":[{"type":"stat","stat":"block","add":5}]}"#,
            ]),
            0.0,
        );
        assert!(
            got.stacking == "stack"
                && got.max_stacks == 3
                && got.duration == 6.0
                && got.effects.len() == 1
                && got.effects[0].add == 5.0,
            "{got:?}"
        );
        assert!(
            s.stacking == "refresh" && s.effects.is_empty(),
            "changed the class's own status: {s:?}"
        );
    }
}

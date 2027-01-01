//! Conditions: what an ability's `requires` and an effect's `when` ask of the fight. The client
//! reads them too, in client/src/play/conditions.js, and both run testdata/conditions.json.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::nil_vec;

/// One condition. Those this doesn't read yet hold.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Condition {
    pub health: String,
    pub below: Option<f64>,
    pub above: Option<f64>,
    pub status: String,
    pub on: String,
    pub stacks: i64,
    /// With status, holds while it has under this many seconds left. One that never runs out
    /// doesn't.
    pub ends_within: Option<f64>,
    /// With status, "anyone" counts the status whoever put it on. Left out, only yours counts.
    pub from: String,
    /// Holds while this ability of yours has a charge, waiting on no cooldown.
    pub ready: String,
    /// With resource, holds while you have all of it there is.
    pub full: bool,
    pub not: Option<Box<Condition>>,
    #[serde(serialize_with = "nil_vec")]
    pub any_of: Vec<Condition>,
    pub target_is: String,
    pub state: String,
    pub in_combat: Option<bool>,
    pub stealthed: Option<bool>,
    pub position: String,
    pub since: String,
    pub resource: String,
    pub percent: bool,
    pub wielding: String,

    // About the fight so far, which only the server knows.
    pub holders: String,
    pub at_least: Option<f64>,
    pub at_most: Option<f64>,
    #[serde(serialize_with = "nil_vec")]
    pub units_out: Vec<String>,
    pub in_effect_area: String,
    pub spent_at_least: Option<f64>,
    pub targets_hit_at_least: Option<i64>,
    pub outcome: String,
    pub target_health_below_mine: bool,
    pub group: String,
    /// Holds while `on` is a mob of one of these classifications (normal, elite and the rest),
    /// never a player.
    #[serde(serialize_with = "nil_vec")]
    pub classification: Vec<String>,
    /// Holds while the target is within `within` ft of one of your summons of these units.
    #[serde(serialize_with = "nil_vec")]
    pub near_units: Vec<String>,
    pub within: f64,
    /// Holds while a mob is attacking you, someone other than you, anyone, or no one: you,
    /// other, anyone or none.
    pub attacking: String,
}

/// What conditions ask about someone.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Unit {
    pub health: f64,
    pub max_health: f64,
    /// Stacks of the statuses you put on it, by id.
    pub statuses: BTreeMap<String, i64>,
    /// Stacks of the statuses anyone put on it, by id: the most any one put on.
    pub anyones: BTreeMap<String, i64>,
    /// What of a condition's `state`s are true of it.
    pub state: Vec<String>,
    /// How many seconds its statuses have left, by id, leaving out those that never run out. None
    /// when it isn't known.
    pub ends: Option<BTreeMap<String, f64>>,
    /// And those anyone put on it, the longest any has left.
    pub anyones_ends: Option<BTreeMap<String, f64>>,
    /// A mob's, normal when its creature says none, and empty for a player.
    pub classification: String,
    /// Whom a mob is attacking: you, other, or "" for no one. None when it isn't known, as on the
    /// client, and then a condition on it holds.
    pub attacking: Option<String>,
}

/// How much of a resource someone has.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ResourceAmount {
    pub have: f64,
    pub max: f64,
}

/// What conditions are read against. target is None with no one targeted.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Facts {
    #[serde(rename = "self")]
    pub self_: Unit,
    pub target: Option<Unit>,
    pub target_is: Vec<String>,
    /// behind or inFront of the target.
    pub position: String,
    /// Seconds, leaving out what's never happened.
    pub since: BTreeMap<String, f64>,
    pub resources: BTreeMap<String, ResourceAmount>,
    /// What you hold: oneHanded, twoHanded, shield or dual. None when it isn't known.
    pub wielding: Option<Vec<String>>,
    /// Your abilities waiting on a cooldown, with no charge to use.
    pub cooling: Vec<String>,

    // What the server knows, in the middle of a use. None when a condition's asked about
    // something that isn't there to ask, like before an ability has landed: those hold.
    /// Units holding each status from you.
    #[serde(skip)]
    pub holders: Option<BTreeMap<String, i64>>,
    /// Your summons out, by unit.
    #[serde(skip)]
    pub units_out: Option<BTreeMap<String, i64>>,
    /// Status groups on you.
    #[serde(skip)]
    pub groups: Option<BTreeMap<String, bool>>,
    /// And on your target.
    #[serde(skip)]
    pub target_groups: Option<BTreeMap<String, bool>>,
    /// Abilities of yours whose effect area your target's in.
    #[serde(skip)]
    pub in_effect_areas: Option<BTreeMap<String, bool>>,
    /// How far your target is from your nearest summon of each unit, ft.
    #[serde(skip)]
    pub target_near: Option<BTreeMap<String, f64>>,
    #[serde(skip)]
    pub used: Option<UseSoFar>,
}

/// What an ability has done by now, for conditions on its effects.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct UseSoFar {
    pub spent: f64,
    pub hits: i64,
    pub crit: bool,
    pub survived: bool,
    /// A hit has landed, so there's an outcome to ask about.
    pub landed: bool,
}

fn in_range(n: f64, c: &Condition) -> bool {
    c.below.is_none_or(|b| n < b) && c.above.is_none_or(|a| n > a)
}

fn has(list: &[String], want: &str) -> bool {
    list.iter().any(|s| s == want)
}

impl Condition {
    /// Whether it asks about the target, itself or in a part.
    pub fn about_target(&self) -> bool {
        self.on == "target"
            || self.not.as_ref().is_some_and(|c| c.about_target())
            || self.any_of.iter().any(Condition::about_target)
    }

    fn reads(&self) -> bool {
        !self.health.is_empty()
            || !self.status.is_empty()
            || self.not.is_some()
            || !self.any_of.is_empty()
            || !self.target_is.is_empty()
            || !self.state.is_empty()
            || self.in_combat.is_some()
            || self.stealthed.is_some()
            || !self.position.is_empty()
            || !self.since.is_empty()
            || !self.resource.is_empty()
            || !self.holders.is_empty()
            || !self.in_effect_area.is_empty()
            || self.spent_at_least.is_some()
            || self.targets_hit_at_least.is_some()
            || !self.outcome.is_empty()
            || self.target_health_below_mine
            || !self.group.is_empty()
            || !self.wielding.is_empty()
            || !self.units_out.is_empty()
            || !self.near_units.is_empty()
            || !self.classification.is_empty()
            || !self.ready.is_empty()
            || !self.attacking.is_empty()
    }

    /// Whether a condition holds.
    pub fn holds(&self, f: &Facts) -> bool {
        let c = self;
        if !c.reads() {
            return true;
        }
        let who = if c.on == "target" || c.health == "target" {
            f.target.as_ref()
        } else {
            Some(&f.self_)
        };
        if let Some(not) = &c.not {
            return !not.reads() || !not.holds(f);
        }
        if !c.any_of.is_empty() {
            return c.any_of.iter().any(|each| each.holds(f));
        }
        if !c.holders.is_empty() {
            let Some(holders) = &f.holders else {
                return true;
            };
            let n = holders.get(&c.holders).copied().unwrap_or(0) as f64;
            return c.at_least.is_none_or(|l| n >= l) && c.at_most.is_none_or(|m| n <= m);
        }
        if !c.units_out.is_empty() {
            let Some(out) = &f.units_out else {
                return true;
            };
            return c.units_out.iter().any(|id| out.get(id).copied().unwrap_or(0) > 0);
        }
        if !c.near_units.is_empty() {
            let Some(near) = &f.target_near else {
                return true;
            };
            return c
                .near_units
                .iter()
                .any(|id| near.get(id).is_some_and(|&ft| ft <= c.within));
        }
        if !c.in_effect_area.is_empty() {
            return f
                .in_effect_areas
                .as_ref()
                .is_none_or(|areas| areas.get(&c.in_effect_area).copied().unwrap_or(false));
        }
        if let Some(least) = c.spent_at_least {
            return f.used.is_none_or(|u| u.spent >= least);
        }
        if let Some(least) = c.targets_hit_at_least {
            return f.used.is_none_or(|u| u.hits >= least);
        }
        if !c.outcome.is_empty() {
            let Some(used) = f.used.filter(|u| u.landed) else {
                return true;
            };
            if c.outcome == "crit" {
                return used.crit;
            }
            return used.survived;
        }
        if c.target_health_below_mine {
            return f.target.as_ref().is_none_or(|t| t.health < f.self_.health);
        }
        if !c.group.is_empty() {
            let groups = if c.on == "target" {
                &f.target_groups
            } else {
                &f.groups
            };
            return groups
                .as_ref()
                .is_none_or(|g| g.get(&c.group).copied().unwrap_or(false));
        }
        if !c.health.is_empty() {
            return who.is_some_and(|w| w.max_health > 0.0 && in_range(100.0 * w.health / w.max_health, c));
        }
        if !c.status.is_empty() {
            return who.is_some_and(|w| {
                let (held, ends) = match c.from == "anyone" {
                    true => (&w.anyones, &w.anyones_ends),
                    false => (&w.statuses, &w.ends),
                };
                held.get(&c.status).copied().unwrap_or(0) >= c.stacks.max(1) && ends_within(ends, c)
            });
        }
        if !c.ready.is_empty() {
            return !has(&f.cooling, &c.ready);
        }
        if !c.target_is.is_empty() {
            return has(&f.target_is, &c.target_is);
        }
        if !c.state.is_empty() {
            return who.is_some_and(|w| has(&w.state, &c.state));
        }
        if !c.attacking.is_empty() {
            return who.is_some_and(|w| {
                w.attacking.as_ref().is_none_or(|a| match c.attacking.as_str() {
                    "anyone" => !a.is_empty(),
                    "none" => a.is_empty(),
                    want => a == want,
                })
            });
        }
        if !c.classification.is_empty() {
            return who
                .is_some_and(|w| !w.classification.is_empty() && has(&c.classification, &w.classification));
        }
        if let Some(in_combat) = c.in_combat {
            return has(&f.self_.state, "inCombat") == in_combat;
        }
        if let Some(stealthed) = c.stealthed {
            return has(&f.self_.state, "stealthed") == stealthed;
        }
        if !c.position.is_empty() {
            return f.target.is_some() && f.position == c.position;
        }
        if !c.wielding.is_empty() {
            return f.wielding.as_ref().is_none_or(|w| has(w, &c.wielding));
        }
        if !c.since.is_empty() {
            let Some(&seconds) = f.since.get(&c.since) else {
                return c.above.is_some(); // it's been forever
            };
            return in_range(seconds, c);
        }
        let Some(r) = f.resources.get(&c.resource) else {
            return false;
        };
        if c.full {
            return r.max > 0.0 && r.have >= r.max;
        }
        if c.percent {
            return r.max > 0.0 && in_range(100.0 * r.have / r.max, c);
        }
        in_range(r.have, c)
    }
}

/// Whether a status's condition holds on how long it has left.
fn ends_within(ends: &Option<BTreeMap<String, f64>>, c: &Condition) -> bool {
    let (Some(within), Some(ends)) = (c.ends_within, ends) else {
        return true;
    };
    ends.get(&c.status).is_some_and(|&left| left < within)
}

/// The first condition that doesn't hold, or None if every one does.
pub fn all<'a>(list: &'a [Condition], f: &Facts) -> Option<&'a Condition> {
    list.iter().find(|c| !c.holds(f))
}

impl Condition {
    /// What's wrong, for a condition that doesn't hold. name gives a status's name by id.
    pub fn why(&self, name: &dyn Fn(&str) -> String) -> String {
        let c = self;
        let high = c.below.is_some();
        let (who, whose) = if c.on == "target" || c.health == "target" {
            ("your target", "your target's")
        } else {
            ("you", "your")
        };
        if let Some(not) = &c.not
            && !not.units_out.is_empty()
        {
            return format!("you already have {} out", name(&not.units_out[0]));
        }
        if let Some(not) = &c.not
            && !not.status.is_empty()
        {
            if not.on == "target" {
                return format!("your target already has {}", name(&not.status));
            }
            return format!("you already have {}", name(&not.status));
        }
        if !c.health.is_empty() {
            if high {
                return format!("{whose} health is too high");
            }
            return format!("{whose} health is too low");
        }
        if !c.status.is_empty() && c.ends_within.is_some() {
            return format!("{whose} {} has too long left", name(&c.status));
        }
        if !c.status.is_empty() {
            if who == "you" {
                return format!("you need {}", name(&c.status));
            }
            return format!("your target needs {}", name(&c.status));
        }
        if !c.near_units.is_empty() {
            return format!("your target needs to be near {}", name(&c.near_units[0]));
        }
        if let Some(in_combat) = c.in_combat {
            if in_combat {
                return "you need to be in combat".into();
            }
            return "you can't do that in combat".into();
        }
        if let Some(stealthed) = c.stealthed {
            if stealthed {
                return "you need to be stealthed".into();
            }
            return "you can't do that while stealthed".into();
        }
        if !c.position.is_empty() {
            if c.position == "behind" {
                return "you need to be behind your target".into();
            }
            return "you need to be in front of your target".into();
        }
        if !c.ready.is_empty() {
            return format!("{} isn't ready yet", name(&c.ready));
        }
        if !c.resource.is_empty() && c.full {
            return format!("your {} isn't full", c.resource);
        }
        if !c.resource.is_empty() {
            if high {
                return format!("you have too much {}", c.resource);
            }
            return format!("not enough {}", c.resource);
        }
        if !c.target_is.is_empty() {
            return "you can't use that on this target".into();
        }
        if !c.units_out.is_empty() {
            return format!("you need {} out", name(&c.units_out[0]));
        }
        if !c.wielding.is_empty() {
            return match c.wielding.as_str() {
                "shield" => "you need a shield",
                "dual" => "you need a weapon in each hand",
                "twoHanded" => "you need a two-handed weapon",
                "oneHanded" => "you need a one-handed weapon",
                _ => "",
            }
            .into();
        }
        "you can't do that now".into()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde::Deserialize;

    use super::super::testutil::*;
    use super::super::*;

    #[derive(Deserialize)]
    struct Case {
        name: String,
        condition: Condition,
        holds: bool,
        #[serde(flatten)]
        facts: Facts,
    }

    #[test]
    fn conditions() {
        let cases: Vec<Case> = serde_json::from_str(&testdata("conditions.json")).unwrap();
        for c in cases {
            assert_eq!(c.condition.holds(&c.facts), c.holds, "{}: holds", c.name);
        }
    }

    #[test]
    fn a_status_from_anyone_counts_whoever_put_it_on() {
        let c = |from: &str| Condition {
            status: "called".into(),
            on: "self".into(),
            from: from.into(),
            ends_within: Some(10.0),
            ..Condition::default()
        };
        let f = Facts {
            self_: Unit {
                anyones: BTreeMap::from([("called".to_string(), 1)]),
                anyones_ends: Some(BTreeMap::from([("called".to_string(), 5.0)])),
                ends: Some(BTreeMap::new()),
                ..Unit::default()
            },
            ..Facts::default()
        };
        assert!(c("anyone").holds(&f), "another's status didn't count");
        assert!(!c("").holds(&f), "another's status counted as yours");
        let mut late = f.clone();
        late.self_.anyones_ends = Some(BTreeMap::from([("called".to_string(), 20.0)]));
        assert!(!c("anyone").holds(&late), "it had too long left");
    }

    #[test]
    fn why_a_condition_doesnt_hold() {
        let name = |_: &str| "Vigil".to_string();
        let twenty = Some(20.0);
        let cond = |f: &dyn Fn(&mut Condition)| {
            let mut c = Condition::default();
            f(&mut c);
            c
        };
        for (want, c) in [
            (
                "your target's health is too high",
                cond(&|c| {
                    c.health = "target".into();
                    c.below = twenty;
                }),
            ),
            (
                "you already have Vigil",
                cond(&|c| {
                    c.not = Some(Box::new(Condition {
                        status: "a".into(),
                        on: "self".into(),
                        ..Condition::default()
                    }))
                }),
            ),
            (
                "your target needs Vigil",
                cond(&|c| {
                    c.status = "a".into();
                    c.on = "target".into();
                }),
            ),
            (
                "you need Vigil",
                cond(&|c| {
                    c.status = "a".into();
                    c.on = "self".into();
                }),
            ),
            (
                "not enough mana",
                cond(&|c| {
                    c.resource = "mana".into();
                    c.above = twenty;
                }),
            ),
            ("you can't do that now", cond(&|c| c.state = "casting".into())),
            (
                "your target's Vigil has too long left",
                cond(&|c| {
                    c.status = "a".into();
                    c.on = "target".into();
                    c.ends_within = twenty;
                }),
            ),
            ("Vigil isn't ready yet", cond(&|c| c.ready = "a".into())),
            (
                "your rage isn't full",
                cond(&|c| {
                    c.resource = "rage".into();
                    c.full = true;
                }),
            ),
        ] {
            assert_eq!(c.why(&name), want);
        }
    }

    /// nearUnits holds while the target is within reach of one of your summons of those units, and
    /// holds when the server doesn't know where they are, as its other conditions do.
    #[test]
    fn near_units() {
        let c = Condition {
            near_units: strs(&["mist"]),
            within: 40.0,
            ..Condition::default()
        };
        let near = |list: &[(&str, f64)]| -> BTreeMap<String, f64> {
            list.iter().map(|&(k, v)| (k.to_string(), v)).collect()
        };
        for (near, want) in [
            (None, true),
            (Some(near(&[])), false),
            (Some(near(&[("mist", 30.0)])), true),
            (Some(near(&[("mist", 50.0)])), false),
            (Some(near(&[("wolf", 5.0)])), false),
        ] {
            let f = Facts {
                target_near: near.clone(),
                ..Facts::default()
            };
            assert_eq!(c.holds(&f), want, "near {near:?}");
        }
        assert_eq!(
            c.why(&|_| "Mist".to_string()),
            "your target needs to be near Mist"
        );
    }

    /// A player has no classification, so a condition on one never holds of a player.
    #[test]
    fn a_player_has_no_classification() {
        let c = Condition {
            classification: strs(&["normal"]),
            ..Condition::default()
        };
        let f = Facts {
            self_: Unit {
                health: 1.0,
                max_health: 1.0,
                ..Unit::default()
            },
            ..Facts::default()
        };
        assert!(!c.holds(&f), "a player counted as a normal mob");
    }
}

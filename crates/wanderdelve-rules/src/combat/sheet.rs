//! Sheets: a unit's stats with the statuses it holds counted, and its resources' pools.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::{
    Ability, Resource, Stats, StatusEffect, decay_of, haste_factor_of, health_per_stamina, max_resource,
    rating_per_point, regen_of,
};
use crate::gomath;

/// What a narrowed stat asks about the hit it might change.
#[derive(Debug, Clone, Default)]
pub struct HitContext<'a> {
    pub schools: Vec<String>,
    pub category: String,
    /// None for a swing or a status's own hit.
    pub ability: Option<&'a Ability>,
    /// The status doing it, if one is.
    pub status: String,
    /// What kinds of hit it counts as: auto, ability, melee and the rest.
    pub kinds: Vec<String>,
    /// The unit at the other end of the hit.
    pub other: i64,

    /// How many the ability hit.
    pub hits: i64,

    /// What a `modify` adds to this hit, in points.
    pub crit_chance: f64,
    pub crit_damage: f64,
    /// How many more points of it miss.
    pub extra_miss: f64,

    pub always_crit: bool,
    /// It never crits, which wins over always_crit.
    pub no_crit: bool,
    pub scales_with_crit: bool,
    /// Its crits do this many times as much, in place of the usual.
    pub crit_multiplier: f64,
}

impl StatusEffect {
    /// Whether a stat only counts for some hits.
    fn narrowed(&self) -> bool {
        self.caster_only
            || !self.school.is_empty()
            || !self.schools.is_empty()
            || !self.hit.is_empty()
            || !self.category.is_empty()
            || !self.categories.is_empty()
            || !self.abilities.is_empty()
            || !self.tag.is_empty()
            || !self.statuses.is_empty()
    }

    /// Whether a stat counts for a hit, or with no hit, whatever's going on. `from` put the status
    /// on.
    pub fn applies(&self, h: Option<&HitContext>, from: i64) -> bool {
        if self.source == "summons" {
            return false; // it's for the holder's summons (game.forSummons)
        }
        if !self.narrowed() {
            return true;
        }
        let Some(h) = h else {
            return false;
        };
        if (self.caster_only && h.other != from)
            || (!self.school.is_empty() && !h.schools.contains(&self.school))
            || (!self.schools.is_empty() && !self.schools.iter().any(|s| h.schools.contains(s)))
            || (!self.hit.is_empty() && !h.kinds.contains(&self.hit))
            || (!self.category.is_empty() && h.category != self.category)
            || (!self.categories.is_empty() && !self.categories.contains(&h.category))
            || (!self.statuses.is_empty() && !self.statuses.contains(&h.status))
        {
            return false;
        }
        if !self.abilities.is_empty() || !self.tag.is_empty() {
            let Some(a) = h.ability else {
                return false;
            };
            return self.abilities.contains(&a.id) || (!self.tag.is_empty() && a.tags.contains(&self.tag));
        }
        true
    }
}

/// A stat effect that counts right now, from a status held.
#[derive(Debug, Clone, Default)]
pub struct Mod {
    pub effect: Arc<StatusEffect>,
    pub stacks: i64,
    /// What the ability that applied it spent.
    pub spent: f64,
    /// The stats of whoever applied the status, for `ofCaster`.
    pub caster: Option<Arc<Stats>>,
    /// The holder's, on a `modify` waiting to see how many an ability hits.
    pub mastery: f64,
}

/// Gear stats feed what's worked out from them, so statuses change them first.
const GEAR_STATS: &[&str] = &[
    "strength",
    "agility",
    "intellect",
    "stamina",
    "armor",
    "critRating",
    "hasteRating",
    "masteryRating",
    "versatilityRating",
    "leechRating",
    "avoidanceRating",
    "speedRating",
];

/// Stats kept and changed, and read by name from others where something needs them.
const OTHER_STATS: &[&str] = &[
    "armor",
    "critRating",
    "hasteRating",
    "masteryRating",
    "versatilityRating",
    "leechRating",
    "avoidanceRating",
    "speedRating",
    "haste",
    "mastery",
    "versatility",
    "avoidance",
    "stealth",
    "detection",
    "threat",
    "gcdHaste",
    "questXp",
    "reputationGain",
    "questGold",
    "noticed",
    "breath",
    "spellResist",
    "controlReduction",
    "blockShare",
];

impl Stats {
    /// Where a stat's kept, among those with fields of their own. Resource stats aren't kept here.
    fn own_field(&self, name: &str) -> Option<f64> {
        Some(match name {
            "strength" => self.strength,
            "agility" => self.agility,
            "intellect" => self.intellect,
            "stamina" => self.stamina,
            "attackPower" => self.attack_power,
            "spellPower" => self.spell_power,
            "maxHealth" => self.max_health,
            "critChance" => self.crit_chance,
            "critDamage" => self.crit_damage,
            "critHealing" => self.crit_healing,
            "critTaken" => self.crit_taken,
            "leech" => self.leech,
            "movementSpeed" => self.movement_speed,
            "swimSpeed" => self.swim_speed,
            "attackSpeed" => self.attack_speed,
            "dodge" => self.dodge,
            "parry" => self.parry,
            "block" => self.block,
            "damageDone" => self.damage_done,
            "healingDone" => self.healing_done,
            "damageTaken" => self.damage_taken,
            "healingTaken" => self.healing_taken,
            _ => return None,
        })
    }

    /// A stat by name, from its own field or the others sheet works out.
    pub(crate) fn field(&self, name: &str) -> Option<f64> {
        self.own_field(name).or_else(|| self.others.get(name).copied())
    }

    /// Where a stat's kept, to change it.
    pub(crate) fn field_mut(&mut self, name: &str) -> Option<&mut f64> {
        Some(match name {
            "strength" => &mut self.strength,
            "agility" => &mut self.agility,
            "intellect" => &mut self.intellect,
            "stamina" => &mut self.stamina,
            "attackPower" => &mut self.attack_power,
            "spellPower" => &mut self.spell_power,
            "maxHealth" => &mut self.max_health,
            "critChance" => &mut self.crit_chance,
            "critDamage" => &mut self.crit_damage,
            "critHealing" => &mut self.crit_healing,
            "critTaken" => &mut self.crit_taken,
            "leech" => &mut self.leech,
            "movementSpeed" => &mut self.movement_speed,
            "swimSpeed" => &mut self.swim_speed,
            "attackSpeed" => &mut self.attack_speed,
            "dodge" => &mut self.dodge,
            "parry" => &mut self.parry,
            "block" => &mut self.block,
            "damageDone" => &mut self.damage_done,
            "healingDone" => &mut self.healing_done,
            "damageTaken" => &mut self.damage_taken,
            "healingTaken" => &mut self.healing_taken,
            _ => return self.others.get_mut(name),
        })
    }

    /// Reads a stat by name. `primary` is the highest of the holder's main stats.
    pub(crate) fn named(&self, name: &str, primary: &[String]) -> f64 {
        named_by(name, primary, |n| self.field(n))
    }
}

/// Reads a stat by name with `get`, "primary" being the highest of the primary stats.
fn named_by(name: &str, primary: &[String], get: impl Fn(&str) -> Option<f64>) -> f64 {
    if name == "primary" {
        let mut most = 0.0f64;
        for each in primary {
            if let Some(p) = get(each) {
                most = most.max(p);
            }
        }
        return most;
    }
    get(name).unwrap_or(0.0)
}

/// What change, scale and shares write to: a stat sheet or a pool, by the name a pick gives.
trait Slots {
    fn slot(&mut self, key: &str) -> Option<&mut f64>;
}

impl Slots for Stats {
    fn slot(&mut self, key: &str) -> Option<&mut f64> {
        self.field_mut(key)
    }
}

impl Slots for Pool {
    fn slot(&mut self, key: &str) -> Option<&mut f64> {
        Some(match key {
            "resourceMax" => &mut self.max,
            "resourceRegen" => &mut self.regen,
            "resourceRest" => &mut self.rest,
            "resourceDecay" => &mut self.decay,
            "resourceGain" => &mut self.gain,
            _ => return None,
        })
    }
}

/// Says where a stat effect writes, by name, or None to leave it be.
type Pick<'p> = &'p dyn Fn(&StatusEffect) -> Option<&str>;

/// A pick, with the name it gives borrowed from the effect it's given.
fn picker<F: Fn(&StatusEffect) -> Option<&str>>(f: F) -> F {
    f
}

/// A unit's stats with what it holds counted: gear stats first, then what's worked out from them,
/// then changes to those. A stat's `add`s go before its `multiply`s, and `fromStat` comes last.
/// Stacks scale them all.
pub fn sheet(base: &Stats, primary: &[String], mods: &[Mod]) -> Stats {
    let mut s = base.clone();
    s.others = OTHER_STATS
        .iter()
        .map(|&name| (name.to_string(), if name == "threat" { 1.0 } else { 0.0 }))
        .collect::<BTreeMap<_, _>>();
    let is_gear = |name: &str| GEAR_STATS.contains(&name);
    // Mastery goes first, so that what scales by it can be any stat.
    let is_mastery = picker(|e| (e.stat == "mastery").then_some("mastery"));
    change(mods, &is_mastery, &mut s);
    shares(
        mods,
        &is_mastery,
        &mut s,
        primary,
        Some(base),
        &|s: &Stats, name: &str| s.named(name, primary),
    );
    let mut mastery = s.mastery_percent();
    let stage = |s: &mut Stats, gear: bool, mastery: f64| {
        let pick = picker(|e| {
            if is_gear(&e.stat) != gear || e.stat == "mastery" {
                return None;
            }
            Some(e.stat.as_str())
        });
        change(mods, &pick, s);
        scale(mods, &pick, s, mastery);
        // What's read is the sheet as it stands now, but the others go on changing as they're
        // written, as Go's copy of the sheet shares them.
        let read = s.clone();
        shares(
            mods,
            &pick,
            s,
            primary,
            Some(base),
            &|live: &Stats, name: &str| {
                named_by(name, primary, |n| {
                    read.own_field(n).or_else(|| live.others.get(n).copied())
                })
            },
        );
    };
    stage(&mut s, true, mastery);
    s.attack_power += s.strength.max(s.agility) - base.strength.max(base.agility);
    s.spell_power += s.intellect - base.intellect;
    s.max_health += (health_per_stamina(s.level) * (s.stamina - base.stamina)).round();
    let per = rating_per_point(s.level);
    s.crit_chance += diminished(s.other("critRating") / per);
    s.leech += s.other("leechRating") / per;
    s.movement_speed += s.other("speedRating") / per;
    for (rating, into) in [
        ("hasteRating", "haste"),
        ("masteryRating", "mastery"),
        ("versatilityRating", "versatility"),
    ] {
        let n = diminished(s.other(rating) / per);
        *s.others.get_mut(into).expect("an other stat") += n;
    }
    let n = s.other("avoidanceRating") / per;
    *s.others.get_mut("avoidance").expect("an other stat") += n;
    mastery = s.mastery_percent();
    stage(&mut s, false, mastery);
    s
}

/// How much of each point counts past each step, for points from ratings.
const DIMINISHING: &[(f64, f64)] = &[
    (30.0, 0.9),
    (39.0, 0.8),
    (47.0, 0.7),
    (54.0, 0.6),
    (66.0, 0.5),
    (126.0, 0.0),
];

/// What points of crit, haste, mastery or versatility from ratings come to: all of them up to 30,
/// then less and less of each, and none past 126.
pub fn diminished(points: f64) -> f64 {
    let (mut out, mut at, mut counts) = (0.0, 0.0, 1.0);
    for &(from, step_counts) in DIMINISHING {
        if points <= from {
            break;
        }
        out += (from - at) * counts;
        at = from;
        counts = step_counts;
    }
    out + (points - at) * counts
}

/// Makes a stat's `add`s, then its `multiply`s. `pick` says where a stat's kept, or None to leave
/// it be.
fn change<T: Slots>(mods: &[Mod], pick: Pick, to: &mut T) {
    for m in mods {
        let add = m.effect.add + m.effect.add_per_spent * m.spent;
        if add != 0.0
            && let Some(field) = pick(&m.effect).and_then(|k| to.slot(k))
        {
            *field += add * m.stacks as f64;
        }
    }
    for m in mods {
        if m.effect.multiply.is_none() && m.effect.multiply_per_spent == 0.0 {
            continue;
        }
        let by = m.effect.multiply.unwrap_or(1.0);
        if let Some(field) = pick(&m.effect).and_then(|k| to.slot(k)) {
            *field *= gomath::pow(by + m.effect.multiply_per_spent * m.spent, m.stacks as f64);
        }
    }
}

/// Stats a `mastery` adds to in points. The others grow by that percent.
const PERCENT_STATS: &[&str] = &[
    "critChance",
    "critDamage",
    "critHealing",
    "critTaken",
    "haste",
    "versatility",
    "leech",
    "avoidance",
    "dodge",
    "parry",
    "block",
    "blockShare",
    "movementSpeed",
    "swimSpeed",
    "attackSpeed",
];

/// Makes the changes that go by the holder's mastery.
fn scale<T: Slots>(mods: &[Mod], pick: Pick, to: &mut T, mastery: f64) {
    for m in mods {
        let Some(field) = pick(&m.effect).and_then(|k| to.slot(k)) else {
            continue;
        };
        if m.effect.mastery == 0.0 {
            continue;
        }
        let points = m.effect.mastery * mastery * m.stacks as f64;
        if PERCENT_STATS.contains(&m.effect.stat.as_str()) {
            *field += points;
        } else {
            *field *= 1.0 + points / 100.0;
        }
    }
}

/// Adds what's worked out with `fromStat`, reading the holder's stats with `read`, which is given
/// what's being written. One `aboveBase` counts only what's above `base`, the holder's own stats
/// for its level, where there's one.
fn shares<T: Slots>(
    mods: &[Mod],
    pick: Pick,
    to: &mut T,
    primary: &[String],
    base: Option<&Stats>,
    read: &dyn Fn(&T, &str) -> f64,
) {
    for m in mods {
        let e = &m.effect;
        let Some(key) = pick(e) else {
            continue;
        };
        if to.slot(key).is_none() || e.from_stat.is_empty() {
            continue;
        }
        let from = if e.of_caster {
            let Some(caster) = &m.caster else {
                continue;
            };
            caster.named(&e.from_stat, primary)
        } else {
            let own = read(to, &e.from_stat);
            match base {
                Some(b) if e.above_base => (own - b.named(&e.from_stat, primary)).max(0.0),
                _ => own,
            }
        };
        let n = e.share * from * m.stacks as f64;
        *to.slot(key).expect("a slot found above") += n;
    }
}

/// How a resource behaves for someone right now.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pool {
    pub max: f64,
    /// Each second, in or out of combat.
    pub regen: f64,
    /// Where it drifts to out of combat.
    pub rest: f64,
    /// How fast it drifts there, each second.
    pub decay: f64,
    /// A share of what abilities give.
    pub gain: f64,
    /// Has it only climb to rest out of combat, never fall to it.
    pub rests_up: bool,
}

/// A resource with the stats that name it counted. `s` is the holder's sheet.
pub fn pool_of(r: &Resource, s: &Stats, primary: &[String], mods: &[Mod]) -> Pool {
    let mut out = Pool {
        max: max_resource(r, s.level),
        regen: regen_of(r, s.level),
        decay: decay_of(r),
        gain: 1.0,
        rests_up: r.rests_up,
        ..Pool::default()
    };
    let pick = picker(|e| (e.resource == r.key).then_some(e.stat.as_str()));
    change(mods, &pick, &mut out);
    scale(mods, &pick, &mut out, s.mastery_percent());
    shares(mods, &pick, &mut out, primary, None, &|_: &Pool, name: &str| {
        s.named(name, primary)
    });
    out.regen *= 1.0 + s.haste() * haste_factor_of(r);
    out.max = out.max.max(0.0);
    out.rest = out.rest.max(0.0);
    out.decay = out.decay.max(0.0);
    out.gain = out.gain.max(0.0);
    out
}

impl Pool {
    /// What `have` comes to after `dt` seconds. A rest with no decay drifts at 1 a second, and one
    /// that rests up keeps what it has above its rest.
    pub fn after(&self, have: f64, dt: f64, fighting: bool) -> f64 {
        let mut n = have + self.regen * dt;
        if !fighting {
            let mut rate = self.decay;
            if rate == 0.0 && self.rest > 0.0 {
                rate = 1.0;
            }
            if n > self.rest && self.rests_up {
                // it keeps what's above its rest
            } else if n > self.rest {
                n = self.rest.max(n - rate * dt);
            } else {
                n = self.rest.min(n + rate * dt);
            }
        }
        self.max.min(n).max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::testutil::*;
    use super::super::*;

    #[test]
    fn from_stat_above_base_counts_only_what_gear_and_statuses_add() {
        let primary = strs(&["agility"]);
        let base = stats_for(
            &Class {
                primary_stats: primary.clone(),
                ..Class::default()
            },
            10,
        );
        assert!(base.agility > 0.0, "a naked character has agility of its own");
        let power = |above: bool| {
            let from = format!(
                r#"{{"type":"stat","stat":"spellPower","fromStat":"agility","share":1,"aboveBase":{above}}}"#
            );
            let s = sheet(
                &base,
                &primary,
                &[
                    mod_of(r#"{"type":"stat","stat":"agility","add":40}"#, 1),
                    mod_of(&from, 1),
                ],
            );
            s.spell_power - base.spell_power
        };
        assert_eq!(power(true), 40.0, "the gear's 40 only");
        assert_eq!(power(false), base.agility + 40.0, "all of it");
    }

    #[test]
    fn sheet_counts_what_it_holds() {
        let base = stats_for(
            &Class {
                primary_stats: strs(&["strength"]),
                ..Class::default()
            },
            1,
        );
        let s = sheet(
            &base,
            &strs(&["strength"]),
            &[
                mod_of(r#"{"type":"stat","stat":"strength","add":10}"#, 2),
                mod_of(r#"{"type":"stat","stat":"stamina","multiply":2}"#, 1),
                mod_of(r#"{"type":"stat","stat":"attackPower","multiply":1.5}"#, 1),
                mod_of(r#"{"type":"stat","stat":"damageTaken","multiply":0.5}"#, 2),
                mod_of(r#"{"type":"stat","stat":"critChance","add":10}"#, 1),
                mod_of(
                    r#"{"type":"stat","stat":"spellPower","fromStat":"primary","share":0.5}"#,
                    1,
                ),
                mod_of(r#"{"type":"stat","stat":"block","add":15}"#, 1),
                mod_of(
                    r#"{"type":"stat","stat":"resourceMax","resource":"rage","add":15}"#,
                    1,
                ),
            ],
        );
        assert_eq!(s.strength, base.strength + 20.0, "strength");
        assert_eq!(s.attack_power, (base.attack_power + 20.0) * 1.5, "attack power");
        assert_eq!(
            s.max_health,
            base.max_health + (health_per_stamina(base.level) * base.stamina).round(),
            "max health"
        );
        assert!(
            s.damage_taken == 0.25 && s.crit_chance == 15.0 && s.block == 15.0,
            "stats = {s:?}"
        );
        assert_eq!(s.spell_power, base.spell_power + 0.5 * s.strength, "spell power");
        assert!(base.others.is_empty(), "working out a sheet changed the base");
    }

    #[test]
    fn from_stat_of_caster() {
        let mut caster = plain(0.0);
        caster.spell_power = 100.0;
        let s = sheet(
            &plain(0.0),
            &[],
            &[Mod {
                effect: stat_effect(
                    r#"{"type":"stat","stat":"spellPower","fromStat":"spellPower","share":0.1,"ofCaster":true}"#,
                ),
                stacks: 1,
                caster: Some(Arc::new(caster)),
                ..Mod::default()
            }],
        );
        assert_eq!(s.spell_power, 10.0);
    }

    #[test]
    fn a_narrowed_stat_matches_hits() {
        let ability = Ability {
            id: "a".into(),
            tags: strs(&["finisher"]),
            ..Ability::default()
        };
        let hit = HitContext {
            schools: strs(&["holy", "fire"]),
            category: "bleed".into(),
            ability: Some(&ability),
            status: "s".into(),
            kinds: strs(&["melee"]),
            other: 7,
            ..HitContext::default()
        };
        for (text, want) in [
            (r#"{"type":"stat","stat":"damageDone"}"#, true),
            (r#"{"type":"stat","stat":"damageDone","school":"holy"}"#, true),
            (r#"{"type":"stat","stat":"damageDone","school":"frost"}"#, false),
            (
                r#"{"type":"stat","stat":"damageDone","schools":["frost","fire"]}"#,
                true,
            ),
            (r#"{"type":"stat","stat":"damageDone","hit":"melee"}"#, true),
            (r#"{"type":"stat","stat":"damageDone","hit":"effectArea"}"#, false),
            (r#"{"type":"stat","stat":"damageDone","category":"bleed"}"#, true),
            (
                r#"{"type":"stat","stat":"damageDone","categories":["disease"]}"#,
                false,
            ),
            (r#"{"type":"stat","stat":"damageDone","abilities":["a"]}"#, true),
            (r#"{"type":"stat","stat":"damageDone","abilities":["b"]}"#, false),
            (r#"{"type":"stat","stat":"damageDone","tag":"finisher"}"#, true),
            (r#"{"type":"stat","stat":"damageDone","statuses":["s"]}"#, true),
            (r#"{"type":"stat","stat":"damageDone","casterOnly":true}"#, true),
            (r#"{"type":"stat","stat":"damageDone","source":"summons"}"#, false),
        ] {
            assert_eq!(stat_effect(text).applies(Some(&hit), 7), want, "{text}");
        }
        assert!(
            !stat_effect(r#"{"type":"stat","stat":"damageDone","casterOnly":true}"#).applies(Some(&hit), 8),
            "casterOnly matched someone else's hit"
        );
        assert!(
            !stat_effect(r#"{"type":"stat","stat":"damageDone","school":"holy"}"#).applies(None, 7),
            "a narrowed stat counted with no hit"
        );
    }

    #[test]
    fn pool_counts_the_stats_that_name_it() {
        let rage = Resource {
            key: "rage".into(),
            kind: "rage".into(),
            ..Resource::default()
        };
        let got = pool_of(
            &rage,
            &Stats::default(),
            &[],
            &[
                mod_of(
                    r#"{"type":"stat","stat":"resourceMax","resource":"rage","add":20}"#,
                    2,
                ),
                mod_of(
                    r#"{"type":"stat","stat":"resourceMax","resource":"rage","multiply":0.5}"#,
                    1,
                ),
                mod_of(
                    r#"{"type":"stat","stat":"resourceMax","resource":"mana","add":1000}"#,
                    1,
                ),
                mod_of(
                    r#"{"type":"stat","stat":"resourceRegen","resource":"rage","add":3}"#,
                    1,
                ),
                mod_of(
                    r#"{"type":"stat","stat":"resourceRest","resource":"rage","add":10}"#,
                    1,
                ),
                mod_of(
                    r#"{"type":"stat","stat":"resourceDecay","resource":"rage","multiply":2}"#,
                    1,
                ),
                mod_of(
                    r#"{"type":"stat","stat":"resourceGain","resource":"rage","add":0.5}"#,
                    1,
                ),
            ],
        );
        let want = Pool {
            max: 70.0,
            regen: 3.0,
            rest: 10.0,
            decay: 2.0,
            gain: 1.5,
            rests_up: false,
        };
        assert_eq!(got, want);
        let got = pool_of(
            &rage,
            &Stats::default(),
            &[],
            &[mod_of(
                r#"{"type":"stat","stat":"resourceMax","resource":"rage","add":-500}"#,
                1,
            )],
        );
        assert_eq!(got.max, 0.0);
        let strong = Stats {
            strength: 40.0,
            ..Stats::default()
        };
        let got = pool_of(
            &rage,
            &strong,
            &strs(&["strength"]),
            &[mod_of(
                r#"{"type":"stat","stat":"resourceMax","resource":"rage","fromStat":"primary","share":0.5}"#,
                1,
            )],
        );
        assert_eq!(got.max, 120.0, "max from strength");
    }

    #[test]
    fn haste_speeds_regen_by_the_resource_s_share() {
        let hasted = |r: &str| {
            let r: Resource = serde_json::from_str(r).unwrap();
            let regen = |haste: f64| {
                let mut s = Stats {
                    level: 20,
                    ..Stats::default()
                };
                s.others.insert("haste".into(), haste);
                pool_of(&r, &s, &[], &[]).regen
            };
            regen(50.0) / regen(0.0)
        };
        for (r, want) in [
            (r#"{"key": "energy", "kind": "energy"}"#, 1.5),
            (r#"{"key": "energy", "kind": "energy", "hasteFactor": 0}"#, 1.0),
            (r#"{"key": "mana", "kind": "mana"}"#, 1.0),
            (r#"{"key": "mana", "kind": "mana", "hasteFactor": 0.5}"#, 1.25),
            (
                r#"{"key": "focus", "kind": "points", "max": 100, "regen": 4}"#,
                1.0,
            ),
            (
                r#"{"key": "focus", "kind": "points", "max": 100, "regen": 4, "hasteFactor": 1}"#,
                1.5,
            ),
            (
                r#"{"key": "focus", "kind": "points", "max": 100, "regen": 4, "hasteFactor": 0.5}"#,
                1.25,
            ),
        ] {
            assert!((hasted(r) - want).abs() < 1e-9, "{r}: {}", hasted(r));
        }
    }

    #[test]
    fn pool_after() {
        let pool = |max: f64, regen: f64, rest: f64, decay: f64, rests_up: bool| Pool {
            max,
            regen,
            rest,
            decay,
            gain: 0.0,
            rests_up,
        };
        for (name, p, have, fighting, want) in [
            (
                "regen stops at the max",
                pool(10.0, 5.0, 0.0, 0.0, false),
                8.0,
                true,
                10.0,
            ),
            (
                "decay waits for combat to end",
                pool(10.0, 0.0, 0.0, 1.0, false),
                5.0,
                true,
                5.0,
            ),
            (
                "decay runs out of combat",
                pool(10.0, 0.0, 0.0, 1.0, false),
                5.0,
                false,
                4.0,
            ),
            (
                "decay stops at nothing",
                pool(10.0, 0.0, 0.0, 9.0, false),
                5.0,
                false,
                0.0,
            ),
            (
                "decay stops at the rest",
                pool(10.0, 0.0, 4.0, 9.0, false),
                5.0,
                false,
                4.0,
            ),
            (
                "it climbs to the rest",
                pool(10.0, 0.0, 4.0, 9.0, false),
                1.0,
                false,
                4.0,
            ),
            (
                "a rest with no decay drifts at 1",
                pool(10.0, 0.0, 4.0, 0.0, false),
                1.0,
                false,
                2.0,
            ),
            (
                "a rest waits for combat to end",
                pool(10.0, 0.0, 4.0, 0.0, false),
                1.0,
                true,
                1.0,
            ),
            (
                "no decay and no rest holds",
                pool(10.0, 0.0, 0.0, 0.0, false),
                5.0,
                false,
                5.0,
            ),
            (
                "resting up, it climbs to the rest",
                pool(10.0, 0.0, 4.0, 0.0, true),
                1.0,
                false,
                2.0,
            ),
            (
                "resting up, it keeps what's above the rest",
                pool(10.0, 0.0, 4.0, 9.0, true),
                6.0,
                false,
                6.0,
            ),
            (
                "it falls to a lower max",
                pool(3.0, 0.0, 0.0, 0.0, false),
                5.0,
                true,
                3.0,
            ),
        ] {
            assert_eq!(p.after(have, 1.0, fighting), want, "{name}");
        }
    }

    #[test]
    fn mastery_scales_stats_and_amounts() {
        let base = plain(100.0);
        let s = sheet(
            &base,
            &[],
            &[
                mod_of(r#"{"type":"stat","stat":"block","mastery":2}"#, 1),
                mod_of(r#"{"type":"stat","stat":"blockShare","add":3,"mastery":0.5}"#, 1),
                mod_of(r#"{"type":"stat","stat":"damageDone","mastery":1}"#, 1),
                mod_of(r#"{"type":"stat","stat":"stamina","add":10,"mastery":1}"#, 1),
                mod_of(r#"{"type":"stat","stat":"mastery","add":10}"#, 2),
            ],
        );
        assert_eq!(s.mastery_percent(), 20.0, "mastery");
        assert_eq!(s.block, 40.0, "block");
        assert_eq!(s.other("blockShare"), 13.0, "points a block stops");
        assert_eq!(s.damage_done, 1.2, "damage done");
        assert_eq!(s.stamina, 12.0, "stamina");
        let a = Amount {
            min: 100.0,
            max: 100.0,
            mast: 2.0,
            by_mastery: 1.0,
            ..Amount::default()
        };
        let (n, _) = roll(&a, &s, false, &mut always(0.0));
        assert_eq!(n, 168.0, "amount, want (100 + 2*20) * 1.2");
        let got = pool_of(
            &Resource {
                key: "rage".into(),
                kind: "rage".into(),
                ..Resource::default()
            },
            &s,
            &[],
            &[mod_of(
                r#"{"type":"stat","stat":"resourceMax","resource":"rage","mastery":1}"#,
                1,
            )],
        );
        assert_eq!(got.max, 120.0);
    }

    #[test]
    fn amount_reads_mastery() {
        let a: Amount = serde_json::from_str(r#"{"base":5,"mastery":2,"byMastery":3}"#).unwrap();
        assert!(a.mast == 2.0 && a.by_mastery == 3.0, "{a:?}");
    }
}

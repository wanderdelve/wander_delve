//! Classes, their abilities and statuses, as classes/<id>.json has them.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::de::{self, Deserializer};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_json::value::RawValue;

use super::{Build, Condition, LevelCurve, Mod, from_value, go_number, kind_of};

/// The part of classes/<id>.json the game plays.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Class {
    pub units: Vec<ClassUnit>,
    pub id: String,
    pub name: String,
    /// What the class is like, a sentence or two for choosing one.
    pub description: String,
    pub primary_stats: Vec<String>,
    pub resources: Vec<Resource>,
    pub abilities: Vec<Ability>,
    pub statuses: Vec<Status>,
    /// What it can wear, and from what level.
    pub armor: Vec<ArmorAllowed>,
    /// What it can hold, best first.
    pub weapons: Vec<String>,
    pub offhands: Vec<String>,
    /// What it holds before a specialization asks for something else.
    pub starting_gear: StartingGear,
    /// What a character chooses gives these abilities, so level alone doesn't.
    pub specializations: Vec<Specialization>,
    pub talents: BTreeMap<String, Vec<Talent>>,
    pub passives: Vec<Passive>,
    pub mastery: Option<Mastery>,
    /// Multiplies its abilities' amounts by level, on the game's default curve.
    pub level_curve: LevelCurve,
    /// Multiplies their heals and absorbs by level in place of level_curve. None is level_curve.
    pub heal_curve: Option<LevelCurve>,
    /// Its auto-attack's own level curve, as an ability's is.
    pub auto_attack_curve: LevelCurve,
}

/// An armor type a class can wear from a level on.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ArmorAllowed {
    pub r#type: String,
    pub level: i64,
}

/// What a class holds to begin with. Either one left out is the first in the class's list.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct StartingGear {
    pub weapon: String,
    pub offhand: String,
}

/// A status a class has from a level on.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Passive {
    pub status: String,
    pub level: i64,
}

/// The status a class always has, whose numbers use the mastery stat.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Mastery {
    pub name: String,
    pub description: String,
    pub status: String,
}

/// What a character picks at the level the game sets.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Specialization {
    pub id: String,
    pub name: String,
    /// What it's like, a sentence for choosing it.
    pub description: String,
    pub status: String,
    pub abilities: Vec<String>,
    /// What it can hold in its off hand, in place of the class's. None when it doesn't say, which
    /// an empty list isn't.
    pub offhands: Option<Vec<String>>,
    /// The job it's built for in a group: "damage", "tank" or "healer". Left out, it has none.
    pub role: String,
    /// The level its own off hands come at. Before it, it holds the class's.
    pub offhands_level: i64,
    /// Multiplies its characters' ability amounts by level, on the class's curve.
    pub level_curve: LevelCurve,
    /// Multiplies their heals and absorbs by level in place of level_curve. None is level_curve.
    pub heal_curve: Option<LevelCurve>,
    /// Its own mastery, in place of the class's.
    pub mastery: Option<Mastery>,
    /// The primary stat its characters use, which gear's `primary` becomes. Left out, the
    /// class's first.
    pub primary_stat: String,
    /// The ways to play it, each named for when it's played, such as "lean" for the fewest
    /// buttons: what bots and hirelings play it by (`rotation`).
    pub rotations: Vec<crate::rotation::Rotation>,
}

impl Specialization {
    /// Its rotation called `name`.
    pub fn rotation(&self, name: &str) -> Option<&crate::rotation::Rotation> {
        self.rotations.iter().find(|r| r.name == name)
    }
}

impl Class {
    /// Reads its specializations' rotations' conditions, each rotation playing the one it's
    /// under, and leaves out the rotations of any specialization whose don't hang together,
    /// saying why, a line each.
    pub fn read_rotations(&mut self) -> Vec<String> {
        let mut problems = Vec::new();
        for s in &mut self.specializations {
            let mut rotations = std::mem::take(&mut s.rotations);
            for r in &mut rotations {
                r.spec = s.id.clone();
            }
            match crate::rotation::File::of_rotations(&self.id, rotations) {
                Ok(f) => s.rotations = f.rotations,
                Err(e) => problems.push(format!("{}'s {} rotations are left out: {e}", self.id, s.id)),
            }
        }
        problems
    }
}

/// One choice in a talent tier.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Talent {
    pub id: String,
    pub name: String,
    /// What it does for anyone, before what it does for a specialization.
    pub description: String,
    /// What it does for each specialization by id, or for "none" for one with none yet.
    pub specializations: BTreeMap<String, String>,
    /// A talent in the tier directly above.
    pub requires: String,
    pub grants: Vec<TalentGrant>,
}

impl Talent {
    /// What it says to someone of specialization `spec`: its description, then what it says for
    /// that one, or for "none" where it says nothing for it.
    pub fn said_for(&self, spec: &str) -> String {
        let more = self
            .specializations
            .get(spec)
            .filter(|_| !spec.is_empty())
            .or_else(|| self.specializations.get("none"));
        [Some(&self.description), more]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// An ability or status a talent gives, to one specialization if it says.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct TalentGrant {
    pub ability: String,
    pub status: String,
    /// An ability it takes off the bar while it's taken, with nothing in its place.
    pub removes: String,
    pub spec: String,
}

/// One of a class's resources. kind is mana, energy, rage or points.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Resource {
    pub key: String,
    pub kind: String,
    pub max: i64,
    pub regen: f64,
    /// How much of your haste speeds its regen, from 0 for none to 1 for all. Left out, all of it
    /// does energy's and none of it the others'.
    pub haste_factor: Option<f64>,
    pub decay: f64,
    /// Has it only climb to its rest out of combat, keeping what it has above it.
    pub rests_up: bool,
    /// Limits it to those who chose one of these, by id. Empty, everyone has it.
    pub specializations: Vec<String>,
}

impl Class {
    /// The class's resources that someone with this specialization has.
    pub fn resources_for(&self, specialization: &str) -> Vec<Resource> {
        self.resources
            .iter()
            .filter(|r| r.specializations.is_empty() || r.specializations.iter().any(|s| s == specialization))
            .cloned()
            .collect()
    }

    /// What someone with this specialization and level can hold in their off hand, best first.
    pub fn offhands_for(&self, specialization: &str, level: i64) -> &[String] {
        for s in &self.specializations {
            if let Some(offhands) = &s.offhands
                && s.id == specialization
                && level >= s.offhands_level
            {
                return offhands;
            }
        }
        &self.offhands
    }

    /// A specialization's role, or empty if it has none or the class has no such specialization.
    pub fn role_of(&self, specialization: &str) -> &str {
        self.specializations
            .iter()
            .find(|s| s.id == specialization)
            .map_or("", |s| &s.role)
    }
}

/// Which ally a creature aims an ability at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Aim {
    /// The mob that summoned it.
    Summoner,
    /// The most hurt ally near, itself too.
    Hurt,
    /// The nearest mob of this creature.
    Creature(String),
    /// A foe on its table other than the one it fights, at random, or that one when it's alone.
    NotTank,
    /// The foe on its table farthest from it.
    Farthest,
}

impl Ability {
    /// Which ally a creature aims it at, if it says.
    pub fn aimed_at(&self) -> Option<Aim> {
        match self.aim.as_str() {
            "summoner" => Some(Aim::Summoner),
            "hurt" => Some(Aim::Hurt),
            "creature" => Some(Aim::Creature(self.aim_creature.clone())),
            "notTank" => Some(Aim::NotTank),
            "farthest" => Some(Aim::Farthest),
            _ => None,
        }
    }
}

/// What the game needs of an ability.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Ability {
    pub id: String,
    pub name: String,
    pub description: String,
    /// The icon it shows, by name, and the one or two colours it's drawn in.
    pub icon: String,
    pub icon_colors: Vec<String>,
    pub level: i64,
    pub school: String,
    pub schools: Vec<String>,
    /// enemy, ally, self, ground or none.
    pub target: String,
    pub range: Distance,
    pub min_range: f64,
    pub facing: Option<bool>,
    /// Only on creatures of these types.
    pub creature_types: Vec<String>,
    pub cast_time: f64,
    pub cast_while_moving: bool,
    /// Its cast or channel can't be interrupted.
    pub uninterruptible: bool,
    /// A creature's ally ability: who it aims at, walking into range first: summoner, hurt or
    /// creature, the nearest of `aim_creature`.
    pub aim: String,
    pub aim_creature: String,
    pub keeps_stealth: bool,
    /// Known only once a quest teaches it.
    pub by_quest: bool,
    /// Its hits never crit.
    pub no_crit: bool,
    pub channel: Option<Channel>,
    pub gcd: Option<f64>,
    pub gcd_hasted: Option<bool>,
    pub cooldown: f64,
    pub cooldown_hasted: bool,
    /// Can be used while stunned, feared, silenced or otherwise controlled, to break free.
    pub while_controlled: bool,
    /// Abilities with the same group share a cooldown.
    pub cooldown_group: String,
    pub charges: i64,
    pub cost: Vec<Cost>,
    pub speed: f64,
    pub effects: Vec<Effect>,
    pub requires: Vec<Condition>,
    pub tags: Vec<String>,
    pub animation: String,
    pub extra_targets: Option<ExtraTargets>,
    pub while_casting: bool,
    pub replaces: String,
    /// Multiplies its amounts by level, on the class and spec curves.
    pub level_curve: LevelCurve,
    /// What a `modify` lets it be used through.
    #[serde(skip)]
    pub ignores: Vec<String>,

    /// What a `modify` says about what it spends: it counts as spending spent_as, or with
    /// spent_as_max the most it can, and it can spend spends_up_to more.
    #[serde(skip)]
    pub spent_as: f64,
    #[serde(skip)]
    pub spent_as_max: bool,
    #[serde(skip)]
    pub spends_up_to: f64,
    #[serde(skip)]
    pub by_extra_spent: f64,
}

/// An ability that goes on for duration seconds, landing its effects ticks times.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Channel {
    pub duration: f64,
    pub ticks: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_per_tick: Option<Cost>,
    /// Whether haste shortens it, as it does unless this says no.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hasted: Option<bool>,
}

/// What using an ability spends.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Cost {
    pub resource: String,
    pub amount: f64,
    /// Of the resource's most.
    pub percent: f64,
    /// Spends all you have, needing at least amount.
    pub all: bool,
    /// Spends more if you have it, up to this in all.
    pub up_to: f64,
    /// Spends this each second of a channel.
    pub per_second: f64,
    /// With resource health: the share of your most health, in percent, that it can't take you
    /// below.
    #[serde(skip_serializing_if = "is_zero")]
    pub floor: f64,
    /// It only counts while these hold.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<Condition>,
}

/// One thing an ability does.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Effect {
    pub r#type: String,
    /// target, self, enemies or allies.
    pub affects: String,
    /// self, target or ground.
    pub around: String,
    pub radius: f64,
    pub cone: f64,
    pub max: i64,
    pub amount: Amount,
    pub school: String,
    pub schools: Vec<String>,
    pub category: String,
    pub resource: String,
    pub status: String,
    pub duration: f64,
    pub when: Vec<Condition>,
    /// It lands only on creatures of these types.
    pub creature_types: Vec<String>,

    // consume and extend
    pub statuses: Vec<String>,
    pub stacks: i64,
    pub seconds: f64,
    pub deals_left: f64,
    pub keeps: bool,
    pub per_stack: Option<Box<Effect>>,
    pub per_spent: f64,
    pub max_total: f64,
    pub max_share: f64,
    pub refresh: bool,
    pub apply: bool,

    // cooldown
    pub abilities: Vec<String>,
    pub tag: String,
    pub by: f64,
    pub reset: bool,
    pub charges: i64,

    // dispel
    pub dispels: Vec<String>,
    /// dispel: how many it takes off. makeItem: how many it makes.
    pub count: i64,
    /// makeItem: the item it makes.
    pub item: String,
    pub tags: Vec<String>,

    /// resurrect: the percent of health it comes back with. summon with creature: the percent of
    /// its health each add arrives with.
    pub health: f64,

    /// interrupt.
    pub lockout: f64,

    // threat
    pub clear: bool,
    pub multiply: Option<f64>,

    // summon and command
    pub unit: String,
    /// summon: a creature brought as adds, in place of a unit.
    pub creature: String,
    /// summon with creature: whether killing the adds gives nothing, as it does unless false.
    pub skip_rewards: Option<bool>,
    /// summon with creature: it brings its creatures each time it's used, its cooldown setting the
    /// pace, not once a fight.
    pub again: bool,
    /// summon with creature: spots on its summoner's placement its adds arrive at, by name, one
    /// at each in turn; `count` is how many spots there are unless it says.
    pub at: Vec<String>,
    pub units: Vec<String>,
    pub obeys: bool,
    /// summons: your summons do it.
    pub source: String,

    // castAbility
    pub ability: String,
    pub free: bool,
    pub strength: f64,
    pub level: i64,

    // Crits.
    pub always_crit: bool,
    pub always_crit_when: Vec<Condition>,
    pub scales_with_crit: bool,
    pub crit_multiplier: f64,

    // Who it reaches, and how they share it.
    pub split: bool,
    pub others: f64,
    pub prefers: String,
    pub holding: Vec<String>,
    /// With affects enemies: only those attacking this, "target" for the ability's target.
    pub attacking: String,
    pub except_target: bool,
    pub per_count: Option<PerCount>,
    #[serde(skip)]
    pub effect_area_height: f64,

    // What was spent.
    pub duration_per_spent: f64,
    pub chance: Option<f64>,
    pub chance_per_spent: f64,
    pub by_extra_spent: f64,

    // effect area
    pub lasts: f64,
    pub every: f64,
    pub effect: Option<Box<Effect>>,
    pub effects: Vec<Effect>,
    pub on_enter: Option<Box<Effect>>,
    pub limit: i64,
    pub overlaps: bool,
    pub follows_target: bool,
    /// effectArea: its shape, circle, line, sphere, tube or cone; a circle, or a line with line,
    /// where it's left out.
    pub form: String,
    /// effectArea: its size at first and at the end, as shares of its radius and width, growing or
    /// shrinking evenly between.
    pub grows: Option<[f64; 2]>,
    /// effectArea: how its size goes from the first of `grows` to the second: evenly (the
    /// default), `easeIn` slow then fast, `easeOut` fast then slow, or `pulse`, out to the second
    /// halfway through its life and back.
    pub growth: String,
    /// effectArea: where it goes from where it lands, each point so many feet along the way it
    /// faces and across to its right, at `speed`.
    pub path: Vec<[f64; 2]>,
    /// effectArea: so many feet along the way it faces and across to its right from where its
    /// ability lands, where it lands instead; its path runs from there.
    pub from: Option<[f64; 2]>,
    /// effectArea: degrees it's turned to the right of the way it faces, 180 for behind.
    pub turn: f64,
    /// effectArea: it reaches only those its middle, axis or point can see, so they can hide.
    pub sight: bool,
    /// effectArea: mobs it harms keep out of it, and walk out of it.
    pub mobs_avoid: bool,
    /// effectArea: it goes after its target at `speed`, so it can be outrun.
    pub chases: bool,
    /// effectArea: how many seconds it's shown as a warning before it lands, doing nothing.
    pub warning: f64,
    /// effectArea: the colour it's drawn in, `#rrggbb`, and its look, flames, mist, sparks or
    /// ripples, in place of the standard ones for harm or help.
    pub area_color: String,
    pub area_look: String,
    /// effectArea: whether it harms those it affects, in place of what its effects say.
    pub harmful: Option<bool>,
    pub line: bool,
    pub width: f64,
    pub along: String,

    // move
    pub kind: String,
    pub to: String,
    pub distance: f64,
    pub speed: f64,
    pub height: f64,
    pub flying: bool,

    /// Names its number, for a `modify`.
    pub param: String,

    /// Past this many hit, those hit share this many's worth.
    pub soft_cap: i64,
    /// Heals the caster by this share of what it does.
    pub drain: f64,

    /// What a `modify` adds, worked out as it's used. by_hits are those that wait to see how many
    /// the ability hits.
    #[serde(skip)]
    pub crit_chance: f64,
    #[serde(skip)]
    pub crit_damage: f64,
    #[serde(skip)]
    pub by_hits: Vec<Mod>,
}

impl Effect {
    /// What a consume or extend works on, from `status` and `statuses`.
    pub fn status_ids(&self) -> Vec<String> {
        if self.status.is_empty() {
            return self.statuses.clone();
        }
        let mut out = vec![self.status.clone()];
        out.extend(self.statuses.iter().cloned());
        out
    }
}

/// Something a class summons or turns you into.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ClassUnit {
    pub id: String,
    pub name: String,
    pub look: Option<Box<RawValue>>,
    pub creature_type: String,
    pub reach: f64,
    /// As a creature's.
    pub attack: Option<Box<RawValue>>,
    pub speed: f64,
    /// Shares of its summoner's attackPower, spellPower, health and armor.
    pub power: BTreeMap<String, f64>,
    pub abilities: Vec<String>,
    pub autocast: Vec<String>,
    /// How much of area damage it takes: a tenth for one that obeys when left out.
    pub area_damage_taken: Option<f64>,
    /// A summon that can't die and mobs never fight: the threat it makes goes on its summoner.
    pub spirit: bool,
}

impl Class {
    /// The class's unit with that id.
    pub fn unit(&self, id: &str) -> Option<&ClassUnit> {
        self.units.iter().find(|u| u.id == id)
    }
}

/// A number counting once for each of something.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PerCount {
    pub status_stacks: String,
    pub statuses_from_me: bool,
    pub statuses_on_target: Vec<String>,
    pub weights: BTreeMap<String, f64>,
    pub resource: String,
    pub holders: String,
    pub units_out: Vec<String>,
    pub add: f64,
    pub max: f64,
}

/// Spills a share of a hit onto others near whoever it hit.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ExtraTargets {
    pub max: i64,
    pub radius: f64,
    pub share: f64,
    pub hit: String,
    pub when: Vec<Condition>,
    pub soft_cap: i64,
}

/// A share of something the fight has kept track of.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ShareOf {
    pub of: String,
    pub share: f64,
    pub seconds: f64,
    pub on: String,
    pub statuses: Vec<String>,
    pub resource: String,
    /// Caps what the share comes to at this share of the maximum health of whoever it lands on,
    /// when it's more than 0.
    pub max_of_health: f64,
}

/// Grows an amount as health falls, to up_to times as much at no health.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ByMissingHealth {
    pub up_to: f64,
    pub of: String,
}

/// Grows an amount by `per_foot` for each foot its user was last moved, up to `up_to` times as
/// much.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ByDistanceMoved {
    pub per_foot: f64,
    pub up_to: f64,
}

/// What the game needs of a status so far.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Status {
    pub id: String,
    pub name: String,
    /// The icon it shows, by name, and the one or two colours it's drawn in.
    pub icon: String,
    pub icon_colors: Vec<String>,
    pub kind: String,
    pub dispel: String,
    pub tags: Vec<String>,
    pub duration: f64,
    pub effects: Vec<Arc<StatusEffect>>,
    /// refresh, stack or replace, which is what leaving it out means.
    pub stacking: String,
    pub max_stacks: i64,
    pub limit: i64,
    pub leash: f64,
    pub group: String,
    pub breaks_on: Vec<String>,
    /// sit, or none.
    pub pose: String,
    /// Its periodic hits never crit.
    pub no_crit: bool,
    /// Keeps it on its holder when it dies, as a flask is.
    pub kept_through_death: bool,
    pub kept_by: Option<KeptBy>,
    pub consumed_by: Option<ConsumedBy>,

    /// How much faster than `every` its periodic effects tick, once a `modify` says.
    #[serde(skip)]
    pub tick_rate: f64,
}

impl Status {
    /// Whether a `dispel` of these kinds or tags takes this status: by the kind marked on it, a
    /// tag, or a control its effects put on the holder.
    pub fn dispelled(&self, by: &Effect) -> bool {
        if by.tags.iter().any(|t| self.tags.contains(t)) {
            return true;
        }
        if !self.dispel.is_empty() && by.dispels.contains(&self.dispel) {
            return true;
        }
        for e in &self.effects {
            if e.r#type == "control" && by.dispels.contains(&e.control) {
                return true;
            }
            if by.dispels.iter().any(|d| d == "slow") && e.slows() {
                return true;
            }
        }
        false
    }

    /// Whether this status lowers its holder's movement speed.
    pub fn slows(&self) -> bool {
        self.effects.iter().any(|e| e.slows())
    }

    /// How often this status's periodic effect ticks.
    pub fn period(&self, e: &StatusEffect) -> f64 {
        if self.tick_rate > 0.0 {
            return e.every / self.tick_rate;
        }
        e.every
    }
}

impl StatusEffect {
    /// Whether this effect lowers its holder's movement speed.
    fn slows(&self) -> bool {
        self.r#type == "stat"
            && self.stat == "movementSpeed"
            && (self.add < 0.0 || self.multiply.is_some_and(|m| m < 1.0))
    }
}

/// The abilities that don't break a status with `breaksOn: ["action"]`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct KeptBy {
    pub abilities: Vec<String>,
    pub tags: Vec<String>,
}

impl KeptBy {
    /// Whether using an ability leaves the status on. A status with no kept_by keeps it on for
    /// none.
    pub fn keeps(&self, a: &Ability) -> bool {
        self.abilities.contains(&a.id) || a.tags.iter().any(|t| self.tags.contains(t))
    }
}

/// Which of the holder's abilities use a status up, and how fast.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ConsumedBy {
    pub abilities: Vec<String>,
    pub tag: String,
    pub uses: i64,
    pub stacks: i64,
}

impl ConsumedBy {
    /// Whether using an ability counts. A status with no consumed_by is used up by none.
    pub fn matches(&self, a: &Ability) -> bool {
        self.abilities.contains(&a.id) || (!self.tag.is_empty() && a.tags.contains(&self.tag))
    }
}

/// What a status does while it's on. Only what its type needs is read, as Go's UnmarshalJSON has
/// it: spent_as from a number or "max", and spill, for an `extraTargets`, from the whole effect.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(remote = "Self", default, rename_all = "camelCase")]
pub struct StatusEffect {
    pub r#type: String,
    pub control: String,
    /// An `aura`'s.
    pub status: String,

    /// An `extraTargets`.
    #[serde(skip)]
    pub spill: Option<ExtraTargets>,
    /// A `modify`: what it turns the abilities into.
    pub becomes: String,
    /// A `transform`: the unit whose look it gives.
    pub into: String,
    /// A `store`: whose doings it keeps a share of: the caster's (empty), the holder's, or the
    /// caster's to the holder alone (casterOnHolder).
    pub from: String,
    /// A `gear`: armor and weapon types the holder can use as well.
    pub allows: Vec<String>,

    // A `modify` of crits.
    pub always_crit: bool,
    pub always_crit_when: Vec<Condition>,
    pub scales_with_crit: bool,
    pub crit_multiplier: f64,

    // Those that go by what the ability that applied it spent, and a `modify` of what it spends.
    pub add_per_spent: f64,
    pub multiply_per_spent: f64,
    #[serde(skip)]
    pub spent_as: f64,
    #[serde(skip)]
    pub spent_as_max: bool,
    pub spends_up_to: f64,
    pub by_extra_spent: f64,

    // An `immune` and an `untargetable`.
    pub controls: Vec<String>,
    pub all: bool,
    pub harmful: bool,
    pub after_seconds: f64,
    pub only_below: f64,

    pub every: f64,
    pub does: String,
    pub amount: Amount,

    /// A `knack`: skill more in profession for what needs its skill (not for raising it), and its
    /// gathering and crafting a speed share quicker.
    pub profession: String,
    pub skill: i64,
    pub speed: f64,

    /// A `stat`. Only `periodic` and `stat` have their numbers read so far.
    pub stat: String,
    pub resource: String,
    pub add: f64,
    pub multiply: Option<f64>,
    /// A `stat` or `modify`: its multiplier by the holder's level, in place of `multiply`.
    pub multiply_by_level: LevelCurve,
    pub mastery: f64,
    pub param: String,
    pub from_stat: String,
    pub share: f64,
    /// With from_stat: only what's above the holder's own base for its level, what gear and
    /// statuses add.
    pub above_base: bool,
    pub of_caster: bool,
    pub caster_only: bool,
    pub hit: String,
    pub source: String,
    /// With source: only these units.
    pub units: Vec<String>,
    pub school: String,
    pub schools: Vec<String>,
    pub category: String,
    pub categories: Vec<String>,
    pub abilities: Vec<String>,
    pub tag: String,
    pub statuses: Vec<String>,
    pub when: Vec<Condition>,

    // A `modify`.
    pub change: String,
    pub set: Option<f64>,
    pub add_amount: Option<Amount>,
    pub add_tags: Vec<String>,
    pub chance: f64,
    /// A trigger's or periodic's chance grows each miss (pseudo_random_step).
    pub pseudo_random: bool,
    pub at_targets: i64,
    pub per_target_hit: f64,
    pub max_total: f64,

    // A `periodic`.
    pub affects: String,
    pub radius: f64,
    pub max: i64,
    pub soft_cap: i64,
    pub drain: f64,
    /// Takes what its `shareOf: stored` comes to each tick out of the status's stored pool.
    pub spends_stored: bool,

    // A `trigger`.
    pub on: String,
    pub effect: Option<Box<Effect>>,
    pub cooldown: f64,
    pub reset_on: String,
    pub spends_stack: bool,
    pub of: String,
    pub not_on_holder: bool,
    /// A `trigger`: only when the other unit in the event is whoever put the status on (caster)
    /// or isn't (notCaster).
    pub other_is: String,
    pub at_stacks: i64,
    pub at_max: bool,
    pub resets: bool,
    pub threshold: f64,

    pub add_effects: Vec<Effect>,
    pub status_effects: Vec<Arc<StatusEffect>>,
    pub overrides: BTreeMap<String, Value>,
    pub ignores: Vec<String>,

    /// A `stat` or `modify` that counts once for each of something, as an ability effect's does.
    pub per_count: Option<PerCount>,

    /// A `redirectThreat`: who gets the holder's threat, and for how long after it goes on.
    pub to: String,
    pub seconds: f64,
}

impl<'de> Deserialize<'de> for StatusEffect {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<StatusEffect, D::Error> {
        let v = Value::deserialize(d)?;
        let mut s = StatusEffect::deserialize(&v).map_err(de::Error::custom)?;
        if let Some(raw) = v.get("spentAs") {
            if raw.as_str() == Some("max") {
                s.spent_as_max = true;
            } else {
                s.spent_as = go_number(raw).map_err(de::Error::custom)?;
            }
        }
        if s.r#type == "extraTargets" {
            s.spill = Some(from_value(&v).map_err(de::Error::custom)?);
        }
        Ok(s)
    }
}

/// Feet, or melee reach.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Distance {
    pub feet: f64,
    pub melee: bool,
}

impl<'de> Deserialize<'de> for Distance {
    /// Reads a number of feet or "melee".
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Distance, D::Error> {
        let v = Value::deserialize(d)?;
        let word = match &v {
            Value::String(word) => Some(word.as_str()),
            Value::Null => Some(""),
            _ => None,
        };
        if let Some(word) = word {
            if word != "melee" {
                return Err(de::Error::custom(format!("combat: bad range {word:?}")));
            }
            return Ok(Distance {
                feet: 0.0,
                melee: true,
            });
        }
        match v {
            Value::Number(n) => Ok(Distance {
                feet: n.as_f64().unwrap_or(0.0),
                melee: false,
            }),
            other => Err(de::Error::custom(format!(
                "json: cannot unmarshal {} into Go value of type float64",
                kind_of(&other)
            ))),
        }
    }
}

/// A number, [min, max], or parts that add up.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Amount {
    pub min: f64,
    pub max: f64,
    pub attack_power: f64,
    pub spell_power: f64,
    pub weapon: f64,
    pub mast: f64,
    /// A share of the off hand weapon's hit, for its swings.
    pub off_hand: f64,
    pub by_mastery: f64,
    /// A share of the maximum health of whoever it affects.
    pub max_health: f64,
    /// A share of what set off the trigger.
    pub share_of_trigger: f64,
    /// An amount for each point spent.
    pub per_spent: Option<Box<Amount>>,
    pub share_of: Option<ShareOf>,
    /// What it can't go past.
    pub minimum: Option<Box<Amount>>,
    pub maximum: Option<Box<Amount>>,
    pub by_missing_health: Option<ByMissingHealth>,
    /// Grows with how far the user was last moved, as by a charge.
    pub by_distance_moved: Option<ByDistanceMoved>,
}

impl Amount {
    /// An amount with its `perSpent` counted for this many points.
    pub fn spending(&self, points: f64) -> Amount {
        let mut a = self.clone();
        let Some(per) = a.per_spent.take() else {
            return a;
        };
        let mut per = per.spending(points);
        per.scale(points);
        a.min += per.min;
        a.max += per.max;
        a.attack_power += per.attack_power;
        a.spell_power += per.spell_power;
        a.weapon += per.weapon;
        a.mast += per.mast;
        a.max_health += per.max_health;
        a
    }
}

/// An amount's parts, in its object shape.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct AmountParts {
    attack_power: f64,
    spell_power: f64,
    weapon: f64,
    mastery: f64,
    by_mastery: f64,
    max_health: f64,
    share_of_trigger: f64,
    per_spent: Option<Box<Amount>>,
    share_of: Option<ShareOf>,
    minimum: Option<Box<Amount>>,
    maximum: Option<Box<Amount>>,
    by_missing_health: Option<ByMissingHealth>,
    by_distance_moved: Option<ByDistanceMoved>,
}

/// A pair of numbers as Go reads one into a [2]float64: what's past the second is dropped, and
/// what's missing is 0.
fn go_pair(list: &[Value]) -> Result<[f64; 2], String> {
    let mut pair = [0.0; 2];
    for (i, v) in list.iter().enumerate() {
        let n = go_number(v)?;
        if i < 2 {
            pair[i] = n;
        }
    }
    Ok(pair)
}

impl<'de> Deserialize<'de> for Amount {
    /// Reads each of an amount's three shapes.
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Amount, D::Error> {
        let v = Value::deserialize(d)?;
        let mut a = Amount::default();
        let mut b = &v;
        if v.is_object() {
            let parts: AmountParts = from_value(&v).map_err(de::Error::custom)?;
            a.attack_power = parts.attack_power;
            a.spell_power = parts.spell_power;
            a.weapon = parts.weapon;
            a.mast = parts.mastery;
            a.by_mastery = parts.by_mastery;
            a.max_health = parts.max_health;
            a.share_of_trigger = parts.share_of_trigger;
            a.per_spent = parts.per_spent;
            a.share_of = parts.share_of;
            a.minimum = parts.minimum;
            a.maximum = parts.maximum;
            a.by_missing_health = parts.by_missing_health;
            a.by_distance_moved = parts.by_distance_moved;
            match v.get("base") {
                None => return Ok(a),
                Some(base) => b = base,
            }
        }
        if let Value::Array(list) = b {
            let [min, max] = go_pair(list).map_err(de::Error::custom)?;
            a.min = min;
            a.max = max;
            return Ok(a);
        }
        let n = go_number(b).map_err(de::Error::custom)?;
        a.min = n;
        a.max = n;
        Ok(a)
    }
}

impl Class {
    /// One of the class's abilities.
    pub fn ability(&self, id: &str) -> Option<&Ability> {
        self.abilities.iter().find(|a| a.id == id)
    }

    /// Whether a character of this level and build has an ability. The build has to be one
    /// allowed gave back.
    pub fn knows(&self, a: &Ability, level: i64, b: &Build) -> bool {
        if !self.reaches(a, level, b) || self.talent_grants(b).iter().any(|g| g.removes == a.id) {
            return false;
        }
        // something you know takes its place
        !self
            .abilities
            .iter()
            .any(|o| o.replaces == a.id && self.reaches(o, level, b))
    }

    /// Whether an ability is within what a character of this level and build can have. One of the
    /// class's units uses is that unit's own, never the character's.
    fn reaches(&self, a: &Ability, level: i64, b: &Build) -> bool {
        if a.level > level || self.units_own(&a.id) {
            return false;
        }
        let mut chosen = false;
        for s in &self.specializations {
            if s.abilities.contains(&a.id) {
                if s.id == b.specialization {
                    return true;
                }
                chosen = true;
            }
        }
        if self.talent_grants(b).iter().any(|g| g.ability == a.id) {
            return true;
        }
        for tier in self.talents.values() {
            for t in tier {
                chosen = chosen || t.grants.iter().any(|g| g.ability == a.id);
            }
        }
        !chosen
    }

    /// Whether one of the class's units uses an ability.
    fn units_own(&self, id: &str) -> bool {
        self.units.iter().any(|u| u.abilities.iter().any(|a| a == id))
    }

    /// The primary stat a build uses, which gear's `primary` becomes: its specialization's, or
    /// the class's first.
    pub fn primary_for(&self, b: &Build) -> String {
        self.specializations
            .iter()
            .find(|s| s.id == b.specialization && !s.primary_stat.is_empty())
            .map(|s| s.primary_stat.clone())
            .or_else(|| self.primary_stats.first().cloned())
            .unwrap_or_default()
    }

    /// The primary stats the class's specializations use, the class's first for one that names
    /// none, each once, in the order they come.
    pub fn spec_primaries(&self) -> Vec<String> {
        let first = self.primary_stats.first().cloned().unwrap_or_default();
        let mut out: Vec<String> = Vec::new();
        let mut all: Vec<String> = self
            .specializations
            .iter()
            .map(|s| {
                if s.primary_stat.is_empty() {
                    first.clone()
                } else {
                    s.primary_stat.clone()
                }
            })
            .collect();
        if all.is_empty() {
            all.push(first);
        }
        for p in all {
            if !p.is_empty() && !out.contains(&p) {
                out.push(p);
            }
        }
        out
    }

    /// The mastery a build has: its specialization's own, or the class's.
    pub fn mastery_of(&self, b: &Build) -> Option<&Mastery> {
        self.specializations
            .iter()
            .find(|s| s.id == b.specialization)
            .and_then(|s| s.mastery.as_ref())
            .or(self.mastery.as_ref())
    }

    /// The ids of the statuses a character of this level and build always holds.
    pub fn held_from(&self, level: i64, b: &Build) -> Vec<String> {
        let mut out = Vec::new();
        for p in &self.passives {
            if p.level <= level {
                out.push(p.status.clone());
            }
        }
        if let Some(m) = self.mastery_of(b)
            && !m.status.is_empty()
        {
            out.push(m.status.clone());
        }
        for s in &self.specializations {
            if s.id == b.specialization && !s.status.is_empty() {
                out.push(s.status.clone());
            }
        }
        for g in self.talent_grants(b) {
            if !g.status.is_empty() {
                out.push(g.status);
            }
        }
        out
    }

    /// One of the class's statuses.
    pub fn status(&self, id: &str) -> Option<&Status> {
        self.statuses.iter().find(|s| s.id == id)
    }
}

impl StatusEffect {
    /// The effect as it counts for a holder of this level: its `multiplyByLevel` read there as its
    /// `multiply`.
    pub fn at_level(self: &Arc<Self>, level: i64) -> Arc<Self> {
        if self.multiply_by_level.0.is_empty() {
            return self.clone();
        }
        let mut e = (**self).clone();
        e.multiply = Some(self.multiply_by_level.at(level));
        Arc::new(e)
    }
}

fn is_zero(n: &f64) -> bool {
    *n == 0.0
}

#[cfg(test)]
mod tests {
    use super::super::testutil::*;
    use super::super::*;

    #[test]
    fn reads_amounts_in_each_shape() {
        for (raw, want) in [
            (
                "5",
                Amount {
                    min: 5.0,
                    max: 5.0,
                    ..Amount::default()
                },
            ),
            (
                "[2, 9]",
                Amount {
                    min: 2.0,
                    max: 9.0,
                    ..Amount::default()
                },
            ),
            (
                r#"{"spellPower": 1.1}"#,
                Amount {
                    spell_power: 1.1,
                    ..Amount::default()
                },
            ),
            (
                r#"{"base": [1, 3], "weapon": 0.5}"#,
                Amount {
                    min: 1.0,
                    max: 3.0,
                    weapon: 0.5,
                    ..Amount::default()
                },
            ),
            (
                r#"{"base": 4, "attackPower": 0.25}"#,
                Amount {
                    min: 4.0,
                    max: 4.0,
                    attack_power: 0.25,
                    ..Amount::default()
                },
            ),
        ] {
            let got: Amount = serde_json::from_str(raw).unwrap_or_else(|e| panic!("{raw}: {e}"));
            assert_eq!(got, want, "{raw}");
        }
    }

    #[test]
    fn reads_a_scaling_finisher() {
        let a: Ability = serde_json::from_str(r#"{"cost":[{"resource":"combo","amount":1,"all":true}],"effects":[{"type":"damage","affects":"target","amount":{"base":3,"perSpent":{"attackPower":0.2}}},{"type":"status","affects":"target","status":"x","duration":6,"durationPerSpent":6}]}"#).unwrap();
        assert!(
            a.cost[0].amount == 1.0 && a.effects[0].amount.min == 3.0,
            "read {a:?}"
        );
    }

    #[test]
    fn reads_ranges() {
        let a: Ability = serde_json::from_str(r#"{"range": "melee"}"#).unwrap();
        assert!(a.range.melee, "melee: {a:?}");
        let a: Ability = serde_json::from_str(r#"{"range": 30}"#).unwrap();
        assert_eq!(a.range.feet, 30.0, "feet: {a:?}");
        assert!(
            serde_json::from_str::<Ability>(r#"{"range": "far"}"#).is_err(),
            "took a bad range"
        );
    }

    #[test]
    fn a_specializations_role_comes_from_its_class() {
        let c: Class =
            serde_json::from_str(r#"{"specializations": [{"id": "guard", "role": "tank"}, {"id": "wild"}]}"#)
                .unwrap();
        for (spec, want) in [("guard", "tank"), ("wild", ""), ("missing", "")] {
            assert_eq!(c.role_of(spec), want, "{spec}");
        }
    }

    #[test]
    fn held_from_goes_by_level() {
        let c = Class {
            passives: vec![
                Passive {
                    status: "early".into(),
                    level: 1,
                },
                Passive {
                    status: "late".into(),
                    level: 10,
                },
            ],
            mastery: Some(Mastery {
                status: "resolve".into(),
                ..Mastery::default()
            }),
            ..Class::default()
        };
        let got = c.held_from(9, &Build::default());
        assert_eq!(got, strs(&["early", "resolve"]), "level 9");
        assert_eq!(c.held_from(10, &Build::default()).len(), 3, "level 10");
    }

    #[test]
    fn every_kind_of_status_effect_reads_what_it_needs() {
        let s: Status = serde_json::from_str(
            r#"{"id": "x", "effects": [
		{"type": "control", "control": "stun"},
		{"type": "absorb", "amount": {"base": [5, 7]}},
		{"type": "immune", "controls": ["root"], "all": false},
		{"type": "aura", "status": "y", "radius": 30}
	]}"#,
        )
        .unwrap();
        let e = &s.effects;
        assert_eq!(s.controls(), strs(&["stun"]), "controls");
        assert!(
            e[1].amount.min == 5.0 && e[1].amount.max == 7.0,
            "absorb = {:?}",
            e[1].amount
        );
        assert_eq!(e[2].controls, strs(&["root"]), "immune");
        assert!(
            e[3].status == "y" && e[3].radius == 30.0,
            "aura = {:?} {}",
            e[3].status,
            e[3].radius
        );
    }

    #[test]
    fn a_talent_can_take_an_ability_off_the_bar() {
        let c: Class = serde_json::from_value(serde_json::json!({
            "id": "c", "name": "C",
            "abilities": [{"id": "wrath", "name": "Wrath"}, {"id": "light", "name": "Light"}],
            "talents": {"15": [{"id": "one", "grants": [{"removes": "wrath"}]},
                               {"id": "two", "grants": [{"ability": "light"}]}]}
        }))
        .unwrap();
        let wrath = c.ability("wrath").unwrap();
        let mut b = Build::default();
        assert!(c.knows(wrath, 20, &b), "with no talent");
        b.talents.insert("15".into(), "one".into());
        assert!(!c.knows(wrath, 20, &b), "taken away");
        b.talents.insert("15".into(), "two".into());
        assert!(c.knows(wrath, 20, &b), "another talent leaves it");
    }

    #[test]
    fn a_specialization_can_have_its_own_mastery() {
        let c: Class = serde_json::from_value(serde_json::json!({
            "id": "c", "name": "C",
            "mastery": {"name": "Plain", "status": "plain"},
            "specializations": [{"id": "a", "name": "A", "mastery": {"name": "Own", "status": "own"}},
                                {"id": "b", "name": "B"}]
        }))
        .unwrap();
        let held = |spec: &str| {
            let b = Build {
                specialization: spec.into(),
                ..Build::default()
            };
            c.held_from(60, &b)
        };
        assert_eq!(held("a"), ["own"], "its own");
        assert_eq!(held("b"), ["plain"], "the class's");
    }

    #[test]
    fn a_specialization_names_the_primary_stat_its_gear_gives() {
        let c: Class = serde_json::from_value(serde_json::json!({
            "id": "c", "name": "C", "primaryStats": ["agility", "intellect"],
            "specializations": [{"id": "fang", "name": "Fang"},
                                {"id": "life", "name": "Life", "primaryStat": "intellect"}]
        }))
        .unwrap();
        let of = |spec: &str| {
            c.primary_for(&Build {
                specialization: spec.into(),
                ..Build::default()
            })
        };
        assert_eq!(
            (of("fang"), of("life"), of("")),
            ("agility".into(), "intellect".into(), "agility".into())
        );
        assert_eq!(c.spec_primaries(), ["agility", "intellect"]);
    }

    /// Not a port of a Go test: the stock classes read whole.
    #[test]
    fn the_stock_classes_read() {
        let dir = format!(
            "{}/../../stock/stock-gameplay/records/classes",
            env!("CARGO_MANIFEST_DIR")
        );
        for name in ["druid", "mage", "paladin", "warrior"] {
            let path = format!("{dir}/{name}.json");
            let text = std::fs::read_to_string(&path).unwrap();
            let c: Class = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}"));
            assert!(!c.abilities.is_empty(), "{name} has no abilities");
        }
    }
}

//! Mobs placed for a world's creatures and NPCs: their level, health, stats, armor and resists,
//! reach and size, their kit, their patrol, and how big a stride they take and how wide they are as
//! they find their way (mobs.go's placed and what it works out, pathing.go's stride and radius,
//! water.go's groundFor).

use std::sync::Arc;

use serde_json::Value;
use wanderdelve_ground::MOB_GAP_FT;
use wanderdelve_nav::{KeptGround, NavGround, RADIUS_SHARE, STRIDE_SHARE, StrideGround};
use wanderdelve_protocol::messages::Move;
use wanderdelve_rules::combat::{
    Class, Mod, START_DODGE, START_PARRY, Stats, StatusEffect, boss_health_scale, mob_ability_scale,
    mob_armor, mob_health, plain, start_resource,
};
use wanderdelve_world::{Creature, Placed, body_reach};

use crate::combat::Combat;
use crate::facts::size_of;
use crate::patrol::{Patrolling, seed_of};
use crate::state::CombatState;
use crate::unit::{Fighter, MobPart, StatusKey, Unit};
use crate::water::UNDER_FT;

/// How many players a placed mob's zone builds its mobs for, and whether they grow for a bigger
/// group that fights them (the zone's groupSize and scalesToGroup).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ZoneGroup {
    pub group_size: i64,
    pub scales_to_group: bool,
}

/// How far over a placement's height the floor it stands on can be.
pub const PLACE_SLACK_FT: f64 = 2.5;

/// How much more health and damage each classification gives than a normal mob.
fn class_shares(classification: &str) -> (f64, f64) {
    match classification {
        "trivial" => (0.5, 0.5),
        "elite" => (3.0, 3.0),
        _ => (0.0, 0.0),
    }
}

/// A creature's own share of something, 1 when it doesn't say.
fn share_of(n: f64) -> f64 {
    if n <= 0.0 { 1.0 } else { n }
}

/// How much more health and damage a rare mob has than others of its classification.
const RARE_SHARES: (f64, f64) = (1.4, 1.2);

/// What an elite's health and damage are times a normal mob's, by how many players it's built
/// for: alone, ELITE_ALONE both, for pulls of two or three in a dungeon for one (a solo pull, as
/// a field elite is, has twice that); from 2 a healer is there, so its damage jumps and holds,
/// and its health grows a little under one for one with each player, 1.5 a player past 5.
const ELITE_SHARES: [(f64, f64, f64); 4] = [
    (1.0, ELITE_ALONE, ELITE_ALONE),
    (2.0, 4.0, 5.0),
    (3.0, 6.0, 5.0),
    (5.0, 9.0, 5.0),
];
const ELITE_ALONE: f64 = 1.25;

/// What a boss's health and damage are times a normal mob's, by how many players it's built for.
/// Alone, it's about the median of the classic five-player dungeons' bosses, 6 times the health,
/// with the damage a lone player holding the solo buffs comes through with a third of its health
/// left (plans/first-dungeon.md). Five keeps the old flat shares until groups get their own fit.
const BOSS_SHARES: [(f64, f64, f64); 2] = [(1.0, 6.0, BOSS_ALONE_DAMAGE), (5.0, 10.0, 2.5)];
const BOSS_ALONE_DAMAGE: f64 = 1.5;

fn elite_share(size: f64) -> (f64, f64) {
    sized_share(&ELITE_SHARES, size, 1.5)
}

fn boss_share(size: f64) -> (f64, f64) {
    sized_share(&BOSS_SHARES, size, 2.0)
}

/// Health and damage shares from a table of (size, health, damage), in a straight line between
/// its sizes, and past its last, health growing by `past` a player.
fn sized_share(table: &[(f64, f64, f64)], size: f64, past: f64) -> (f64, f64) {
    let size = size.max(1.0);
    for i in 1..table.len() {
        let (a, b) = (table[i - 1], table[i]);
        if size <= b.0 {
            let t = (size - a.0) / (b.0 - a.0);
            return (a.1 + t * (b.1 - a.1), a.2 + t * (b.2 - a.2));
        }
    }
    let last = table[table.len() - 1];
    (last.1 + past * (size - last.0), last.2)
}

/// What a creature's classification, and its being rare, multiply a normal mob's health by, for a
/// group of `size` players: an elite's and a boss's depend on it.
pub fn class_health(c: &Creature, size: i64) -> f64 {
    let mut n = share_of(class_shares(&c.classification).0);
    match c.classification.as_str() {
        "elite" => n = elite_share(size as f64).0,
        "boss" => n = boss_share(size as f64).0,
        _ => {}
    }
    if c.rare {
        n *= RARE_SHARES.0;
    }
    n
}

/// And its damage.
pub fn class_damage(c: &Creature, size: i64) -> f64 {
    let mut n = share_of(class_shares(&c.classification).1);
    match c.classification.as_str() {
        "elite" => n = elite_share(size as f64).1,
        "boss" => n = boss_share(size as f64).1,
        _ => {}
    }
    if c.rare {
        n *= RARE_SHARES.1;
    }
    n
}

/// A creature's health at a level, for a group of `size`: a normal mob's, times what its
/// classification, rarity and its own `health` give. A boss's is scaled too, so its fight lasts
/// about as long at every level (boss_health_scale).
pub fn creature_health(c: &Creature, level: i64, size: i64) -> f64 {
    let scale = if c.classification == "boss" {
        boss_health_scale(level)
    } else {
        1.0
    };
    (mob_health(level) * class_health(c, size) * share_of(c.health) * scale).round()
}

/// What a creature's swing does at a level, before the target's stats: a normal mob's for its
/// swing time, times what its classification, rarity and its own `damage` give, for a group of
/// `size`.
pub fn creature_swing(c: &Creature, level: i64, size: i64) -> f64 {
    let share = class_damage(c, size) * share_of(c.damage);
    let speed = if c.attack.speed == 0.0 {
        MOB_SWING
    } else {
        c.attack.speed
    };
    wanderdelve_rules::combat::mob_swing(level, speed) * share
}

/// Seconds between a mob's swings, when its creature doesn't say.
pub const MOB_SWING: f64 = 2.0;

/// A mob's stats at a level: its health, the dodge and parry every unit starts with, and abilities
/// that hurt and heal what they say at level 10, growing with level as a normal mob's swing does.
pub fn mob_base(health: f64, level: i64) -> Stats {
    let mut base = plain(health);
    base.level = level;
    base.dodge = START_DODGE;
    base.parry = START_PARRY;
    base.damage_done = mob_ability_scale(level);
    base.healing_done = base.damage_done;
    base
}

/// What a creature wears at a level, as gear is: a normal mob's armor times its own `armor`, and
/// its `resists`, each taking that percent off damage of its school.
pub fn mob_gear(c: &Creature, level: i64) -> Vec<Mod> {
    let mut mods = vec![Mod {
        effect: Arc::new(StatusEffect {
            r#type: "stat".to_string(),
            stat: "armor".to_string(),
            add: (mob_armor(level) * share_of(c.armor)).round(),
            ..StatusEffect::default()
        }),
        stacks: 1,
        ..Mod::default()
    }];
    for (school, resist) in &c.resists {
        let left = (1.0 - resist / 100.0).max(0.0);
        mods.push(Mod {
            effect: Arc::new(StatusEffect {
                r#type: "stat".to_string(),
                stat: "damageTaken".to_string(),
                multiply: Some(left),
                school: school.clone(),
                ..StatusEffect::default()
            }),
            stacks: 1,
            ..Mod::default()
        });
    }
    mods
}

/// What a mob that uses abilities casts with: its creature's kit, at its level, with its resource
/// full.
pub fn mob_fighter(kit: &Arc<Class>, level: i64) -> Fighter {
    let mut f = Fighter {
        class: Some(kit.clone()),
        level,
        ..Fighter::default()
    };
    for r in &kit.resources {
        f.resources.insert(r.key.clone(), start_resource(r, level));
    }
    f
}

/// How a creature takes to players: hostile unless it says. An NPC's is friendly or neutral, as the
/// world read it.
pub fn reaction_of(c: &Creature) -> String {
    if c.reaction.is_empty() {
        "hostile".to_string()
    } else {
        c.reaction.clone()
    }
}

/// A look with its lean set to `lean`, or as it is with none.
pub fn leaning(look: &Value, lean: &str) -> Value {
    if lean.is_empty() {
        return look.clone();
    }
    let mut fields = match look {
        Value::Object(m) => m.clone(),
        Value::Null => serde_json::Map::new(),
        _ => return look.clone(),
    };
    fields.insert("lean".to_string(), Value::String(lean.to_string()));
    Value::Object(fields)
}

/// How many players a placed mob is built for and whether it grows for more: its own, or else its
/// zone's, or 1 and no.
pub fn group_of(p: &Placed, zone: Option<ZoneGroup>) -> (i64, bool) {
    let (mut size, mut scales) = (1, false);
    if let Some(z) = zone {
        (size, scales) = (z.group_size, z.scales_to_group);
    }
    if p.group_size > 0 {
        size = p.group_size;
    }
    if let Some(s) = p.scales_to_group {
        scales = s;
    }
    (size.max(1), scales)
}

/// The place at (x, z), on the ground there if it's known.
pub fn on_ground(g: Option<&dyn NavGround>, x: f64, z: f64) -> [f64; 3] {
    let mut at = [x, 0.0, z];
    if let Some(g) = g
        && let Ok(Some(s)) = g.at(x, z)
    {
        at[1] = s.ground;
    }
    at
}

/// Where something placed at `at` stands: on the highest slab or cave floor at or a little over
/// its height, when that's over the ground or the height is under it, as movement takes feet;
/// otherwise on the ground. A height of NaN stands it on the ground (dummies.go's placedAt).
pub fn placed_at(g: Option<&dyn NavGround>, at: [f64; 3]) -> [f64; 3] {
    let mut out = on_ground(g, at[0], at[2]);
    let Some(g) = g else {
        return out;
    };
    if at[1].is_nan() {
        return out;
    }
    let Ok(Some(s)) = g.at(at[0], at[2]) else {
        return out;
    };
    let mut best = f64::NEG_INFINITY;
    for &top in s.footholds.iter().chain(s.floors.iter()) {
        if top <= at[1] + PLACE_SLACK_FT {
            best = best.max(top);
        }
    }
    if best > out[1] || (best != f64::NEG_INFINITY && (at[1] < s.ground - UNDER_FT || s.open)) {
        out[1] = best;
    }
    out
}

/// How far a mob steps across a dip, at its size: MOB_GAP_FT at least.
pub fn stride_of(u: &Unit) -> f64 {
    let c = u.mob.as_ref().and_then(|m| m.creature.as_deref());
    MOB_GAP_FT.max(body_reach(c) * size_of(Some(u)) * STRIDE_SHARE)
}

/// How far each side of where it stands a mob's body is, at its size.
pub fn radius_of(u: &Unit) -> f64 {
    let c = u.mob.as_ref().and_then(|m| m.creature.as_deref());
    body_reach(c) * size_of(Some(u)) * RADIUS_SHARE
}

/// How much more health and damage a solo pull has than others of its classification, and how
/// much bigger it is.
pub const SOLO_PULL_SHARE: f64 = 2.0;
pub const SOLO_PULL_SIZE: f64 = 1.5;

/// A placed mob's creature as its placement has it: its placement's classification in place of
/// its own, unless that's "", and as a solo pull, SOLO_PULL_SHARE its health and damage and
/// SOLO_PULL_SIZE its size, but never a boss, and seeing through stealth if its placement does.
/// It starts from the record as read, so a mob placed again comes back the same.
pub fn as_placed(c: Arc<Creature>, p: &Placed) -> Arc<Creature> {
    let c = c.record();
    let classification = if p.classification.is_empty() {
        &c.classification
    } else {
        &p.classification
    };
    let solo = p.solo_pull && classification != "boss";
    let seer = p.sees_stealth && !c.sees_stealth;
    if *classification == c.classification && !solo && !seer {
        return c;
    }
    let mut own = (*c).clone();
    own.base = Some(c.clone());
    own.classification = classification.clone();
    own.sees_stealth |= p.sees_stealth;
    if solo {
        own.health = share_of(own.health) * SOLO_PULL_SHARE;
        own.damage = share_of(own.damage) * SOLO_PULL_SHARE;
        own.reach = body_reach(Some(&c)) * SOLO_PULL_SIZE;
        own.look = bigger(&own.look, SOLO_PULL_SIZE);
    }
    Arc::new(own)
}

/// A look `by` times as big: its height or scale, each of a range or list, or a scale of `by`.
fn bigger(look: &Value, by: f64) -> Value {
    let mut look = look.clone();
    let Some(o) = look.as_object_mut() else {
        return look;
    };
    let key = if o.contains_key("height") {
        "height"
    } else {
        "scale"
    };
    let times = |v: &Value| v.as_f64().map_or(v.clone(), |n| Value::from(n * by));
    let grown = match o.get(key) {
        Some(Value::Array(many)) => Value::Array(many.iter().map(times).collect()),
        Some(v @ Value::Number(_)) => times(v),
        _ => Value::from(by),
    };
    o.insert(key.into(), grown);
    look
}

impl<S: CombatState> Combat<S> {
    /// A mob for a creature or NPC placed by hand, where it was placed, at a level from its levels,
    /// as its placement has it (as_placed) with its layers at that level on, built for its group: its own, or its zone's. An NPC
    /// goes by its own name and title, if it has them, in place of its kind's. What an NPC says
    /// when talked to is the server's.
    pub fn placed(&mut self, id: i64, p: &Placed, c: Arc<Creature>, zone: Option<ZoneGroup>) -> Unit {
        let c = as_placed(c, p);
        let (lo, hi) = p.levels_of(Some(&c));
        let level = (lo + ((self.roll)() * (hi - lo + 1) as f64) as i64).min(hi);
        let c = c.at_level(level);
        let (size, scales) = group_of(p, zone);
        let health = creature_health(&c, level, size);
        let g = self.state.ground(&p.continent);
        let at = placed_at(g.as_deref(), p.at.0);
        let mut u = Unit::new(id, mob_base(health, level), health);
        u.gear = mob_gear(&c, level);
        u.reach = body_reach(Some(&c));
        u.body.name = if p.name.is_empty() {
            c.name.clone()
        } else {
            p.name.clone()
        };
        u.body.continent = p.continent.clone();
        u.body.at = at;
        u.body.yaw = p.yaw * std::f64::consts::PI / 180.0;
        u.body.mv = Move {
            gait: "run".to_string(),
            ..Move::default()
        };
        u.body.level = level;
        u.body.creature_type = c.creature_type.clone();
        let mut m = MobPart {
            home: at,
            placing: p.clone(),
            faction: p.faction_of(Some(&c)),
            group: size,
            built: size,
            scales,
            title: if p.title.is_empty() {
                c.title.clone()
            } else {
                p.title.clone()
            },
            look: leaning(&c.look, &p.lean),
            reaction: reaction_of(&c),
            rare: c.rare,
            variants: c.variants,
            vendor: c.npc && p.vendor.is_some(),
            ..MobPart::default()
        };
        if let Some(patrol) = &p.patrol {
            m.patrol = Patrolling {
                points: patrol.points.iter().map(|pt| [pt[0], at[1], pt[1]]).collect(),
                r#loop: patrol.r#loop,
                pause: patrol.pause.0,
                seed: seed_of(&p.id),
                ..Patrolling::default()
            };
            if let Some(g) = &g {
                m.patrol.find_floors(&**g, at);
            }
        }
        if let Some(kit) = &c.kit {
            u.fighter = Some(mob_fighter(kit, level));
        }
        m.creature = Some(c);
        u.mob = Some(m);
        u
    }

    /// Puts a placed mob in combat, after the mobs already in, stealthed if its creature spawns
    /// so.
    pub fn add_placed(&mut self, id: i64, p: &Placed, c: Arc<Creature>, zone: Option<ZoneGroup>) {
        let u = self.placed(id, p, c, zone);
        self.insert(u);
        let now = self.now();
        if let Some(mut held) = self.stealth_at_peace(id, now) {
            held.serial = self.serial();
            let key = StatusKey::new(&held.def.id, id);
            if let Some(u) = self.units.get_mut(&id) {
                u.statuses.insert(key, held);
            }
        }
    }

    /// The ground as a mob finds its way over it: for one that's aquatic, only water deep enough
    /// to swim in, and for one that's hydrophobic, everywhere else, the rest being as the edge of
    /// the land to it. It strides across dips as big as its body allows (StrideGround).
    pub fn ground_for(&self, m: i64) -> Option<Arc<dyn NavGround>> {
        let u = self.units.get(&m)?;
        let g = self.state.ground(&u.body.continent)?;
        let water = u
            .mob
            .as_ref()
            .and_then(|d| d.creature.as_ref())
            .map_or("", |c| c.water.as_str());
        let (stride, radius) = (stride_of(u), radius_of(u));
        if water == "aquatic" || water == "hydrophobic" {
            let kept = KeptGround {
                ground: g,
                aquatic: water == "aquatic",
            };
            return Some(Arc::new(StrideGround {
                ground: kept,
                stride,
                radius,
                mob: true,
            }));
        }
        Some(Arc::new(StrideGround {
            ground: g,
            stride,
            radius,
            mob: true,
        }))
    }
}

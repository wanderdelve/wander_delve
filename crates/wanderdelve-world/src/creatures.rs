//! A world's creatures, kinds of NPC and the mobs placed by hand on its continents, as the Go
//! server reads them (worlds/creatures.go, abilities.go and stock.go): its own creatures/<id>.json,
//! every other package's as `<slug>:<id>`, which a world changes with a creature of its own that
//! says `"$overrides": "<slug>:<id>"`; npcs/<id>.json; each continent's spawns.json; and what each
//! creature casts with, its kit.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};
use wanderdelve_rules::combat::{Ability, Class, Distance, Effect, Resource, Status, StatusEffect};

use crate::kits::{AbilityPick, Kits, from_kit, kit_ability};
use crate::source::Source;

/// What a creature drops: `gold` multiplies the usual gold for its level (1 when left out), and
/// `junk`, `gear` and each of `items` are chances from 0 to 1.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Loot {
    pub gold: Option<f64>,
    pub junk: f64,
    pub gear: f64,
    pub items: Vec<LootItem>,
}

impl Loot {
    /// What the usual gold for its level is multiplied by.
    pub fn gold_share(&self) -> f64 {
        self.gold.unwrap_or(1.0)
    }
}

/// A written item a creature can drop.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct LootItem {
    pub item: String,
    pub chance: f64,
}

/// What a kill does to a faction's standing with the killers (worlds/factions.go).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StandingChange {
    pub faction: String,
    pub amount: i64,
    pub up_to: String,
}

/// How a creature swings.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Attack {
    pub speed: f64,
    pub range: Distance,
    pub school: String,
}

/// How a fighting creature picks which of its abilities to use.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Tactics {
    /// random (the default), priority or rotation.
    pub r#type: String,
    pub abilities: Vec<String>,
}

/// A kind of mob, from creatures/<id>.json, or a kind of NPC, from npcs/<id>.json: as much of it
/// as the game server plays.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Creature {
    pub id: String,
    pub name: String,
    /// An NPC's, shown under its name.
    pub title: String,
    /// A kind of NPC: friendly or neutral, and on the players' side.
    #[serde(skip)]
    pub npc: bool,
    pub aggressive: bool,
    /// An NPC's lines, one said at random when it's talked to.
    pub says: Vec<String>,
    pub look: Value,
    pub creature_type: String,
    pub family: String,
    pub tags: Vec<String>,
    /// A profession that gathers from corpses can gather from its body.
    pub skinnable: bool,
    /// A person who gives up rather than dying, at the blow that would kill it.
    pub yields: bool,
    pub reach: f64,
    pub classification: String,
    /// A rare named mob, a little tougher, that turns up now and then.
    pub rare: bool,
    /// How many looks its mobs have, 8 when 0.
    pub variants: i64,
    /// Multiplies what its level and classification give.
    pub health: f64,
    pub damage: f64,
    pub armor: f64,
    /// How many percent of each school's damage it shrugs off, or below 0, takes more.
    pub resists: BTreeMap<String, f64>,
    /// What killing one does to its killers' standing.
    pub reputation: Option<Vec<StandingChange>>,
    /// The reputation faction its kind belongs to, whose standing sets how it treats each
    /// character, or "".
    pub faction: String,
    /// hostile or neutral, or for an NPC friendly or neutral.
    pub reaction: String,
    pub aggro_radius: f64,
    /// Its mobs join a fight one of the same creature near them is in.
    pub social: bool,
    /// aquatic stays in deep water, hydrophobic out of it, amphibious and "" go in and out.
    pub water: String,
    /// It sees players in stealth as if they weren't.
    pub sees_stealth: bool,
    /// The stealth status it spawns with and takes up again as it resets, if any.
    pub stealthed: String,
    /// The levels it suggests: what a placement of it that sets none is put up at.
    pub levels: Option<Levels>,
    pub attack: Attack,
    pub speed: f64,
    pub abilities: Vec<AbilityPick>,
    pub resource: Option<Resource>,
    pub on_death: String,
    /// What it drops, or None for the default.
    pub loot: Option<Loot>,
    pub tactics: Tactics,
    /// How it fights after it starts as these fields say: each in order, the next starting when
    /// one of its triggers fires, once the one before has lasted its least.
    pub phases: Vec<Phase>,
    /// Phases that break into the one it's in and go back to it when they end.
    pub intermissions: Vec<Phase>,
    /// The music for its fight, as it names it: a bare name its own package's.
    pub boss_track: Option<String>,
    /// Parts of its fight that switch on by the level its mob is: each adds to these fields
    /// while the mob's level is in its range (at_level).
    pub layers: Vec<Layer>,
    /// What a boss asks of its room beyond what every boss room has (ROOM_FEATURES).
    pub room: Vec<String>,
    /// A thing a fight brings, such as a totem or a crystal, not a beast: it never moves, turns
    /// or swings, and uses its abilities from where it stands. Breaking it is killing it.
    pub object: bool,
    /// The record as read, before a placement or a level changed it, or None for the record
    /// itself.
    #[serde(skip)]
    pub base: Option<Arc<Creature>>,
    /// The abilities its layers bring that are off at its mob's level, which it never uses.
    #[serde(skip)]
    pub off: Vec<String>,
    /// The abilities in its kit only because another it has casts them, with castAbility, which
    /// its tactics never pick on their own.
    #[serde(skip)]
    pub cast_only: Vec<String>,
    /// What it casts with, from its abilities and the world's statuses, or None with none.
    #[serde(skip)]
    pub kit: Option<Arc<Class>>,
}

/// A part of a creature's fight that's on while its mob's level is from `min_level` to
/// `max_level`, either open, adding its abilities, tactics, phases and intermissions to the
/// creature's own.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Layer {
    pub name: String,
    pub min_level: Option<i64>,
    pub max_level: Option<i64>,
    pub abilities: Vec<AbilityPick>,
    /// Abilities it puts first in the creature's tactics, and in each of its phases' and
    /// intermissions' that has its own.
    pub tactics: Vec<String>,
    /// Phases added after the creature's, or before the one each names in `before`.
    pub phases: Vec<Phase>,
    pub intermissions: Vec<Phase>,
}

impl Layer {
    /// Whether it's on for a mob at `level`.
    pub fn on_at(&self, level: i64) -> bool {
        self.min_level.is_none_or(|lo| level >= lo) && self.max_level.is_none_or(|hi| level <= hi)
    }

    /// The abilities it names: its own, its tactics', and its phases' and intermissions'.
    pub fn ability_ids(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let phases = self.phases.iter().chain(&self.intermissions);
        let listed = phases.flat_map(|p| {
            let t = p.tactics.iter().flat_map(|t| t.abilities.iter());
            t.chain(p.used())
        });
        let own = self.abilities.iter().map(|p| &p.id);
        for id in own.chain(&self.tactics).chain(listed) {
            if !out.contains(id) {
                out.push(id.clone());
            }
        }
        out
    }
}

/// What a boss can ask of its room beyond what every boss room has: `cover` to hide behind, a
/// `platform` raised over the floor, and `openSky`, no roof over it.
pub const ROOM_FEATURES: [&str; 4] = ["cover", "platform", "openSky", "water"];

/// A creature's tag for a boss that plays well alone, which a solo dungeon draws from.
pub const SOLO_TAG: &str = "solo";

/// The families of spots every boss room promises: `edge-1`, `edge-2` and on round its edge, where
/// adds come in, and `far-1` and on, a few places far across it. A summon or phase naming a family
/// picks among its members, so a stock boss can use them in any room that marks them.
pub const SPOT_FAMILIES: [&str; 2] = ["edge", "far"];

/// Whether spot name `name` is a family's (SPOT_FAMILIES).
pub fn is_spot_family(name: &str) -> bool {
    SPOT_FAMILIES.contains(&name)
}

/// The members of family `name` among `spots`, `<name>-<n>` each, in order of n; none when it
/// isn't a family.
pub fn spot_family(spots: &BTreeMap<String, [f64; 3]>, name: &str) -> Vec<[f64; 3]> {
    if !is_spot_family(name) {
        return Vec::new();
    }
    let mut out: Vec<(u32, [f64; 3])> = spots
        .iter()
        .filter_map(|(k, at)| {
            let n = k.strip_prefix(name)?.strip_prefix('-')?.parse().ok()?;
            Some((n, *at))
        })
        .collect();
    out.sort_by_key(|(n, _)| *n);
    out.into_iter().map(|(_, at)| at).collect()
}

/// The least a phase lasts before the next can start, when it doesn't say.
pub const PHASE_LEAST_SECONDS: f64 = 4.0;

/// One stage of a boss's fight, or an intermission that breaks into one.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Phase {
    pub name: String,
    pub starts: Triggers,
    /// An intermission's: what ends it, its phase seconds counted from when it began.
    pub ends: Triggers,
    /// An intermission's: it comes again this many seconds after it last ended, or never at 0.
    pub every: f64,
    /// The least it lasts before the next can start, PHASE_LEAST_SECONDS when None.
    pub min_seconds: Option<f64>,
    /// How it picks its abilities while it lasts, or None to keep what it had.
    pub tactics: Option<Tactics>,
    /// An ability it uses as it starts, or "".
    pub enter: String,
    /// An intermission's: an ability it uses as it ends, or "".
    pub leave: String,
    /// One of its placement's spots, which it goes to and fights from, or "".
    pub spot: String,
    /// At its spot nothing can target or hurt it.
    pub away: bool,
    /// Seconds it can't be targeted or hurt as it starts.
    pub untouchable: f64,
    /// A layer's phase: the creature's phase it comes before, or "" for after them all.
    pub before: String,
}

impl Phase {
    /// The abilities it uses as it starts and ends.
    pub fn used(&self) -> impl Iterator<Item = &String> {
        [&self.enter, &self.leave].into_iter().filter(|id| !id.is_empty())
    }

    /// The least it lasts, in seconds.
    pub fn least(&self) -> f64 {
        self.min_seconds.unwrap_or(PHASE_LEAST_SECONDS)
    }
}

/// What can start or end a phase: whichever comes first. None fires with none set.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Triggers {
    /// Its health under this share of its most, in percent.
    pub health_below: Option<f64>,
    /// Seconds since the fight began.
    pub fight_seconds: Option<f64>,
    /// Seconds since the phase it's in began.
    pub phase_seconds: Option<f64>,
    /// The adds it brought since the phase it's in began all dead.
    pub adds_dead: bool,
}

impl Triggers {
    /// Whether any is set.
    pub fn any(&self) -> bool {
        self.health_below.is_some()
            || self.fight_seconds.is_some()
            || self.phase_seconds.is_some()
            || self.adds_dead
    }

    /// Whether one can fire with the boss out of reach: one of time or adds.
    pub fn without_harm(&self) -> bool {
        self.fight_seconds.is_some() || self.phase_seconds.is_some() || self.adds_dead
    }
}

impl Creature {
    /// The boss track its fight plays: another package's as <package>:<name>, the World's own by
    /// its name alone, as every name is seen from the World.
    pub fn track(&self) -> Option<&str> {
        self.boss_track.as_deref().filter(|t| !t.is_empty())
    }

    /// The abilities its phases and intermissions use, beyond its own: those their tactics list
    /// and those they enter with.
    pub fn phase_abilities(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for p in self.phases.iter().chain(&self.intermissions) {
            let listed = p.tactics.iter().flat_map(|t| t.abilities.iter());
            for id in listed.chain(p.used()) {
                if !out.contains(id) {
                    out.push(id.clone());
                }
            }
        }
        out
    }

    /// Whether a mob of it built for `size` players has ability `id`: every one unless its pick
    /// gives group sizes that leave `size` out, or a layer off at its level brings it.
    pub fn has_for(&self, id: &str, size: i64) -> bool {
        !self.off.iter().any(|o| o == id)
            && self
                .abilities
                .iter()
                .filter(|p| p.id == id)
                .all(|p| p.on_for(size))
    }

    /// The record as read, before a placement or a level changed it.
    pub fn record(self: &Arc<Creature>) -> Arc<Creature> {
        self.base.clone().unwrap_or_else(|| self.clone())
    }

    /// Its layers' level edges: each level where one of them switches on or off, from `lo` to
    /// `hi`, with `lo` first. A mob at each of them fights as every mob in its range can.
    pub fn layer_levels(&self, lo: i64, hi: i64) -> Vec<i64> {
        let mut out = vec![lo];
        for l in &self.layers {
            let edges = [l.min_level, l.max_level.map(|h| h + 1)];
            for e in edges.into_iter().flatten() {
                if e > lo && e <= hi && !out.contains(&e) {
                    out.push(e);
                }
            }
        }
        out.sort_unstable();
        out
    }

    /// It as a mob at `level` fights: its layers on at that level added to its own fields, and
    /// the abilities of those off marked so it never uses them. Itself when it has no layers.
    pub fn at_level(self: &Arc<Creature>, level: i64) -> Arc<Creature> {
        if self.layers.is_empty() {
            return self.clone();
        }
        let mut c = (**self).clone();
        c.base = Some(self.record());
        let on: Vec<&Layer> = self.layers.iter().filter(|l| l.on_at(level)).collect();
        for l in &on {
            for p in &l.abilities {
                if !c.abilities.iter().any(|a| a.id == p.id) {
                    c.abilities.push(p.clone());
                }
            }
            let first = |t: &mut Tactics| {
                let ahead: Vec<String> = l
                    .tactics
                    .iter()
                    .filter(|id| !t.abilities.contains(id))
                    .cloned()
                    .collect();
                t.abilities.splice(0..0, ahead);
            };
            if !l.tactics.is_empty() {
                first(&mut c.tactics);
                let phases = c.phases.iter_mut().chain(c.intermissions.iter_mut());
                for t in phases.filter_map(|p| p.tactics.as_mut()) {
                    first(t);
                }
            }
            let add = |phases: &mut Vec<Phase>, new: &[Phase]| {
                for p in new {
                    let mut t = p.clone();
                    if let Some(t) = t.tactics.as_mut() {
                        first(t);
                    }
                    match phases
                        .iter()
                        .position(|q| !p.before.is_empty() && q.name == p.before)
                    {
                        Some(i) => phases.insert(i, t),
                        None => phases.push(t),
                    }
                }
            };
            add(&mut c.phases, &l.phases);
            add(&mut c.intermissions, &l.intermissions);
        }
        let mut used: Vec<String> = c.abilities.iter().map(|p| p.id.clone()).collect();
        used.extend(c.tactics.abilities.iter().cloned());
        used.extend(c.phase_abilities());
        used.push(c.on_death.clone());
        c.off = self
            .layers
            .iter()
            .flat_map(|l| l.ability_ids())
            .filter(|id| !used.contains(id))
            .collect();
        c.off.dedup();
        Arc::new(c)
    }
}

/// A level, or the lowest and highest a mob can be.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Levels(pub [i64; 2]);

impl<'de> Deserialize<'de> for Levels {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Levels, D::Error> {
        let v = Value::deserialize(d)?;
        if let Ok(one) = i64::deserialize(&v) {
            return Ok(Levels([one, one]));
        }
        match <Vec<i64>>::deserialize(&v) {
            Ok(two) if two.len() == 2 => Ok(Levels([two[0].min(two[1]), two[0].max(two[1])])),
            _ => Err(serde::de::Error::custom(format!(
                "levels: want a level or [min, max], got {v}"
            ))),
        }
    }
}

/// A number, or a [min, max] range of them.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Span(pub [f64; 2]);

impl<'de> Deserialize<'de> for Span {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Span, D::Error> {
        let v = Value::deserialize(d)?;
        if let Some(one) = v.as_f64() {
            return Ok(Span([one, one]));
        }
        match <Vec<f64>>::deserialize(&v) {
            Ok(two) if two.len() == 2 => Ok(Span([two[0].min(two[1]), two[0].max(two[1])])),
            _ => Err(serde::de::Error::custom(format!(
                "want a number or [min, max], got {v}"
            ))),
        }
    }
}

/// Where a placed mob or NPC stands, [x, y, z] in feet. A y of null in the file stands it on the
/// ground wherever that is, never on a floor, and reads as NaN.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spot(pub [f64; 3]);

impl Spot {
    /// Whether it stands on the ground wherever that is.
    pub fn on_ground(&self) -> bool {
        self.0[1].is_nan()
    }
}

impl std::ops::Index<usize> for Spot {
    type Output = f64;
    fn index(&self, i: usize) -> &f64 {
        &self.0[i]
    }
}

impl<'de> Deserialize<'de> for Spot {
    /// Reads a null as NaN.
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Spot, D::Error> {
        let raw = <[Option<f64>; 3]>::deserialize(d)?;
        Ok(Spot(raw.map(|v| v.unwrap_or(f64::NAN))))
    }
}

impl Serialize for Spot {
    /// Writes a NaN y as null, as it was read.
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut raw = self.0.map(Some);
        if self.on_ground() {
            raw[1] = None;
        }
        raw.serialize(s)
    }
}

/// What a placed NPC sells: items by id, in the order its shop shows them.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Vendor {
    pub sells: Vec<String>,
    /// Whether it mends gear. Left out, it does when it sells weapons or armor.
    pub repairs: Option<bool>,
    /// How many times its price it asks for an item, by the id `sells` gives it. One it doesn't
    /// list goes at its price.
    pub markups: BTreeMap<String, f64>,
}

impl Vendor {
    /// What it asks for `item`, whose price is `price`, before any discount.
    pub fn price_of(&self, item: &str, price: i64) -> i64 {
        match self.markups.get(item) {
            Some(m) if *m > 0.0 => (price as f64 * m).round() as i64,
            _ => price,
        }
    }
}

/// What a placed NPC teaches: a profession, its ranks up to the one named `up_to`, and its recipes
/// that have a cost.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Trains {
    pub profession: String,
    pub up_to: String,
}

/// A way a placed mob walks: its points, [x, z] in feet, in order, and from the last back to the
/// first with `loop`, or back the way it came without.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Patrol {
    pub points: Vec<[f64; 2]>,
    pub r#loop: bool,
    /// Seconds it stands at each point it comes to.
    pub pause: Span,
}

/// Where a placed mob may fight: outside it, it gives up and goes home.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Leash {
    /// Its outline's corners, [x, z] in continent feet.
    pub corners: Vec<[f64; 2]>,
    /// The lowest and highest its feet can be in it, or any height.
    pub heights: Option<[f64; 2]>,
}

impl Leash {
    /// Whether a mob standing at `at`, [x, y, z] in feet, is inside.
    pub fn holds(&self, at: [f64; 3]) -> bool {
        self.heights.is_none_or(|[lo, hi]| at[1] >= lo && at[1] <= hi)
            && crate::areas::in_polygon(&self.corners, [at[0], at[2]])
    }
}

/// A hireling written by hand in a Tavern's roster: its class and specialization, and whatever
/// else it says, the rest made for it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Hireling {
    pub class: String,
    pub specialization: String,
    /// Its whole name, or "" for one made from its origin's names.
    pub name: String,
    /// Its origin, or "" for one picked.
    pub origin: String,
    /// Look settings over the one made for it.
    pub look: serde_json::Map<String, serde_json::Value>,
}

/// A placed NPC's `hirelings`: true for a Tavern whose roster is all made, a list for one with
/// hirelings written by hand, and false or nothing for an NPC that isn't one.
fn tavern<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Vec<Hireling>>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Tavern {
        Flag(bool),
        Roster(Vec<Hireling>),
    }
    Ok(match Option::<Tavern>::deserialize(d)? {
        Some(Tavern::Flag(true)) => Some(Vec::new()),
        Some(Tavern::Roster(list)) => Some(list),
        Some(Tavern::Flag(false)) | None => None,
    })
}

/// A mob or NPC placed by hand on a continent, from its spawns.json.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Placed {
    pub id: String,
    pub creature: String,
    /// The kind of NPC, in place of a creature.
    pub npc: String,
    /// An NPC's own name, in place of its kind's, and its own title.
    pub name: String,
    pub title: String,
    /// Which way its looks lean, feminine or masculine, in place of its kind's.
    pub lean: String,
    /// What it says when talked to, in place of its kind's lines.
    pub dialogue: String,
    pub vendor: Option<Vendor>,
    pub trains: Option<Trains>,
    /// It handles mail, as an innkeeper does.
    pub mail: bool,
    /// Characters can make it their home.
    pub innkeeper: bool,
    /// It's a Tavern, offering hirelings: those written by hand, the rest made for it. None for
    /// an NPC that isn't one.
    #[serde(deserialize_with = "tavern")]
    pub hirelings: Option<Vec<Hireling>>,
    /// An innkeeper's rest area as an area of the continent's regions.json, read when it has no
    /// `rest` of its own.
    pub rest_area: String,
    /// Its rest area's corners, [x, z] in continent feet, or none.
    pub rest: Vec<[f64; 2]>,
    #[serde(skip)]
    pub continent: String,
    pub at: Spot,
    pub yaw: f64,
    /// The levels it's put up at, or None for its creature's.
    pub levels: Option<Levels>,
    /// A creature's classification in place of its own, or "" for its own.
    pub classification: String,
    /// Meant to be fought alone, not in a pull: tougher and bigger. Never a boss.
    pub solo_pull: bool,
    /// Sees through stealth, whatever its creature does.
    pub sees_stealth: bool,
    /// Seconds after it dies.
    pub respawn: f64,
    /// Once dead it stays dead, as a boss in a dungeon's copy does for the copy's life.
    #[serde(skip)]
    pub stays_dead: bool,
    /// With no leash of its own it chases as far as its target goes, never giving up for its
    /// distance from home, as a mob in a dungeon's copy does.
    #[serde(skip)]
    pub chases_anywhere: bool,
    /// How far it strays from where it spawned, or None for the default: 30 ft for a mob, none
    /// for an NPC.
    pub wander: Option<f64>,
    /// A way it walks at peace, in place of wandering.
    pub patrol: Option<Patrol>,
    /// Where it may fight, in place of the usual distance from home.
    pub leash: Option<Leash>,
    /// Named places its creature's phases send it to, [x, y, z] in continent feet: a boss room's
    /// `edge-<n>` and `far-<n>` too (SPOT_FAMILIES).
    pub spots: BTreeMap<String, [f64; 3]>,
    /// The group it aggroes with on its continent, or "" for none: engaging one engages the others
    /// within PACK_FT of it.
    pub pack: String,
    /// The dungeon group it stands in, by the group's id, or "" for none. A switch can turn on
    /// when all of a group are dead.
    pub group: String,
    /// The size of its dungeon it's in, the most characters in a copy of that size, or 0 for the
    /// dungeon's smallest. A copy of one size has only that size's units.
    pub size: i64,
    /// The switch of its instanced Land it appears when, or "" for one there from the start.
    pub appears: String,
    /// What killing it does to its killers' standing, in place of its kind's, when it's not None.
    pub reputation: Option<Vec<StandingChange>>,
    /// Its faction, in place of its kind's.
    pub faction: String,
    /// How many players it's built to be fought by, and whether it grows for a bigger group that
    /// fights it; 0 and None take its zone's.
    pub group_size: i64,
    pub scales_to_group: Option<bool>,
    /// The spawn area it belongs to on its continent, or "" for none.
    pub spawn_area: String,
    /// Whether its spawn area refills: its mobs come back faster the fewer of them are alive.
    #[serde(skip)]
    pub refill: bool,
}

/// How near the others of a pack have to be to come in, each bringing in its own in turn. A pack
/// split into groups further apart is an error the editors point out; the game leaves them out of
/// each other's fights.
pub const PACK_FT: f64 = 250.0;

impl Placed {
    /// The faction a placed mob of kind c belongs to, or "".
    pub fn faction_of(&self, c: Option<&Creature>) -> String {
        match c {
            Some(c) if self.faction.is_empty() => c.faction.clone(),
            _ => self.faction.clone(),
        }
    }

    /// What killing a placed mob of kind c does to its killers' standing.
    pub fn reputation_of(&self, c: Option<&Creature>) -> Vec<StandingChange> {
        match (&self.reputation, c) {
            (None, Some(c)) => c.reputation.clone().unwrap_or_default(),
            (r, _) => r.clone().unwrap_or_default(),
        }
    }

    /// The lowest and highest level a placed mob of creature c is put up at: its own levels, or
    /// else those the creature suggests, or else 1.
    pub fn levels_of(&self, c: Option<&Creature>) -> (i64, i64) {
        let Levels([lo, hi]) = self
            .levels
            .or_else(|| c.and_then(|c| c.levels))
            .unwrap_or(Levels([1, 1]));
        (lo.max(1), hi.max(1))
    }
}

/// Names what a creature's fields name as the World sees them, by `seen`: its abilities, its
/// abilities on death and stealthed, its tactics' abilities, each phase's and intermission's
/// entering ability and tactics' abilities, and the items it drops.
pub(crate) fn name_as_seen(fields: &mut Map<String, Value>, seen: &dyn Fn(&str) -> String) {
    let mut each = |v: &mut Value| {
        if let Value::String(s) = v {
            *s = seen(s);
        }
    };
    for key in ["phases", "intermissions"] {
        for phase in fields
            .get_mut(key)
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            for key in ["enter", "leave"] {
                phase.get_mut(key).into_iter().for_each(&mut each);
            }
            let tactics = phase.get_mut("tactics").and_then(|t| t.get_mut("abilities"));
            tactics
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
                .for_each(&mut each);
        }
    }
    for pick in fields
        .get_mut("abilities")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        match pick {
            Value::Object(o) => o.get_mut("id").into_iter().for_each(&mut each),
            v => each(v),
        }
    }
    for key in ["onDeath", "stealthed", "bossTrack"] {
        fields.get_mut(key).into_iter().for_each(&mut each);
    }
    let tactics = fields.get_mut("tactics").and_then(|t| t.get_mut("abilities"));
    tactics
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
        .for_each(&mut each);
    let items = fields.get_mut("loot").and_then(|l| l.get_mut("items"));
    for item in items.and_then(Value::as_array_mut).into_iter().flatten() {
        item.get_mut("item").into_iter().for_each(&mut each);
    }
}

/// The records of kind `kind` of every package the World is played among (`Source::all_records`)
/// whose own ids have no folders in them.
fn every(source: &Source, kind: &str) -> Vec<(String, Value)> {
    source
        .all_records(kind)
        .into_iter()
        .filter(|(id, _)| !wanderdelve_source::names::own_id(id).contains('/'))
        .collect()
}

/// The World's own records of kind `kind` whose ids have no folders in them, in order of id.
fn top(source: &Source, kind: &str) -> Vec<(String, Value)> {
    source
        .records(kind)
        .into_iter()
        .filter(|(id, _)| !id.contains('/'))
        .collect()
}

/// The world's creatures: its own, from creatures/<id>.json, and every other package's,
/// `<slug>:<id>`, each as the world changes it with a creature of its own that overrides it, in
/// order of id, leaving out any it can't read. A change it can't read, or to a creature there
/// isn't, is left out.
pub(crate) fn read_creatures(source: &Source) -> Vec<Creature> {
    let mut out = Vec::new();
    for (path, v) in source
        .own_records("creatures")
        .into_iter()
        .filter(|(id, _)| !id.contains('/'))
    {
        match serde_json::from_value::<Creature>(v).map(Some) {
            Ok(Some(c)) if c.id.contains(':') => {
                tracing::warn!(
                    "worlds: skipping {path}: its id, {}, names another package's",
                    c.id
                )
            }
            Ok(Some(c)) if !c.id.is_empty() => out.push(c),
            Ok(_) => tracing::warn!("worlds: skipping a creature: {path}: it has no id"),
            Err(e) => tracing::warn!("worlds: skipping a creature: {path}: {e}"),
        }
    }
    let mut changes = source.overrides("creatures");
    for (slug, id, v) in source.others_records("creatures") {
        let Value::Object(mut fields) = v else { continue };
        let key = source.as_seen(slug, &id);
        name_as_seen(&mut fields, &|s| source.as_seen(slug, s));
        fields.insert("id".into(), Value::String(key.clone()));
        if let Some(change) = changes.remove(&key) {
            let changed = crate::source::laid_over(fields.clone(), &change);
            match serde_json::from_value::<Creature>(Value::Object(changed)) {
                Ok(mut c) => {
                    c.id = key;
                    out.push(c);
                    continue;
                }
                Err(e) => tracing::warn!("worlds: skipping the change to {key}: {e}"),
            }
        }
        match serde_json::from_value::<Creature>(Value::Object(fields)) {
            Ok(c) => out.push(c),
            Err(e) => tracing::warn!("worlds: skipping creature {key}: {e}"),
        }
    }
    for key in changes.keys() {
        tracing::warn!("worlds: skipping the change to {key}: there's no such creature");
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

/// The world's kinds of NPC, from npcs/<id>.json, its own and other packages', in order of id,
/// leaving out any it can't read.
/// Each is friendly unless it says it's neutral: an NPC is never hostile.
pub(crate) fn read_npcs(source: &Source) -> Vec<Creature> {
    let mut out = Vec::new();
    for (path, v) in every(source, "npcs") {
        let mut c = match serde_json::from_value::<Creature>(v).map(Some) {
            Ok(Some(c)) if !c.id.is_empty() => c,
            Ok(_) => {
                tracing::warn!("worlds: skipping an NPC: {path}: it has no id");
                continue;
            }
            Err(e) => {
                tracing::warn!("worlds: skipping an NPC: {path}: {e}");
                continue;
            }
        };
        if c.reaction != "neutral" {
            if !c.reaction.is_empty() && c.reaction != "friendly" {
                tracing::warn!("worlds: {path}: an NPC can't be {}, so it's friendly", c.reaction);
            }
            c.reaction = "friendly".to_string();
        }
        c.npc = true;
        c.loot = None;
        out.push(c);
    }
    // Kinds are found by id, so they're kept in its order, others' among the World's own.
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

/// Every <dir>/<id>.json read into a T, in order of path, leaving out any it can't read or with
/// no id (abilities.go's readGameData).
pub(crate) fn read_game_data<T: serde::de::DeserializeOwned>(
    source: &Source,
    dir: &str,
    id: fn(&T) -> &str,
) -> Vec<T> {
    read_rows(top(source, dir), id)
}

/// As `read_game_data`, of every package the World is played among, others' ids `<slug>:<id>`.
pub(crate) fn read_every<T: serde::de::DeserializeOwned>(
    source: &Source,
    dir: &str,
    id: fn(&T) -> &str,
) -> Vec<T> {
    read_rows(every(source, dir), id)
}

/// Rows `rows` read into Ts, leaving out any it can't read or with no id.
fn read_rows<T: serde::de::DeserializeOwned>(rows: Vec<(String, Value)>, id: fn(&T) -> &str) -> Vec<T> {
    let mut out = Vec::new();
    for (path, v) in rows {
        match serde_json::from_value::<T>(v).map(Some) {
            Ok(Some(v)) if !id(&v).is_empty() => out.push(v),
            Ok(_) => tracing::warn!("worlds: skipping {path}: it has no id"),
            Err(e) => tracing::warn!("worlds: skipping {path}: {e}"),
        }
    }
    out
}

/// The class each creature and NPC casts with, as `kit_of` builds it, as JSON, for what reads
/// more of it than the game plays, such as how its abilities and statuses look: its abilities,
/// kit ones with their params set, and the world's statuses and those of each kit it picks from.
pub(crate) fn class_jsons(source: &Source) -> Vec<serde_json::Value> {
    let by_id = |dir: &str| -> Vec<(String, serde_json::Value)> {
        top(source, dir)
            .into_iter()
            .map(|(_, v)| v)
            .filter_map(|v| Some((v["id"].as_str().filter(|id| !id.is_empty())?.to_string(), v)))
            .collect()
    };
    let abilities: BTreeMap<String, serde_json::Value> = by_id("abilities").into_iter().collect();
    let statuses: Vec<serde_json::Value> = by_id("statuses").into_iter().map(|(_, v)| v).collect();
    let kits = crate::kits::read_kits(source);
    let kit_statuses = crate::kits::kit_status_jsons(source);
    let mut out = Vec::new();
    for c in read_creatures(source).into_iter().chain(read_npcs(source)) {
        let mut picks = c.abilities.clone();
        if !c.on_death.is_empty() {
            picks.push(AbilityPick {
                id: c.on_death.clone(),
                ..AbilityPick::default()
            });
        }
        let mut used: Vec<&str> = Vec::new();
        let mut list: Vec<serde_json::Value> = Vec::new();
        for pick in &picks {
            if list.iter().any(|a| a["id"] == pick.id.as_str()) {
                continue;
            }
            if from_kit(&pick.id) {
                if let Ok(a) = crate::kits::kit_ability_json(&kits, pick) {
                    list.push(a);
                    used.push(pick.id.split_once('/').map_or(pick.id.as_str(), |(k, _)| k));
                }
            } else if let Some(a) = abilities.get(&pick.id) {
                list.push(a.clone());
            }
        }
        if from_kit(&c.stealthed) {
            used.push(
                c.stealthed
                    .split_once('/')
                    .map_or(c.stealthed.as_str(), |(k, _)| k),
            );
        }
        let mut own = statuses.clone();
        let mut kits_used: Vec<&str> = Vec::new();
        for k in used {
            if !kits_used.contains(&k) {
                kits_used.push(k);
                own.extend(kit_statuses.get(k).into_iter().flatten().cloned());
            }
        }
        out.push(serde_json::json!({
            "id": format!("creatures/{}", c.id),
            "name": c.name,
            "abilities": list,
            "statuses": own,
        }));
    }
    out
}

/// What a creature casts with: a class with the id creatures/<id>, of its abilities, the world's
/// statuses and those of each kit it picks from, and its resource, or None if it has no abilities
/// there are. Play builds the same from the files (client/src/play/creatureKit.js). An onDeath
/// that's a channel, which it can't use as it dies, is taken off the creature.
pub fn kit_of(
    c: &mut Creature,
    abilities: &[Ability],
    statuses: &[Status],
    kits: &Kits,
) -> Option<Arc<Class>> {
    let mut kit = Class {
        id: format!("creatures/{}", c.id),
        name: c.name.clone(),
        statuses: statuses.to_vec(),
        ..Class::default()
    };
    let mut used: Vec<String> = Vec::new(); // the kits it picks from, in order
    let use_kit = |used: &mut Vec<String>, id: &str| {
        let name = id.split_once('/').map_or(id, |(n, _)| n);
        if !used.iter().any(|u| u == name) {
            used.push(name.to_string());
        }
    };
    let add = |kit: &mut Class, used: &mut Vec<String>, pick: &AbilityPick| {
        if kit.ability(&pick.id).is_some() {
            return;
        }
        if from_kit(&pick.id) {
            match kit_ability(kits, pick) {
                Ok(a) => {
                    kit.abilities.push(a);
                    use_kit(used, &pick.id);
                }
                Err(e) => tracing::warn!("worlds: creature {}: {e}", c.id),
            }
            return;
        }
        match abilities.iter().find(|a| a.id == pick.id) {
            Some(a) => kit.abilities.push(a.clone()),
            None => tracing::warn!(
                "worlds: creature {} has an ability there isn't: {}",
                c.id,
                pick.id
            ),
        }
    };
    // Every pick that sets params comes before an ability only named, in a phase, a tactic or
    // a layer, so the named one takes the pick's params, not its kit's defaults.
    for pick in c
        .abilities
        .iter()
        .chain(c.layers.iter().flat_map(|l| &l.abilities))
    {
        add(&mut kit, &mut used, pick);
    }
    for id in c.phase_abilities() {
        let pick = AbilityPick {
            id,
            ..AbilityPick::default()
        };
        add(&mut kit, &mut used, &pick);
    }
    for layer in &c.layers {
        for id in layer.ability_ids() {
            let pick = AbilityPick {
                id,
                ..AbilityPick::default()
            };
            add(&mut kit, &mut used, &pick);
        }
    }
    if !c.on_death.is_empty() {
        let pick = AbilityPick {
            id: c.on_death.clone(),
            ..AbilityPick::default()
        };
        add(&mut kit, &mut used, &pick);
        if kit.ability(&c.on_death).is_some_and(|a| a.channel.is_some()) {
            tracing::warn!(
                "worlds: creature {}'s onDeath, {}, is a channel, which it can't use as it dies",
                c.id,
                c.on_death
            );
            if !c.abilities.iter().any(|p| p.id == c.on_death) {
                kit.abilities.retain(|a| a.id != c.on_death);
            }
            c.on_death.clear();
        }
    }
    // What its abilities and its kits' statuses cast with castAbility comes too, and what those
    // cast, but only for them to cast: its tactics never pick one on its own.
    let mut cast_only: Vec<String> = Vec::new();
    let mut tried: Vec<String> = Vec::new();
    loop {
        let mut names = Vec::new();
        for a in &kit.abilities {
            a.effects.iter().for_each(|e| cast_names(e, &mut names));
        }
        let kit_statuses = used.iter().filter_map(|n| kits.get(n)).flat_map(|k| &k.statuses);
        for s in statuses.iter().chain(kit_statuses) {
            s.effects.iter().for_each(|e| status_cast_names(e, &mut names));
        }
        names.retain(|n| kit.ability(n).is_none() && !tried.contains(n));
        names.sort();
        names.dedup();
        if names.is_empty() {
            break;
        }
        for id in names {
            tried.push(id.clone());
            let before = kit.abilities.len();
            add(
                &mut kit,
                &mut used,
                &AbilityPick {
                    id: id.clone(),
                    ..AbilityPick::default()
                },
            );
            if kit.abilities.len() > before {
                cast_only.push(id);
            }
        }
    }
    c.cast_only = cast_only;
    if kit.abilities.is_empty() && c.stealthed.is_empty() {
        return None;
    }
    if from_kit(&c.stealthed) {
        use_kit(&mut used, &c.stealthed);
    }
    for name in &used {
        if let Some(k) = kits.get(name) {
            kit.statuses.extend(k.statuses.iter().cloned());
        }
    }
    if let Some(r) = &c.resource {
        kit.resources = vec![r.clone()];
    }
    Some(Arc::new(kit))
}

/// The abilities an effect casts with castAbility, its own and those of the effects inside it.
fn cast_names(e: &Effect, out: &mut Vec<String>) {
    if e.r#type == "castAbility" && !e.ability.is_empty() {
        out.push(e.ability.clone());
    }
    for inner in [&e.per_stack, &e.effect, &e.on_enter].into_iter().flatten() {
        cast_names(inner, out);
    }
    e.effects.iter().for_each(|inner| cast_names(inner, out));
}

/// The abilities a status's effect casts with castAbility, through its trigger's effect, the
/// effects it adds and the status effects inside it.
fn status_cast_names(e: &StatusEffect, out: &mut Vec<String>) {
    if let Some(inner) = &e.effect {
        cast_names(inner, out);
    }
    e.add_effects.iter().for_each(|inner| cast_names(inner, out));
    e.status_effects
        .iter()
        .for_each(|inner| status_cast_names(inner, out));
}

/// The creatures and NPCs placed by hand in each continent's spawns.json. A spawns file that's
/// missing places none. Those it can't read, or whose creature or kind of NPC the world hasn't
/// got, are left out and logged.
pub(crate) fn read_placed_mobs(
    source: &Source,
    continents: &[String],
    creatures: &dyn Fn(&str) -> bool,
    npcs: &dyn Fn(&str) -> bool,
) -> Vec<Placed> {
    continents
        .iter()
        .flat_map(|c| read_placed(c, source.land_records(c, "spawns"), creatures, npcs))
        .collect()
}

/// The mobs and NPCs `spawns` places on `continent`, a continent or a dungeon. One that doesn't
/// read, or that's of a kind there isn't, is left out, with a warning.
pub(crate) fn read_placed(
    continent: &str,
    spawns: Vec<(String, serde_json::Value)>,
    creatures: &dyn Fn(&str) -> bool,
    npcs: &dyn Fn(&str) -> bool,
) -> Vec<Placed> {
    let mut out = Vec::new();
    let path = format!("{continent}'s spawns");
    for (i, raw) in spawns {
        let mut p: Placed = match serde_json::from_value(raw) {
            Ok(p) => p,
            Err(e) => {
                tracing::warn!("worlds: {path}: skipping placed {i}: {e}");
                continue;
            }
        };
        if !p.creature.is_empty() && !creatures(&p.creature) {
            tracing::warn!(
                "worlds: {path}: {} places a creature there isn't: {}",
                p.id,
                p.creature
            );
            continue;
        }
        if p.creature.is_empty() && !npcs(&p.npc) {
            tracing::warn!("worlds: {path}: {} places an NPC there isn't: {:?}", p.id, p.npc);
            continue;
        }
        p.continent = continent.to_string();
        out.push(p);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A boss with a base kit and three layers: a stand-in bite to level 29, a crushing bite from
    /// 30, and from 20 a howl phase put before its frenzy.
    fn layered() -> Arc<Creature> {
        let c: Creature = serde_json::from_value(json!({
            "id": "wolf-boss", "name": "Wolf Boss",
            "abilities": ["beast/claw"],
            "tactics": {"type": "priority", "abilities": ["beast/claw"]},
            "phases": [{"name": "frenzy", "starts": {"healthBelow": 30},
                "tactics": {"type": "priority", "abilities": ["beast/claw"]}}],
            "layers": [
                {"name": "bite", "maxLevel": 29, "abilities": ["beast/bite"], "tactics": ["beast/bite"]},
                {"name": "crush", "minLevel": 30, "abilities": ["beast/crush"], "tactics": ["beast/crush"]},
                {"name": "howl", "minLevel": 20, "phases": [{"name": "howl", "before": "frenzy",
                    "starts": {"healthBelow": 60}, "enter": "beast/howl"}]}
            ]
        }))
        .unwrap();
        Arc::new(c)
    }

    fn ids(c: &Creature) -> Vec<&str> {
        c.abilities.iter().map(|p| p.id.as_str()).collect()
    }

    /// Each layer is on only in its levels, a stand-in giving way to what replaces it at the
    /// edge, and what's off is marked so it's never used.
    #[test]
    fn layers_switch_on_by_level() {
        let c = layered();
        let low = c.at_level(10);
        assert_eq!(ids(&low), ["beast/claw", "beast/bite"]);
        assert!(low.phases.len() == 1 && low.has_for("beast/bite", 1));
        assert!(!low.has_for("beast/crush", 1) && !low.has_for("beast/howl", 1));
        let mid = c.at_level(29);
        assert_eq!(ids(&mid), ["beast/claw", "beast/bite"]);
        assert!(mid.has_for("beast/howl", 1), "howl is on from 20");
        let top = c.at_level(30);
        assert_eq!(ids(&top), ["beast/claw", "beast/crush"]);
        assert!(!top.has_for("beast/bite", 1) && top.has_for("beast/crush", 1));
        assert_eq!(c.layer_levels(10, 40), [10, 20, 30]);
        assert_eq!(c.layer_levels(25, 29), [25]);
    }

    /// A layer's tactics come first, in the creature's and in each phase's that has its own, and
    /// its phase goes before the one it names.
    #[test]
    fn a_layers_tactics_come_first_and_its_phase_before_the_one_it_names() {
        let top = layered().at_level(40);
        assert_eq!(top.tactics.abilities, ["beast/crush", "beast/claw"]);
        let names: Vec<&str> = top.phases.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["howl", "frenzy"]);
        let frenzy = top.phases[1].tactics.as_ref().unwrap();
        assert_eq!(frenzy.abilities, ["beast/crush", "beast/claw"]);
    }

    /// A mob made again from one already at a level starts from the record, so nothing stacks.
    #[test]
    fn a_creature_at_a_level_keeps_its_record() {
        let c = layered();
        let top = c.at_level(40);
        let again = top.record().at_level(40);
        assert_eq!(ids(&again), ids(&top));
        assert_eq!(again.tactics, top.tactics);
        assert!(Arc::ptr_eq(&top.record(), &c));
        let plain = Arc::new(Creature::default());
        assert!(Arc::ptr_eq(&plain.at_level(5), &plain), "no layers, no copy");
    }

    #[test]
    fn a_spots_null_height_stands_it_on_the_ground() {
        let p: Placed = serde_json::from_str(r#"{"id":"mob1","creature":"wolf","at":[10,null,20]}"#).unwrap();
        assert!(
            p.at.on_ground() && p.at[0] == 10.0 && p.at[2] == 20.0,
            "at = {:?}",
            p.at
        );
        assert_eq!(serde_json::to_string(&p.at).unwrap(), "[10.0,null,20.0]");
        let p: Placed = serde_json::from_str(r#"{"at":[1,2,3]}"#).unwrap();
        assert!(!p.at.on_ground() && p.at[1] == 2.0 && !p.at[0].is_nan());
    }

    #[test]
    fn a_placements_leash_holds_what_is_inside_its_outline_and_heights() {
        let p: Placed = serde_json::from_value(json!({"id": "boss", "creature": "ogre", "at": [5, 0, 5],
            "leash": {"corners": [[0, 0], [10, 0], [10, 10], [0, 10]], "heights": [-2, 8]}}))
        .unwrap();
        let leash = p.leash.expect("a leash");
        assert!(leash.holds([5.0, 0.0, 5.0]) && leash.holds([9.0, 8.0, 1.0]));
        assert!(!leash.holds([11.0, 0.0, 5.0]), "outside its outline");
        assert!(
            !leash.holds([5.0, 9.0, 5.0]) && !leash.holds([5.0, -3.0, 5.0]),
            "outside its heights"
        );
        let p: Placed = serde_json::from_value(
            json!({"at": [0, 0, 0], "leash": {"corners": [[0, 0], [10, 0], [0, 10]]}}),
        )
        .unwrap();
        assert!(
            p.leash.expect("a leash").holds([1.0, 500.0, 1.0]),
            "a leash with no heights holds any"
        );
        let p: Placed = serde_json::from_value(json!({"at": [0, 0, 0]})).unwrap();
        assert!(p.leash.is_none());
    }

    #[test]
    fn levels_are_one_or_two() {
        for bad in [json!("three"), json!([1]), json!([1, 2, 3])] {
            assert!(
                serde_json::from_value::<Levels>(bad.clone()).is_err(),
                "{bad} read"
            );
        }
        assert_eq!(
            serde_json::from_value::<Levels>(json!([5, 2])).unwrap(),
            Levels([2, 5])
        );
    }

    /// What a creature's ability casts, by its bare name within its kit or through a status it
    /// puts on, is in the creature's kit, only to be cast.
    #[test]
    fn a_kit_holds_what_its_abilities_cast() {
        let world = crate::testworld::TestWorld::new("{}", &[])
            .record(
                "kits",
                "bugs",
                r#"{"id": "bugs", "abilities": [
                    {"id": "spit", "ability": {"name": "Spit", "target": "enemy", "effects": [
                        {"type": "castAbility", "affects": "self", "ability": "burst"},
                        {"type": "status", "affects": "self", "status": "bugs/charged"}]}},
                    {"id": "burst", "ability": {"name": "Burst", "target": "enemy",
                        "effects": [{"type": "damage", "affects": "target", "amount": 5}]}},
                    {"id": "pop", "ability": {"name": "Pop", "target": "enemy",
                        "effects": [{"type": "damage", "affects": "target", "amount": 5}]}}],
                  "statuses": [{"id": "bugs/charged", "duration": 5, "effects": [
                    {"type": "trigger", "on": "statusExpires",
                     "effect": {"type": "castAbility", "affects": "self", "ability": "pop"}}]}]}"#,
            )
            .record(
                "creatures",
                "beetle",
                r#"{"id": "beetle", "name": "Beetle", "look": {"body": "beetle"},
                    "abilities": ["bugs/spit"]}"#,
            )
            .open();
        let c = world.creature("beetle").unwrap();
        let kit = c.kit.as_ref().unwrap();
        for id in ["bugs/spit", "bugs/burst", "bugs/pop"] {
            assert!(kit.ability(id).is_some(), "the kit lacks {id}");
        }
        assert_eq!(c.cast_only, ["bugs/burst", "bugs/pop"]);
    }

    #[test]
    fn a_channel_cant_be_an_on_death() {
        let abilities: Vec<Ability> = serde_json::from_value(json!([
            {"id": "stab0001"}, {"id": "drai0001", "channel": {"duration": 3}}
        ]))
        .unwrap();
        let mut c = Creature {
            id: "gobl0001".into(),
            abilities: vec![AbilityPick {
                id: "stab0001".into(),
                ..AbilityPick::default()
            }],
            on_death: "drai0001".into(),
            ..Creature::default()
        };
        let kit = kit_of(&mut c, &abilities, &[], &crate::kits::stock_kits()).unwrap();
        assert_eq!(c.on_death, "", "onDeath is {:?}", c.on_death);
        assert!(kit.ability("drai0001").is_none());
    }

    fn picks(ids: &[&str]) -> Vec<AbilityPick> {
        ids.iter()
            .map(|id| AbilityPick {
                id: id.to_string(),
                ..AbilityPick::default()
            })
            .collect()
    }

    #[test]
    fn a_creature_s_kit_has_what_its_phases_use_and_a_placement_its_spots() {
        let mut c: Creature = serde_json::from_value(json!({
            "id": "hydr0001", "abilities": ["stock-gameplay:beast/bite"],
            "phases": [{"starts": {"healthBelow": 50}, "enter": "stock-gameplay:beast/frenzy",
                "tactics": {"type": "priority", "abilities": ["stock-gameplay:beast/rend"]}}],
            "intermissions": [{"starts": {"fightSeconds": 30}, "ends": {"addsDead": true},
                "spot": "pool", "away": true, "minSeconds": 0}]
        }))
        .unwrap();
        assert_eq!(c.phases[0].least(), PHASE_LEAST_SECONDS);
        assert_eq!(c.intermissions[0].least(), 0.0);
        assert!(c.intermissions[0].ends.without_harm() && !c.phases[0].starts.without_harm());
        let kit = kit_of(&mut c, &[], &[], &crate::kits::stock_kits()).unwrap();
        for id in ["beast/bite", "beast/frenzy", "beast/rend"] {
            assert!(kit.ability(&format!("stock-gameplay:{id}")).is_some(), "{id}");
        }
        let p: Placed =
            serde_json::from_value(json!({"at": [0, 0, 0], "spots": {"pool": [5, -4, 6]}})).unwrap();
        assert_eq!(p.spots["pool"], [5.0, -4.0, 6.0]);
    }

    #[test]
    fn a_creature_picks_from_any_kit() {
        let mut c = Creature {
            id: "wolf0001".into(),
            creature_type: "beast".into(),
            abilities: picks(&[
                "stock-gameplay:beast/rend",
                "stock-gameplay:giant/stomp",
                "stock-gameplay:undead/drain",
                "stock-gameplay:beast/nothing",
            ]),
            on_death: "stock-gameplay:beast/hide".into(),
            ..Creature::default()
        };
        let kit = kit_of(&mut c, &[], &[], &crate::kits::stock_kits()).unwrap();
        assert_eq!(kit.abilities.len(), 4);
        for id in [
            "stock-gameplay:giant/stomp",
            "stock-gameplay:undead/drain",
            "stock-gameplay:beast/hide",
        ] {
            assert!(kit.ability(id).is_some(), "{id}");
        }
        assert!(
            kit.status("stock-gameplay:beast/bleeding").is_some()
                && kit.status("stock-gameplay:undead/disease").is_some()
        );
        assert!(
            kit.status("stock-gameplay:humanoid/sneak").is_none(),
            "it has the statuses of a kit it doesn't pick from"
        );
    }

    #[test]
    fn a_stealthed_creature_gets_its_statuses_kit() {
        let mut c = Creature {
            id: "gobl0001".into(),
            creature_type: "humanoid".into(),
            stealthed: "stock-gameplay:beast/prowl".into(),
            ..Creature::default()
        };
        let kit = kit_of(&mut c, &[], &[], &crate::kits::stock_kits()).unwrap();
        assert!(kit.status("stock-gameplay:beast/prowl").is_some());
    }

    #[test]
    fn stock_creatures_are_good() {
        let (_dir, source) = crate::testworld::TestWorld::new("{}", &[]).source();
        let kits = crate::kits::stock_kits();
        let creatures = read_creatures(&source);
        assert!(creatures.len() > 200, "{}", creatures.len());
        for c in &creatures {
            assert!(c.id.starts_with("stock-gameplay:"), "{}", c.id);
            for id in [&c.on_death, &c.stealthed] {
                assert!(id.is_empty() || from_kit(id), "{}: {id} isn't from a kit", c.id);
            }
            for p in &c.abilities {
                kit_ability(&kits, p).unwrap_or_else(|e| panic!("{}: {e}", c.id));
            }
            assert!(
                c.loot.as_ref().is_none_or(|l| l.items.is_empty()),
                "{} drops written items, which a world may not have",
                c.id
            );
        }
    }
}

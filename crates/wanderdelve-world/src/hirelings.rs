//! A Tavern's roster: the hirelings a placed NPC whose `hirelings` is set offers. A roster has a
//! place for each of 2 tanks, 2 healers and 4 damage dealers. The hirelings written by hand take
//! the first places of their role, the ones kept from before keep theirs, and the game makes the
//! rest from the World's specializations of each role, repeating as few as it can. A place no
//! specialization can fill stays empty.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::World;
use crate::creatures::{Hireling, Placed};
use crate::names::Lean;
use crate::person_look::BodyBase;

/// The role of each place in a roster, in order.
pub const PLACES: [&str; 8] = [TANK, TANK, HEALER, HEALER, DAMAGE, DAMAGE, DAMAGE, DAMAGE];
pub const TANK: &str = "tank";
pub const HEALER: &str = "healer";
pub const DAMAGE: &str = "damage";

/// How many names are tried for a hireling before it takes one another hireling has.
const NAME_TRIES: usize = 8;

/// A hireling in a roster.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    /// Its place in the roster, from 0, as `PLACES` gives each its role.
    pub place: usize,
    pub name: String,
    pub origin: String,
    pub class: String,
    pub specialization: String,
    /// Its look, as a character's is kept.
    pub look: Map<String, Value>,
    /// It's written by hand, so it comes from the World each time, never from what was kept.
    #[serde(skip)]
    pub by_hand: bool,
}

impl Entry {
    /// Its role, as its place says.
    pub fn role(&self) -> &'static str {
        PLACES.get(self.place).copied().unwrap_or_default()
    }
}

/// What makes a Tavern's roster its own: its continent and id, `<continent>/<id>`.
pub fn tavern_key(p: &Placed) -> String {
    format!("{}/{}", p.continent, p.id)
}

/// Tavern `tavern`'s roster in World `world`, by place: its hirelings written by hand, those of
/// `kept` that the World can still have where their place hasn't one, and the rest made from
/// `seed`, the Game's. The same seed, World and kept hirelings give the same roster.
pub fn roster(world: &World, tavern: &Placed, kept: &[Entry], seed: u64) -> Vec<Entry> {
    let key = tavern_key(tavern);
    let mut places: Vec<Option<Entry>> = vec![None; PLACES.len()];
    let hand = tavern.hirelings.as_deref().unwrap_or_default();
    for h in hand {
        let Some(role) = role_of(world, &h.class, &h.specialization) else {
            tracing::warn!(
                "worlds: Tavern {key} leaves out a hireling: {} has no {} with a role",
                h.class,
                h.specialization
            );
            continue;
        };
        let Some(place) = (0..PLACES.len()).find(|&i| PLACES[i] == role && places[i].is_none()) else {
            tracing::warn!("worlds: Tavern {key} leaves out a hireling: its {role} places are full");
            continue;
        };
        places[place] = Some(by_hand(world, h, place, &key, seed));
    }
    for e in kept {
        if e.place < PLACES.len() && places[e.place].is_none() && fits(world, e) {
            places[e.place] = Some(Entry {
                by_hand: false,
                ..e.clone()
            });
        }
    }
    for place in 0..PLACES.len() {
        if places[place].is_none() {
            let taken: Vec<Entry> = places.iter().flatten().cloned().collect();
            places[place] = made(world, place, &taken, &mut rng(seed, &key, place));
        }
    }
    places.into_iter().flatten().collect()
}

/// The role of class `class`'s specialization `spec` in World `world`, or None where it hasn't
/// that class or specialization, or it has no role a roster has.
fn role_of(world: &World, class: &str, spec: &str) -> Option<&'static str> {
    let c = world.class(class)?;
    let role = &c.specializations.iter().find(|s| s.id == spec)?.role;
    [TANK, HEALER, DAMAGE].into_iter().find(|r| r == role)
}

/// Whether hireling `e`, kept from before, is one World `world` can still have in its place: its
/// specialization there with its place's role, and its origin offered and allowed its class.
pub fn fits(world: &World, e: &Entry) -> bool {
    role_of(world, &e.class, &e.specialization) == Some(e.role())
        && origins_for(world, &e.class).contains(&e.origin.as_str())
}

/// The origins World `world` offers that can be class `class`, in its order.
fn origins_for<'a>(world: &'a World, class: &str) -> Vec<&'a str> {
    world
        .origins
        .iter()
        .filter(|o| world.all_origins.contains_key(&o.origin) && world.allows(&o.origin, class))
        .map(|o| o.origin.as_str())
        .collect()
}

/// Hireling `h`, written by hand, in place `place`, what it doesn't say made for it.
fn by_hand(world: &World, h: &Hireling, place: usize, key: &str, seed: u64) -> Entry {
    let mut rng = rng(seed, key, place);
    let origin = match h.origin.as_str() {
        "" => pick_least(&origins_for(world, &h.class), &[], &mut rng).unwrap_or_default(),
        own => own.to_string(),
    };
    let mut look = look_of(world, &origin, &mut rng);
    for (k, v) in &h.look {
        look.insert(k.clone(), v.clone());
    }
    let name = match h.name.as_str() {
        "" => name_of(world, &origin, &look, &[], &mut rng),
        own => own.to_string(),
    };
    Entry {
        place,
        name,
        origin,
        class: h.class.clone(),
        specialization: h.specialization.clone(),
        look,
        by_hand: true,
    }
}

/// A hireling made for place `place`, beside the hirelings `taken` already in the roster: the
/// specialization of its role that fewest of them have, then of the class fewest have, and an
/// origin that can be its class, the one fewest have. None where the World has no specialization
/// of its role that an origin it offers can be.
fn made(world: &World, place: usize, taken: &[Entry], rng: &mut fastrand::Rng) -> Option<Entry> {
    let role = PLACES[place];
    let count = |f: &dyn Fn(&Entry) -> bool| taken.iter().filter(|e| f(e)).count();
    let mut specs: Vec<(usize, usize, &str, &str)> = Vec::new();
    for c in &world.classes {
        if origins_for(world, &c.id).is_empty() {
            continue;
        }
        let of_class = count(&|e| e.class == c.id);
        for s in c.specializations.iter().filter(|s| s.role == role) {
            let of_spec = count(&|e| e.class == c.id && e.specialization == s.id);
            specs.push((of_spec, of_class, c.id.as_str(), s.id.as_str()));
        }
    }
    let least = specs.iter().map(|s| (s.0, s.1)).min()?;
    let fewest: Vec<_> = specs.iter().filter(|s| (s.0, s.1) == least).collect();
    let (_, _, class, spec) = fewest[rng.usize(..fewest.len())];
    let had: Vec<&str> = taken.iter().map(|e| e.origin.as_str()).collect();
    let origin = pick_least(&origins_for(world, class), &had, rng)?;
    let look = look_of(world, &origin, rng);
    let names: Vec<&str> = taken.iter().map(|e| e.name.as_str()).collect();
    let name = name_of(world, &origin, &look, &names, rng);
    Some(Entry {
        place,
        name,
        origin,
        class: class.to_string(),
        specialization: spec.to_string(),
        look,
        by_hand: false,
    })
}

/// One of `from` that fewest of `had` are, picked at random among those.
fn pick_least(from: &[&str], had: &[&str], rng: &mut fastrand::Rng) -> Option<String> {
    let count = |o: &str| had.iter().filter(|h| **h == o).count();
    let least = from.iter().map(|o| count(o)).min()?;
    let fewest: Vec<&&str> = from.iter().filter(|o| count(o) == least).collect();
    Some(fewest[rng.usize(..fewest.len())].to_string())
}

/// A look made for a person of origin `origin`: at random inside its body's rules, for a person,
/// and its own look as it is for any other body.
fn look_of(world: &World, origin: &str, rng: &mut fastrand::Rng) -> Map<String, Value> {
    match world.all_origins.get(origin) {
        Some(o) if o.body == "humanoid" => BodyBase::of(&o.look).random(rng),
        _ => Map::new(),
    }
}

/// A whole name for a person of origin `origin` with look `look`: a given name for the way it
/// leans, and a family name where the origin has any, unlike those of `names` where it can be.
fn name_of(
    world: &World,
    origin: &str,
    look: &Map<String, Value>,
    names: &[&str],
    rng: &mut fastrand::Rng,
) -> String {
    let list = world.names.of(origin);
    let lean = match look.get("bodyType").and_then(Value::as_str) {
        Some("female") => Lean::Feminine,
        Some("male") => Lean::Masculine,
        _ => Lean::Neither,
    };
    let given = list.given(lean);
    let mut name = String::new();
    if given.is_empty() {
        return name;
    }
    for _ in 0..NAME_TRIES {
        name = given[rng.usize(..given.len())].to_string();
        if !list.family.is_empty() {
            name = format!("{name} {}", list.family[rng.usize(..list.family.len())]);
        }
        if !names.contains(&name.as_str()) {
            break;
        }
    }
    name
}

/// The dice for place `place` of the Tavern known by `key`, from the Game's seed `seed`: the same
/// each time for the same three.
fn rng(seed: u64, key: &str, place: usize) -> fastrand::Rng {
    // FNV-1a, which stays the same from build to build, as std's hashers needn't.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ seed;
    for b in key.bytes().chain(place.to_le_bytes()) {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    fastrand::Rng::with_seed(h)
}

/// Each Tavern in World `world`, by its key (`tavern_key`).
pub fn taverns(world: &World) -> BTreeMap<String, &Placed> {
    world
        .placed
        .iter()
        .filter(|p| p.hirelings.is_some() && !p.npc.is_empty())
        .map(|p| (tavern_key(p), p))
        .collect()
}

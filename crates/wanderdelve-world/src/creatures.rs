//! A world's creatures, kinds of NPC and the mobs placed by hand on its continents, as the Go
//! server reads them (worlds/creatures.go, abilities.go and stock.go): creatures/<id>.json and the
//! stock ones the game ships, which a world changes with creatures/stock/<name>.json; npcs/<id>.json;
//! each continent's spawns.json; and what each creature casts with, its kit.

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};
use wanderdelve_rules::combat::{Ability, Class, Distance, Resource, Status};

use crate::classes::STOCK_PREFIX;
use crate::files::Files;
use crate::kits::{AbilityPick, Kits, from_kit, kit_ability};
use crate::shipped::STOCK_CREATURE_FILES;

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
    /// The stealth status it spawns with and takes up again as it resets, if any.
    pub stealthed: String,
    /// The only levels it's put up at, or None for any.
    pub levels: Option<Levels>,
    pub attack: Attack,
    pub speed: f64,
    pub abilities: Vec<AbilityPick>,
    pub resource: Option<Resource>,
    pub on_death: String,
    /// What it drops, or None for the default.
    pub loot: Option<Loot>,
    pub tactics: Tactics,
    /// What it casts with, from its abilities and the world's statuses, or None with none.
    #[serde(skip)]
    pub kit: Option<Arc<Class>>,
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
    /// An innkeeper's rest area, in the continent's regions.json.
    pub rest_area: String,
    /// That area's corners, [x, z] in continent feet, or none.
    #[serde(skip)]
    pub rest: Vec<[f64; 2]>,
    #[serde(skip)]
    pub continent: String,
    pub at: Spot,
    pub yaw: f64,
    pub levels: Levels,
    /// Seconds after it dies.
    pub respawn: f64,
    /// How far it strays from where it spawned, or None for the default.
    pub wander: Option<f64>,
    /// A way it walks at peace, in place of wandering.
    pub patrol: Option<Patrol>,
    /// The group it aggroes with on its continent, or "" for none: engaging one engages the others
    /// within PACK_FT of it.
    pub pack: String,
    /// What killing it does to its killers' standing, in place of its kind's, when it's not None.
    pub reputation: Option<Vec<StandingChange>>,
    /// Its faction, in place of its kind's.
    pub faction: String,
    /// How many players it's built to be fought by, and whether it grows for a bigger group that
    /// fights it; 0 and None take its zone's.
    pub group_size: i64,
    pub scales_to_group: Option<bool>,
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

    /// The lowest and highest level a placed mob of creature c is put up at: its own levels, kept
    /// to those the creature can be, or the nearest of them.
    pub fn levels_of(&self, c: Option<&Creature>) -> (i64, i64) {
        let [mut lo, mut hi] = self.levels.0;
        if let Some(Levels([clo, chi])) = c.and_then(|c| c.levels) {
            (lo, hi) = (lo.max(clo).min(chi), hi.min(chi).max(clo));
        }
        (lo, hi)
    }
}

/// Whether a creature id is a stock one's.
pub fn is_stock_creature(id: &str) -> bool {
    id.starts_with(STOCK_PREFIX)
}

/// Whether a stock creature's name in its id, and so its file's name, is one it can be: lowercase
/// letters and digits, with single dashes between.
fn stock_name_ok(name: &str) -> bool {
    !name.is_empty()
        && name.split('-').all(|part| {
            !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

/// Each stock creature, as read from its file, and its file field by field for a world's change
/// to go over, in order of file name. The game ships these files, so one it can't read panics.
static STOCK_CREATURES: LazyLock<Vec<(Creature, Map<String, Value>)>> = LazyLock::new(|| {
    STOCK_CREATURE_FILES
        .iter()
        .map(|(name, raw)| {
            let c: Creature = serde_json::from_str(raw).unwrap_or_else(|e| panic!("stock/{name}.json: {e}"));
            let fields: Map<String, Value> =
                serde_json::from_str(raw).unwrap_or_else(|e| panic!("stock/{name}.json: {e}"));
            if c.id != format!("{STOCK_PREFIX}{name}") || !stock_name_ok(name) {
                panic!("stock/{name}.json: its id is {}, not {STOCK_PREFIX}{name}", c.id);
            }
            (c, fields)
        })
        .collect()
});

/// How many creatures the game ships.
pub fn stock_creature_count() -> usize {
    STOCK_CREATURES.len()
}

/// A stock creature's file, field by field, by id.
fn stock_fields(id: &str) -> Option<&'static Map<String, Value>> {
    STOCK_CREATURES.iter().find(|(c, _)| c.id == id).map(|(_, f)| f)
}

/// The stock creature with that id as the world changes it, from its file at path: the change's
/// fields over the stock creature's, a null taking one away. The change's id has to be the stock
/// creature's.
fn changed_stock(files: &Files, path: &str, id: &str) -> Result<Creature, String> {
    let change: Map<String, Value> = files
        .json(path)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("worlds: no {path}"))?;
    if change.get("id").and_then(Value::as_str) != Some(id) {
        return Err(format!("its id has to be {id}"));
    }
    let mut fields = stock_fields(id).cloned().unwrap_or_default();
    for (key, value) in change {
        if value.is_null() {
            fields.remove(&key);
        } else {
            fields.insert(key, value);
        }
    }
    serde_json::from_value(Value::Object(fields)).map_err(|e| e.to_string())
}

/// The JSON files right in a folder of the world, in order of path.
fn json_files(files: &Files, dir: &str) -> Vec<String> {
    files
        .list(dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.ends_with(".json"))
        .collect()
}

/// The world's creatures, from creatures/<id>.json, and the stock ones, as the world changes them
/// with creatures/stock/<name>.json, in order of id, leaving out any it can't read. A world's
/// creature can't have a stock creature's id. A change it can't read, or to a stock creature there
/// isn't, is left out.
pub(crate) fn read_creatures(files: &Files) -> Vec<Creature> {
    let mut out = Vec::new();
    for path in json_files(files, "creatures") {
        match files.json::<Creature>(&path) {
            Ok(Some(c)) if !c.id.is_empty() => {
                if is_stock_creature(&c.id) {
                    tracing::warn!("worlds: skipping {path}: its id, {}, is a stock creature's", c.id);
                    continue;
                }
                out.push(c);
            }
            Ok(_) => tracing::warn!("worlds: skipping a creature: {path}: it has no id"),
            Err(e) => tracing::warn!("worlds: skipping a creature: {path}: {e}"),
        }
    }
    for (stock, _) in STOCK_CREATURES.iter() {
        let mut c = stock.clone(); // each world works out its own copy's kit
        let name = stock.id.strip_prefix(STOCK_PREFIX).unwrap_or(&stock.id);
        let path = format!("creatures/stock/{name}.json");
        if files.read(&path).ok().flatten().is_some() {
            match changed_stock(files, &path, &stock.id) {
                Ok(changed) => c = changed,
                Err(e) => tracing::warn!("worlds: skipping the change to {}: {path}: {e}", stock.id),
            }
        }
        out.push(c);
    }
    for path in json_files(files, "creatures/stock") {
        let name = path
            .strip_prefix("creatures/stock/")
            .and_then(|f| f.strip_suffix(".json"))
            .unwrap_or("");
        if stock_fields(&format!("{STOCK_PREFIX}{name}")).is_none() {
            tracing::warn!("worlds: skipping {path}: there's no stock creature {STOCK_PREFIX}{name}");
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

/// The world's kinds of NPC, from npcs/<id>.json, in order of id, leaving out any it can't read.
/// Each is friendly unless it says it's neutral: an NPC is never hostile.
pub(crate) fn read_npcs(files: &Files) -> Vec<Creature> {
    let mut out = Vec::new();
    for path in json_files(files, "npcs") {
        let mut c = match files.json::<Creature>(&path) {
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
    out
}

/// Every <dir>/<id>.json read into a T, in order of path, leaving out any it can't read or with
/// no id (abilities.go's readGameData).
pub(crate) fn read_game_data<T: serde::de::DeserializeOwned>(
    files: &Files,
    dir: &str,
    id: fn(&T) -> &str,
) -> Vec<T> {
    let mut out = Vec::new();
    for path in json_files(files, dir) {
        match files.json::<T>(&path) {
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
pub(crate) fn class_jsons(files: &Files) -> Vec<serde_json::Value> {
    let by_id = |dir: &str| -> Vec<(String, serde_json::Value)> {
        json_files(files, dir)
            .into_iter()
            .filter_map(|p| files.json::<serde_json::Value>(&p).ok().flatten())
            .filter_map(|v| Some((v["id"].as_str().filter(|id| !id.is_empty())?.to_string(), v)))
            .collect()
    };
    let abilities: BTreeMap<String, serde_json::Value> = by_id("abilities").into_iter().collect();
    let statuses: Vec<serde_json::Value> = by_id("statuses").into_iter().map(|(_, v)| v).collect();
    let kits = crate::kits::read_kits(files);
    let kit_statuses = crate::kits::kit_status_jsons(files);
    let mut out = Vec::new();
    for c in read_creatures(files).into_iter().chain(read_npcs(files)) {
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
    for pick in &c.abilities {
        add(&mut kit, &mut used, pick);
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

/// The creatures and NPCs placed by hand in each continent's spawns.json. A spawns file that's
/// missing places none. Those it can't read, or whose creature or kind of NPC the world hasn't
/// got, are left out and logged.
pub(crate) fn read_placed_mobs(
    files: &Files,
    continents: &[String],
    creatures: &dyn Fn(&str) -> bool,
    npcs: &dyn Fn(&str) -> bool,
) -> Vec<Placed> {
    #[derive(Deserialize)]
    struct Spawns {
        #[serde(default)]
        placed: Vec<Value>,
    }
    let mut out = Vec::new();
    for continent in continents {
        let path = format!("places/continents/{continent}/spawns.json");
        let spawns = match files.json::<Spawns>(&path) {
            Ok(Some(s)) => s,
            Ok(None) => continue,
            Err(e) => {
                tracing::warn!("worlds: skipping {path}: {e}");
                continue;
            }
        };
        for (i, raw) in spawns.placed.into_iter().enumerate() {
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
            p.continent = continent.clone();
            p.levels.0 = [p.levels.0[0].max(1), p.levels.0[1].max(1)];
            out.push(p);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
        let kit = kit_of(&mut c, &abilities, &[], &crate::kits::STOCK_KITS).unwrap();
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
    fn a_creature_picks_from_any_kit() {
        let mut c = Creature {
            id: "wolf0001".into(),
            creature_type: "beast".into(),
            abilities: picks(&["beast/rend", "giant/stomp", "undead/drain", "beast/nothing"]),
            on_death: "beast/hide".into(),
            ..Creature::default()
        };
        let kit = kit_of(&mut c, &[], &[], &crate::kits::STOCK_KITS).unwrap();
        assert_eq!(kit.abilities.len(), 4);
        for id in ["giant/stomp", "undead/drain", "beast/hide"] {
            assert!(kit.ability(id).is_some(), "{id}");
        }
        assert!(kit.status("beast/bleeding").is_some() && kit.status("undead/disease").is_some());
        assert!(
            kit.status("humanoid/sneak").is_none(),
            "it has the statuses of a kit it doesn't pick from"
        );
    }

    #[test]
    fn a_stealthed_creature_gets_its_statuses_kit() {
        let mut c = Creature {
            id: "gobl0001".into(),
            creature_type: "humanoid".into(),
            stealthed: "beast/prowl".into(),
            ..Creature::default()
        };
        let kit = kit_of(&mut c, &[], &[], &crate::kits::STOCK_KITS).unwrap();
        assert!(kit.status("beast/prowl").is_some());
    }

    #[test]
    fn stock_creatures_are_good() {
        for (c, _) in STOCK_CREATURES.iter() {
            let name = c.id.strip_prefix(STOCK_PREFIX).unwrap();
            assert!(stock_name_ok(name), "{name}");
            for id in [&c.on_death, &c.stealthed] {
                assert!(id.is_empty() || from_kit(id), "{}: {id} isn't from a kit", c.id);
            }
            for p in &c.abilities {
                kit_ability(&crate::kits::STOCK_KITS, p).unwrap_or_else(|e| panic!("{}: {e}", c.id));
            }
            assert!(
                c.loot.as_ref().is_none_or(|l| l.items.is_empty()),
                "{} drops written items, which a world may not have",
                c.id
            );
        }
        assert!(stock_name_ok("kobold-skulker") && !stock_name_ok("a--b") && !stock_name_ok("Wolf"));
    }
}

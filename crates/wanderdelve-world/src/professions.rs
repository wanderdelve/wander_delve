//! A world's professions (worlds/professions.go, professionfiles.go): what characters gather and
//! make. The game ships some, and a world has those its world.json lists: "stock" for one as the
//! game ships it, or a file. A file for a stock profession's id is the world's change to it, and
//! any other is a profession of the world's own. A profession's items become an item collection
//! with its id, and its drops are added to what mobs drop.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use wanderdelve_rules::items::{Item, ItemUsed, STOCK_COLLECTION, StandingNeed};

use crate::Creature;
use crate::files::Files;
use crate::items::collection_id;
use crate::loot::{DropFrom, ProfessionDrop};
use crate::shipped::STOCK_PROFESSION_FILES;

/// What world.json says for a stock profession the world has as it is.
pub const STOCK_PROFESSION: &str = "stock";

/// A profession as its file has it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Profession {
    pub id: String,
    pub name: String,
    /// primary or secondary
    pub kind: String,
    pub icon: String,
    pub description: String,
    pub ranks: Vec<Rank>,
    /// Professions the world has to have for it, by id.
    pub needs: Vec<String>,
    pub gathers: Option<Gathers>,
    pub nodes: Vec<Node>,
    pub corpses: Vec<Corpse>,
    pub catches: Vec<Catch>,
    /// Moved into the world's items as it's read.
    pub items: Vec<Option<Item>>,
    pub drops: Vec<ProfessionDrop>,
    pub recipes: Vec<Recipe>,
}

/// A step of a profession a trainer teaches: up to `max` skill, from a character level, for a cost.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Rank {
    pub name: String,
    pub max: i64,
    pub level: i64,
    pub cost: i64,
    /// A standing with a faction its trainers teach it only from.
    pub requires_standing: Option<StandingNeed>,
}

/// Where a gathering profession finds its materials: node, corpse or water, and an item it
/// needs in the bags to.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Gathers {
    pub from: String,
    pub tool: String,
}

/// A kind of thing in the world to gather from, such as a vein of ore.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Node {
    pub id: String,
    pub name: String,
    pub level: i64,
    /// 5 x level when left out.
    pub skill: i64,
    /// needs_skill + 100 when left out.
    pub gray: i64,
    pub object: String,
    /// Biomes and kinds of place it grows in, for placing it.
    pub themes: Vec<String>,
    pub loot: Vec<Gathered>,
}

impl Node {
    /// The skill gathering from it takes.
    pub fn needs_skill(&self) -> i64 {
        if self.skill > 0 {
            self.skill
        } else {
            5 * self.level
        }
    }

    /// The skill where gathering from it stops giving skill.
    pub fn grays_at(&self) -> i64 {
        if self.gray > 0 {
            self.gray
        } else {
            self.needs_skill() + 100
        }
    }
}

/// Some of an item a node, body or breakdown gives: `count`'s range of it, 1 when left out,
/// `chance` of the time, always when left out.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Gathered {
    pub item: String,
    pub count: Option<[i64; 2]>,
    pub chance: f64,
}

/// Something a profession that gathers from water catches: `count` of `item`, from the waters,
/// biome tags and zone levels it lists, each any when left out, or only from the pool node `pool`
/// names. A catch picks one of those that fit by weight, 1 when left out.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Catch {
    pub id: String,
    pub item: String,
    pub count: Option<[i64; 2]>,
    pub weight: f64,
    pub waters: Vec<String>,
    pub biomes: Vec<String>,
    pub levels: Option<[i64; 2]>,
    pub pool: String,
}

impl Catch {
    /// Whether it comes from water of a type, in a biome with these tags, in a zone of a level,
    /// from a pool node by id or "" for open water.
    pub fn fits(&self, water: &str, biome_tags: &[String], level: i64, pool: &str) -> bool {
        self.pool == pool
            && (self.waters.is_empty() || self.waters.iter().any(|w| w == water))
            && (self.biomes.is_empty() || self.biomes.iter().any(|t| biome_tags.contains(t)))
            && in_levels(self.levels, level)
    }

    /// How likely it is among those that fit.
    pub fn weight_of(&self) -> f64 {
        if self.weight > 0.0 { self.weight } else { 1.0 }
    }
}

/// The skill fishing in a zone of a level takes: 5 times the level less 25, at least 1.
pub fn water_skill(level: i64) -> i64 {
    (5 * level - 25).max(1)
}

/// What a profession that gathers from corpses gets from the bodies of skinnable creatures: those
/// `from` picks, every skinnable one when it's none, at `levels`, or any level.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Corpse {
    pub id: String,
    pub from: Option<DropFrom>,
    pub levels: Option<[i64; 2]>,
    pub loot: Vec<Gathered>,
}

/// The skill gathering from a creature's body takes, and where it stops giving skill, 100 over
/// that. Any skill does for a creature up to level 10, 10 times its level less 100 up to 20, and
/// 5 times its level after, up to 300.
pub fn corpse_skill(level: i64) -> (i64, i64) {
    let needs = if level <= 10 {
        1
    } else if level <= 20 {
        10 * level - 100
    } else {
        (5 * level).min(300)
    };
    (needs, needs + 100)
}

pub(crate) fn in_levels(levels: Option<[i64; 2]>, level: i64) -> bool {
    levels.is_none_or(|l| level >= l[0] && level <= l[1])
}

/// Something a profession makes: an item, or materials from breaking gear down.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Recipe {
    pub id: String,
    pub name: String,
    pub learn: i64,
    pub gray: i64,
    /// Trainers teach it for this; without, only recipe items and quests do.
    pub cost: Option<i64>,
    /// A standing with a faction its trainers teach it only from.
    pub requires_standing: Option<StandingNeed>,
    pub reagents: Vec<ItemUsed>,
    pub tool: String,
    /// A tag an object within STATION_FT has to have.
    pub station: String,
    pub time: f64,
    pub makes: Option<ItemUsed>,
    pub breaks_down: Vec<Breakdown>,
    /// Professions the world has to have, every one, and mustn't have, any.
    pub needs: Vec<String>,
    pub without: Vec<String>,
    /// It's there only when nothing else in the world gives what it makes.
    pub if_needed: bool,
    /// It's there only when some recipe there uses what it makes.
    pub only_if_used: bool,
    /// Making it costs a moment of inspiration from its profession's pool.
    pub inspiration: bool,
}

/// What an item of one of `qualities`, at an item level in `levels`, breaks down into.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Breakdown {
    /// Breaking it down needs this much, 1 by default.
    pub skill: i64,
    pub qualities: Vec<String>,
    pub levels: [i64; 2],
    pub loot: Vec<Gathered>,
}

/// A world's change to a stock profession: entries to add, each replacing the profession's own
/// with its id, and the ids of drops and recipes to take away.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Change {
    id: String,
    items: Vec<Option<Item>>,
    nodes: Vec<Node>,
    corpses: Vec<Corpse>,
    catches: Vec<Catch>,
    drops: Vec<ProfessionDrop>,
    recipes: Vec<Recipe>,
    remove: Removed,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Removed {
    nodes: Vec<String>,
    corpses: Vec<String>,
    catches: Vec<String>,
    drops: Vec<String>,
    recipes: Vec<String>,
}

/// A fresh copy of the stock profession with that id.
pub fn stock_profession(id: &str) -> Option<Profession> {
    let (_, text) = STOCK_PROFESSION_FILES.iter().find(|(name, _)| *name == id)?;
    Some(serde_json::from_str(text).unwrap_or_else(|e| panic!("professions/{id}.json: {e}")))
}

/// The professions world.json lists, by id, leaving out those it can't read and those that need
/// one the world hasn't got (readProfessions).
pub(crate) fn read_professions(
    files: &Files,
    listed: &BTreeMap<String, String>,
) -> BTreeMap<String, Profession> {
    let mut out = BTreeMap::new();
    for (id, path) in listed {
        match read_profession(files, id, path) {
            Ok(p) => {
                out.insert(id.clone(), p);
            }
            Err(e) => tracing::warn!("worlds: skipping profession {id}: {e}"),
        }
    }
    with_needs(out)
}

fn read_profession(files: &Files, id: &str, path: &str) -> Result<Profession, String> {
    if !collection_id(id) || id == STOCK_COLLECTION {
        return Err("it can't be called that".into());
    }
    let stock = stock_profession(id);
    if path == STOCK_PROFESSION {
        return stock.ok_or_else(|| format!("the game has no profession {id}"));
    }
    let read = |path: &str| -> Result<serde_json::Value, String> {
        files
            .json::<serde_json::Value>(path)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("there's no {path}"))
    };
    if let Some(mut stock) = stock {
        let change: Change = serde_json::from_value(read(path)?).map_err(|e| format!("{path}: {e}"))?;
        if change.id != id {
            return Err(format!("{path}: its id has to be {id}"));
        }
        stock.change(change);
        return Ok(stock);
    }
    let p: Profession = serde_json::from_value(read(path)?).map_err(|e| format!("{path}: {e}"))?;
    if p.id != id {
        return Err(format!("{path}: its id has to be {id}"));
    }
    Ok(p)
}

/// Professions without those that need one it doesn't have, as long as any are left out, since
/// one can need another that's left out; then each keeps the recipes its world fits.
fn with_needs(mut professions: BTreeMap<String, Profession>) -> BTreeMap<String, Profession> {
    loop {
        let missing = professions
            .iter()
            .find(|(_, p)| p.needs.iter().any(|n| !professions.contains_key(n)))
            .map(|(id, _)| id.clone());
        let Some(id) = missing else { break };
        tracing::warn!("worlds: skipping profession {id}: it needs one the world doesn't have");
        professions.remove(&id);
    }
    let have: BTreeSet<String> = professions.keys().cloned().collect();
    for p in professions.values_mut() {
        p.keep_recipes_for(&have);
    }
    professions
}

impl Profession {
    /// What it gets from a creature's body at a level: the first of its corpses that fits, or
    /// none when none does or the creature isn't skinnable.
    pub fn corpse_of(&self, c: &Creature, level: i64) -> Option<&Corpse> {
        if !c.skinnable {
            return None;
        }
        self.corpses
            .iter()
            .find(|k| k.from.as_ref().is_none_or(|f| f.picks(c)) && in_levels(k.levels, level))
    }

    /// Where a rank is, by its name.
    pub fn rank_at(&self, name: &str) -> Option<usize> {
        self.ranks.iter().position(|r| r.name == name)
    }

    /// Whether it gathers from `from`: node, corpse or water.
    pub fn gathers_from(&self, from: &str) -> bool {
        self.gathers.as_ref().is_some_and(|g| g.from == from)
    }

    /// Leaves out the recipes whose needs and without the world's professions don't fit, and with
    /// them the items that teach them and those items' drops (keepRecipesFor).
    fn keep_recipes_for(&mut self, have: &BTreeSet<String>) {
        let mut gone = BTreeSet::new();
        self.recipes.retain(|r| {
            let fits =
                r.needs.iter().all(|n| have.contains(n)) && !r.without.iter().any(|n| have.contains(n));
            if !fits {
                gone.insert(format!("{}/{}", self.id, r.id));
            }
            fits
        });
        if gone.is_empty() {
            return;
        }
        let mut teachers = BTreeSet::new();
        let id = self.id.clone();
        self.items.retain(|it| match it {
            Some(it) if gone.contains(&it.teaches) => {
                teachers.insert(it.id.clone());
                teachers.insert(format!("{id}/{}", it.id));
                false
            }
            _ => true,
        });
        self.drops
            .retain(|d| d.item.is_empty() || !teachers.contains(&d.item));
    }

    /// Lays a world's change over a stock profession.
    fn change(&mut self, c: Change) {
        put_by_id(&mut self.items, c.items, |it| {
            it.as_ref().map_or("", |it| it.id.as_str())
        });
        self.nodes.retain(|n| !c.remove.nodes.contains(&n.id));
        put_by_id(&mut self.nodes, c.nodes, |n| &n.id);
        self.corpses.retain(|k| !c.remove.corpses.contains(&k.id));
        put_by_id(&mut self.corpses, c.corpses, |k| &k.id);
        self.catches.retain(|k| !c.remove.catches.contains(&k.id));
        put_by_id(&mut self.catches, c.catches, |k| &k.id);
        self.drops.retain(|d| !c.remove.drops.contains(&d.id));
        put_by_id(&mut self.drops, c.drops, |d| &d.id);
        self.recipes.retain(|r| !c.remove.recipes.contains(&r.id));
        put_by_id(&mut self.recipes, c.recipes, |r| &r.id);
    }
}

/// Puts each of added in list, in place of the entry with its id or after the rest.
fn put_by_id<T>(list: &mut Vec<T>, added: Vec<T>, id: fn(&T) -> &str) {
    for a in added {
        match list.iter().position(|e| id(e) == id(&a)) {
            Some(i) => list[i] = a,
            None => list.push(a),
        }
    }
}

/// Each profession's items, as item collections by the profession's id, taken out of the
/// professions (professionItems).
pub(crate) fn profession_items(
    professions: &mut BTreeMap<String, Profession>,
) -> BTreeMap<String, Vec<Item>> {
    professions
        .iter_mut()
        .map(|(id, p)| {
            let items = std::mem::take(&mut p.items)
                .into_iter()
                .flatten()
                .filter(|it| collection_id(&it.id))
                .collect();
            (id.clone(), items)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_stock_professions_and_the_worlds_changes() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("world.json"), "{}").unwrap();
        std::fs::write(
            dir.path().join("tailoring.json"),
            r#"{"id": "tailoring", "drops": [{"id": "cloth", "from": {"type": "beast"}, "item": "x", "chance": 1}],
                "remove": {"drops": ["pattern-hedgewitch-robe"]}}"#,
        )
        .unwrap();
        let files = Files::open(dir.path()).unwrap();
        let listed: BTreeMap<String, String> = [
            ("tailoring", "tailoring.json"),
            ("cooking", "stock"),
            ("nope", "stock"),
        ]
        .into_iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
        let mut ps = read_professions(&files, &listed);
        assert_eq!(
            ps.keys().collect::<Vec<_>>(),
            vec!["tailoring"],
            "cooking needs fishing"
        );
        let t = &ps["tailoring"];
        let cloth = t.drops.iter().find(|d| d.id == "cloth").unwrap();
        assert_eq!(
            cloth.from.r#type, "beast",
            "the world's drop replaces the stock one"
        );
        assert!(!t.drops.iter().any(|d| d.id == "pattern-hedgewitch-robe"));
        let items = profession_items(&mut ps);
        assert!(!items["tailoring"].is_empty());
        assert!(ps["tailoring"].items.is_empty());
    }
}

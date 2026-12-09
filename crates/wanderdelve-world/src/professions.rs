//! A world's professions, as far as loot needs them (worlds/professionfiles.go): the stock ones as
//! the game ships them, with the world's changes put over them, and its own from their files. A
//! profession's items become an item collection with its id, and its drops are added to what mobs
//! drop. Nodes, catches, corpses and crafting come with professions.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use wanderdelve_rules::items::{Item, STOCK_COLLECTION};

use crate::files::Files;
use crate::items::collection_id;
use crate::loot::ProfessionDrop;
use crate::shipped::STOCK_PROFESSION_FILES;

/// What world.json says for a stock profession the world has as it is.
pub const STOCK_PROFESSION: &str = "stock";

/// A profession, as far as loot reads it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Profession {
    pub id: String,
    /// Professions the world has to have for it, by id.
    pub needs: Vec<String>,
    pub items: Vec<Option<Item>>,
    pub drops: Vec<ProfessionDrop>,
    pub recipes: Vec<Recipe>,
}

/// A recipe, as far as which are in the world goes.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Recipe {
    pub id: String,
    /// Professions the world has to have, every one, and mustn't have, any.
    pub needs: Vec<String>,
    pub without: Vec<String>,
}

/// A world's change to a stock profession: entries to add, each replacing the profession's own
/// with its id, and the ids of drops and recipes to take away.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Change {
    id: String,
    items: Vec<Option<Item>>,
    drops: Vec<ProfessionDrop>,
    recipes: Vec<Recipe>,
    remove: Removed,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Removed {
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

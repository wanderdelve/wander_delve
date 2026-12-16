//! Keeping only the recipes the world has the makings of (worlds/recipesources.go). A recipe stays
//! when everything it uses, its reagents and its tool, comes from somewhere in the world: a vendor,
//! a creature's loot or a profession's drop, a node, a body, a catch, a quest's reward, or another
//! recipe that stays. One that says `ifNeeded` stays only when nothing else gives what it makes,
//! and one that says `onlyIfUsed` only when some recipe that stays uses what it makes. A recipe
//! left out takes the items that teach it, and their drops, with it.

use std::collections::{BTreeMap, BTreeSet};

use wanderdelve_rules::items::Library;

use crate::creatures::{Creature, Placed};
use crate::gathering::Gathering;
use crate::loot::ProfessionDrop;
use crate::professions::{Profession, Recipe};
use crate::quests::Quests;
use crate::zones::{Zone, zone_at};

type Key = (String, String);

/// What the world gives besides recipes, for the recipes to use.
pub(crate) struct Givers<'a> {
    pub placed: &'a [Placed],
    pub creature: &'a dyn Fn(&str) -> Option<&'a Creature>,
    pub drops: &'a BTreeMap<String, Vec<ProfessionDrop>>,
    pub gathering: &'a BTreeMap<String, Gathering>,
    pub zones: &'a BTreeMap<String, Vec<Zone>>,
    pub quests: &'a Quests,
}

/// Leaves out the recipes the world hasn't the makings of, and the items that teach them. Gives
/// those left out, by profession.
pub(crate) fn keep_recipes_with_sources(
    professions: &mut BTreeMap<String, Profession>,
    library: &mut Library,
    drops: &mut BTreeMap<String, Vec<ProfessionDrop>>,
    givers: &Givers,
) -> BTreeMap<String, Vec<Recipe>> {
    let given = given_outside_recipes(professions, library, givers);
    let all: BTreeMap<Key, &Recipe> = professions
        .iter()
        .flat_map(|(id, p)| p.recipes.iter().map(move |r| ((id.clone(), r.id.clone()), r)))
        .collect();
    let kept = kept_recipes(&all, &given, library);
    let mut left_out = BTreeMap::new();
    for (id, p) in professions.iter_mut() {
        let mut gone = BTreeSet::new();
        let mut told = Vec::new();
        let mut out = Vec::new();
        p.recipes.retain(|r| {
            if kept.contains(&(id.clone(), r.id.clone())) {
                return true;
            }
            if !r.if_needed {
                told.push(r.id.clone());
            }
            gone.insert(format!("{id}/{}", r.id));
            out.push(r.clone());
            false
        });
        if gone.is_empty() {
            continue;
        }
        left_out.insert(id.clone(), out);
        if !told.is_empty() {
            let more = if told.len() > 5 {
                format!(" and {} more", told.len() - 5)
            } else {
                String::new()
            };
            told.truncate(5);
            tracing::info!(
                "worlds: leaving out {id}'s recipes that nothing in the world gives everything for, or that make what nothing uses: {}{more}",
                told.join(", ")
            );
        }
        let teachers: BTreeSet<String> = library
            .items
            .iter()
            .filter(|(_, it)| gone.contains(&it.teaches))
            .map(|(k, _)| k.clone())
            .collect();
        library.items.retain(|k, _| !teachers.contains(k));
        if let Some(d) = drops.get_mut(id) {
            d.retain(|d| d.item.is_empty() || !teachers.contains(&d.item));
        }
    }
    left_out
}

/// The recipes that stay, of all of them by profession and id, given what the world gives
/// besides recipes (KeptRecipes).
fn kept_recipes(all: &BTreeMap<Key, &Recipe>, given: &BTreeSet<String>, library: &Library) -> BTreeSet<Key> {
    let sources = |within: &BTreeSet<Key>| -> BTreeSet<String> {
        let mut out = given.clone();
        for k in within {
            out.extend(recipe_gives(all[k]));
        }
        loop {
            let made: Vec<String> = out
                .iter()
                .filter_map(|id| library.items.get(id)?.makes.as_ref())
                .map(|m| m.item.clone())
                .filter(|m| !m.is_empty() && !out.contains(m))
                .collect();
            if made.is_empty() {
                return out;
            }
            out.extend(made);
        }
    };
    let settle = |mut within: BTreeSet<Key>| -> BTreeSet<Key> {
        loop {
            let have = sources(&within);
            let mut used = BTreeSet::new();
            for k in &within {
                used.extend(all[k].reagents.iter().map(|r| r.item.clone()));
                used.insert(all[k].tool.clone());
            }
            let out: Vec<Key> = within
                .iter()
                .filter(|k| {
                    let r = all[*k];
                    !uses_given(r, &have)
                        || (r.only_if_used && r.makes.as_ref().is_some_and(|m| !used.contains(&m.item)))
                })
                .cloned()
                .collect();
            if out.is_empty() {
                return within;
            }
            for k in out {
                within.remove(&k);
            }
        }
    };
    let mut within: BTreeSet<Key> = all
        .iter()
        .filter(|(_, r)| !r.if_needed)
        .map(|(k, _)| k.clone())
        .collect();
    let first = settle(within.clone());
    let have = sources(&first);
    let mut added = false;
    for (k, r) in all {
        if r.if_needed && r.makes.as_ref().is_some_and(|m| !have.contains(&m.item)) && uses_given(r, &have) {
            within.insert(k.clone());
            added = true;
        }
    }
    if added { settle(within) } else { first }
}

fn uses_given(r: &Recipe, have: &BTreeSet<String>) -> bool {
    r.reagents.iter().all(|u| have.contains(&u.item)) && (r.tool.is_empty() || have.contains(&r.tool))
}

fn recipe_gives(r: &Recipe) -> Vec<String> {
    let mut out: Vec<String> = r
        .makes
        .iter()
        .filter(|m| !m.item.is_empty())
        .map(|m| m.item.clone())
        .collect();
    out.extend(
        r.breaks_down
            .iter()
            .flat_map(|b| b.loot.iter().map(|l| l.item.clone())),
    );
    out
}

/// The items the world gives besides by recipes.
fn given_outside_recipes(
    professions: &BTreeMap<String, Profession>,
    library: &Library,
    g: &Givers,
) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let live: Vec<&ProfessionDrop> = g
        .drops
        .values()
        .flatten()
        .filter(|d| seen.insert(d.id.clone()))
        .collect();
    for m in g.placed {
        if let Some(v) = &m.vendor {
            out.extend(v.sells.iter().cloned());
        }
        let Some(c) = (g.creature)(&m.creature) else {
            continue;
        };
        if let Some(l) = &c.loot {
            out.extend(l.items.iter().map(|i| i.item.clone()));
        }
        let (lo, hi) = m.levels_of(Some(c));
        for level in lo..=hi {
            for d in &live {
                if d.fits(c, level) {
                    let id = d.item_at(level, library);
                    if !id.is_empty() {
                        out.insert(id);
                    }
                }
            }
            for p in professions.values() {
                if let Some(k) = p.corpse_of(c, level) {
                    out.extend(k.loot.iter().map(|l| l.item.clone()));
                }
            }
        }
    }
    for (continent, gathering) in g.gathering {
        let zones = g.zones.get(continent).map(Vec::as_slice).unwrap_or_default();
        for pt in &gathering.points {
            let Some(p) = professions.get(&pt.profession) else {
                continue;
            };
            let levels = zone_at(zones, pt.at[0], pt.at[1]).and_then(|z| z.levels);
            for n in p.nodes_for(pt, levels) {
                out.extend(n.loot.iter().map(|l| l.item.clone()));
            }
        }
    }
    for p in professions.values() {
        out.extend(p.catches.iter().map(|c| c.item.clone()));
    }
    for q in g.quests.by_id.values() {
        out.extend(q.rewards.given().into_iter().map(|i| i.item));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use wanderdelve_rules::items::ItemUsed;

    fn recipe(id: &str, uses: &[&str], makes: &str) -> Recipe {
        Recipe {
            id: id.into(),
            reagents: uses
                .iter()
                .map(|u| ItemUsed {
                    item: u.to_string(),
                    count: 1,
                })
                .collect(),
            makes: Some(ItemUsed {
                item: makes.into(),
                count: 1,
            }),
            ..Recipe::default()
        }
    }

    fn kept(recipes: Vec<Recipe>, given: &[&str]) -> Vec<String> {
        let all: BTreeMap<Key, &Recipe> = recipes
            .iter()
            .map(|r| (("p".to_string(), r.id.clone()), r))
            .collect();
        let given = given.iter().map(|s| s.to_string()).collect();
        kept_recipes(&all, &given, &Library::default())
            .into_iter()
            .map(|(_, r)| r)
            .collect()
    }

    /// The cases the client's recipeSources.test.js checks too.
    #[test]
    fn keeps_the_recipes_the_shared_cases_keep() {
        #[derive(serde::Deserialize)]
        struct Case {
            name: String,
            #[serde(default)]
            given: Vec<String>,
            #[serde(default)]
            items: Vec<wanderdelve_rules::items::Item>,
            recipes: Vec<CaseRecipe>,
            kept: Vec<String>,
        }
        #[derive(serde::Deserialize)]
        struct CaseRecipe {
            profession: String,
            #[serde(flatten)]
            recipe: Recipe,
        }
        #[derive(serde::Deserialize)]
        struct Cases {
            cases: Vec<Case>,
        }
        let text = include_str!("../testdata/recipe-sources.json");
        let data: Cases = serde_json::from_str(text).unwrap();
        for c in data.cases {
            let all: BTreeMap<Key, &Recipe> = c
                .recipes
                .iter()
                .map(|r| ((r.profession.clone(), r.recipe.id.clone()), &r.recipe))
                .collect();
            let mut library = Library::default();
            for it in c.items {
                library.items.insert(it.id.clone(), it);
            }
            let given = c.given.into_iter().collect();
            let got: Vec<String> = kept_recipes(&all, &given, &library)
                .into_iter()
                .map(|(p, r)| format!("{p}/{r}"))
                .collect();
            assert_eq!(got, c.kept, "{}", c.name);
        }
    }

    #[test]
    fn a_recipe_stays_when_the_world_gives_what_it_uses() {
        let bar = recipe("bar", &["ore"], "bar");
        let sword = recipe("sword", &["bar"], "sword");
        let staff = recipe("staff", &["wood"], "staff");
        assert_eq!(kept(vec![bar, sword, staff], &["ore"]), ["bar", "sword"]);
    }

    #[test]
    fn if_needed_and_only_if_used_recipes_stay_only_as_they_say() {
        let mut spare = recipe("spare", &["ore"], "bar");
        spare.if_needed = true;
        let bar = recipe("bar", &["ore"], "bar");
        assert_eq!(
            kept(vec![spare.clone(), bar.clone()], &["ore"]),
            ["bar"],
            "bar's given"
        );
        assert_eq!(
            kept(vec![spare.clone()], &["ore"]),
            ["spare"],
            "nothing else makes bars"
        );
        let mut dust = recipe("dust", &["ore"], "dust");
        dust.only_if_used = true;
        assert!(kept(vec![dust.clone()], &["ore"]).is_empty());
        let paint = recipe("paint", &["dust"], "paint");
        assert_eq!(kept(vec![dust, paint], &["ore"]), ["dust", "paint"]);
    }
}

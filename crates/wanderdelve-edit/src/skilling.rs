//! Whether each profession can level through a zone, after the old editor's
//! `professions/zoneSkill.js`: for each skill from what a character has coming in, 5 times the
//! zone's lowest level, to what it has leaving, 5 times its highest, how easy a point of skill is
//! there. Skill comes only from:
//!
//! - nodes: the zone's gathering points that can spawn a node you can gather at that skill, each
//!   shared among the kinds it can spawn, counted by its chance to give skill
//! - bodies: skinnable creatures placed in the zone at levels you can skin, counted the same way
//! - catches: whether the zone has water something can bite in, and how much gets away
//! - recipes: those that help (`RecipeReport::counts`), counted by their chance to give skill
//!
//! Each is green, yellow or red by how much there is, and a skill is the best of its sources.

use std::collections::BTreeSet;

use serde::Serialize;
use wanderdelve_combat::crafting::skill_up_chance;
use wanderdelve_combat::fishing::LAND_MARGIN_SKILL;
use wanderdelve_combat::gathering::{GATHER_ORANGE, gather_skill_chance};
use wanderdelve_ground::{CELL_FT, WATER_TYPES};
use wanderdelve_source::records::Texts;
use wanderdelve_world::World;
use wanderdelve_world::professions::{Profession, corpse_skill, water_skill};

use crate::Editing;
use crate::outlines::inside;
use crate::ready::Found;
use crate::recipe_sources::{Ingredient, RecipeReport, Tier, recipe_report};
use crate::review::levels_text;
use crate::zones::Zone;

/// The most skill there is.
const MOST_SKILL: i64 = 300;
/// The highest level mobs are suggested at.
const MOST_LEVEL: i64 = 60;

/// How easily a skill rises.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Ease {
    Green,
    Yellow,
    Red,
}

/// What a profession gets skill from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum From {
    Nodes,
    Bodies,
    Catches,
    Recipes,
}

impl From {
    /// The least amount that's green, and yellow.
    fn ease(self, amount: f64) -> Ease {
        let (green, yellow) = match self {
            From::Nodes | From::Bodies => (12.0, 4.0),
            From::Catches => (1.0, 0.01),
            From::Recipes => (2.0, 0.75),
        };
        match amount {
            a if a >= green => Ease::Green,
            a if a >= yellow => Ease::Yellow,
            _ => Ease::Red,
        }
    }
}

/// How much one source gives at a skill.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Amount {
    pub from: From,
    pub amount: f64,
    pub ease: Ease,
}

/// A skill, and how easily it rises there.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SkillCell {
    pub skill: i64,
    pub ease: Ease,
    pub by: Vec<Amount>,
}

/// A profession through the zone.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SkillRow {
    pub profession: String,
    pub name: String,
    pub cells: Vec<SkillCell>,
}

/// How each of the World's professions levels through a zone.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Skilling {
    pub zone: String,
    /// The skills it calls for, the lowest and highest.
    pub skills: [i64; 2],
    pub rows: Vec<SkillRow>,
    /// Each stretch of skill a profession can't rise through, with what to add.
    pub problems: Vec<Found>,
}

/// What of a zone the professions gather from.
struct Here<'a> {
    world: &'a World,
    zone: &'a Zone,
    continent: &'a str,
    levels: [i64; 2],
    waters: BTreeSet<&'static str>,
    /// The tags of the biomes it has, or None when they aren't known.
    biomes: Option<Vec<String>>,
}

impl Here<'_> {
    /// How much each of `p`'s sources gives at each skill, as a function of the skill.
    fn counters<'b>(&'b self, p: &'b Profession, recipes: &'b [RecipeReport]) -> Vec<Counter<'b>> {
        let mut out: Vec<Counter<'b>> = Vec::new();
        if p.gathers_from("node") {
            out.push((From::Nodes, weighed(self.nodes(p))));
        }
        if p.gathers_from("corpse") {
            out.push((From::Bodies, weighed(self.bodies(p))));
        }
        if p.gathers_from("water") {
            let need = water_skill(self.levels[0]);
            let bites = self.bites(p);
            let kept = move |skill: i64| {
                let short = (need - skill).max(0) as f64 / LAND_MARGIN_SKILL as f64;
                if bites { (1.0 - short).max(0.0) } else { 0.0 }
            };
            out.push((From::Catches, Box::new(kept)));
        }
        let has = !p.recipes.is_empty() || self.world.left_out.contains_key(&p.id);
        if has {
            let counted: Vec<_> = recipes
                .iter()
                .filter(|r| r.profession == p.id && r.counts())
                .collect();
            let chance = move |skill| counted.iter().map(|r| craft_chance(p, r, skill)).sum();
            out.push((From::Recipes, Box::new(chance)));
        }
        out
    }

    /// Each kind of node the zone's points spawn: the skill it takes, where it stops giving any,
    /// and its share of its point.
    fn nodes(&self, p: &Profession) -> Vec<(i64, i64, f64)> {
        let points = self
            .world
            .gathering
            .get(self.continent)
            .map_or(&[][..], |g| &g.points);
        let mut out = Vec::new();
        for pt in points
            .iter()
            .filter(|pt| pt.profession == p.id && inside(&self.zone.points, pt.at))
        {
            let kinds = p.nodes_for(pt, Some(self.levels));
            let share = 1.0 / kinds.len().max(1) as f64;
            out.extend(kinds.iter().map(|n| (n.needs_skill(), n.grays_at(), share)));
        }
        out
    }

    /// The same of each skinnable body placed in it, one placed across levels shared among them.
    fn bodies(&self, p: &Profession) -> Vec<(i64, i64, f64)> {
        let mut out = Vec::new();
        for m in self.world.placed.iter().filter(|m| m.continent == self.continent) {
            let Some(c) = self.world.creature(&m.creature).filter(|c| c.skinnable) else {
                continue;
            };
            if !inside(&self.zone.points, [m.at.0[0], m.at.0[2]]) {
                continue;
            }
            let (lo, hi) = m.levels_of(Some(c));
            for level in lo..=hi {
                if p.corpse_of(c, level).is_some_and(|k| !k.loot.is_empty()) {
                    let (need, gray) = corpse_skill(level);
                    out.push((need, gray, 1.0 / (hi - lo + 1) as f64));
                }
            }
        }
        out
    }

    /// Whether anything bites in its water.
    fn bites(&self, p: &Profession) -> bool {
        self.waters.iter().any(|water| {
            p.catches.iter().any(|c| match &self.biomes {
                Some(tags) => c.fits(water, tags, self.levels[0], ""),
                // Biomes that aren't known might be any.
                None => c.fits(water, &c.biomes, self.levels[0], ""),
            })
        })
    }
}

type Counter<'a> = (From, Box<dyn Fn(i64) -> f64 + 'a>);

/// What gathering things that each take a skill, stop giving any at another and are some share of
/// one is worth at a skill.
fn weighed<'a>(things: Vec<(i64, i64, f64)>) -> Box<dyn Fn(i64) -> f64 + 'a> {
    Box::new(move |skill| {
        things
            .iter()
            .filter(|(need, _, _)| skill >= *need)
            .map(|&(need, gray, share)| share * gather_skill_chance(need, gray, skill))
            .sum()
    })
}

/// The chance making recipe `r` of `p` raises `skill`, 0 when it can't be made at it.
fn craft_chance(p: &Profession, r: &RecipeReport, skill: i64) -> f64 {
    let recipe = p.recipes.iter().find(|x| x.id == r.recipe);
    match recipe {
        Some(recipe) if skill >= r.learn => skill_up_chance(recipe, skill),
        _ => 0.0,
    }
}

/// The skills a zone of `levels` calls for.
fn skills_of([low, high]: [i64; 2]) -> [i64; 2] {
    let from = (5 * low).clamp(1, MOST_SKILL);
    [from, (5 * high).clamp(from, MOST_SKILL)]
}

fn table(here: &Here, recipes: &[RecipeReport]) -> Skilling {
    let [from, to] = skills_of(here.levels);
    let (mut rows, mut problems) = (Vec::new(), Vec::new());
    for (id, p) in &here.world.professions {
        let counters = here.counters(p, recipes);
        let cells: Vec<SkillCell> = (from..=to)
            .map(|skill| {
                let by: Vec<Amount> = counters
                    .iter()
                    .map(|(from, count)| {
                        let amount = count(skill);
                        Amount {
                            from: *from,
                            amount,
                            ease: from.ease(amount),
                        }
                    })
                    .collect();
                SkillCell {
                    skill,
                    ease: by.iter().map(|a| a.ease).min().unwrap_or(Ease::Red),
                    by,
                }
            })
            .collect();
        let row = SkillRow {
            profession: id.clone(),
            name: if p.name.is_empty() {
                id.clone()
            } else {
                p.name.clone()
            },
            cells,
        };
        problems.extend(stuck(&row, p, here.levels, recipes));
        rows.push(row);
    }
    Skilling {
        zone: here.zone.id.clone(),
        skills: [from, to],
        rows,
        problems,
    }
}

/// Each stretch of skill `row`'s profession can't rise through, with what to add at its start.
fn stuck(row: &SkillRow, p: &Profession, levels: [i64; 2], recipes: &[RecipeReport]) -> Vec<Found> {
    row.cells
        .chunk_by(|a, b| (a.ease == Ease::Red) == (b.ease == Ease::Red))
        .filter(|run| run[0].ease == Ease::Red)
        .map(|run| {
            let (first, last) = (&run[0], run[run.len() - 1].skill);
            Found {
                kind: "profession",
                id: row.profession.clone(),
                name: row.name.clone(),
                why: "stuck".into(),
                say: if first.skill == last {
                    format!("it can't level at skill {last}")
                } else {
                    format!("it can't level from skill {} to {last}", first.skill)
                },
                fixes: what_to_add(&row.name, first, p, levels, recipes),
                ..Found::default()
            }
        })
        .collect()
}

/// What to add for a profession at a skill that isn't green, a line or more for each source.
fn what_to_add(
    name: &str,
    cell: &SkillCell,
    p: &Profession,
    levels: [i64; 2],
    recipes: &[RecipeReport],
) -> Vec<String> {
    let skill = cell.skill;
    let near = |need: i64| need <= skill && need > skill - GATHER_ORANGE;
    let mut out = Vec::new();
    if cell.by.is_empty() {
        out.push(format!(
            "nothing gives {name} skill: give it something to gather or recipes"
        ));
    }
    for by in cell.by.iter().filter(|a| a.ease != Ease::Green) {
        match by.from {
            From::Nodes => {
                let kinds: Vec<&str> = p
                    .nodes
                    .iter()
                    .filter(|n| near(n.needs_skill()))
                    .map(|n| if n.name.is_empty() { &n.id } else { &n.name }.as_str())
                    .collect();
                out.push(match kinds.is_empty() {
                    true => {
                        format!("{name} has no node to gather near skill {skill}: add one to the profession")
                    }
                    false => format!("add {name} points that spawn {}", either(&kinds)),
                });
            }
            From::Bodies => {
                let fit: Vec<i64> = (1..=MOST_LEVEL).filter(|&l| near(corpse_skill(l).0)).collect();
                out.push(match (fit.first(), fit.last()) {
                    (Some(&a), Some(&b)) => format!("add skinnable mobs, {}", levels_text([a, b])),
                    _ => format!("add skinnable mobs you can skin at skill {skill}"),
                });
            }
            From::Catches if by.amount > 0.0 => out.push(format!(
                "some catches get away under skill {}",
                water_skill(levels[0])
            )),
            From::Catches => {
                out.push("add water with something to catch: the sea, a lake, a pond or a river".into());
            }
            From::Recipes => out.extend(recipe_advice(name, p, skill, recipes)),
        }
    }
    out
}

/// "a, b or c".
fn either(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => one.to_string(),
        [most @ .., last] => format!("{} or {last}", most.join(", ")),
    }
}

/// What's wrong with the recipes near a skill that don't count, or what to add where they all do.
fn recipe_advice(name: &str, p: &Profession, skill: i64, recipes: &[RecipeReport]) -> Vec<String> {
    let own = || recipes.iter().filter(|r| r.profession == p.id);
    let near: Vec<&RecipeReport> = own()
        .filter(|r| r.learn <= skill && skill < r.gray && !r.counts())
        .collect();
    if near.is_empty() {
        return gap_advice(name, p, skill, &own().collect::<Vec<_>>());
    }
    let say = |r: &RecipeReport| {
        let why = if !r.works {
            match (&r.left, r.missing.is_empty()) {
                (_, false) => r.missing.join("; "),
                (Some(left), _) => left.clone(),
                _ => "play leaves it out".into(),
            }
        } else if !r.learnable {
            "nothing teaches it".into()
        } else {
            let hard = r.ingredients.iter().filter(|i| i.tier >= Some(Tier::Rare));
            hard.map(|i| ingredient_advice(i, r.level))
                .collect::<Vec<_>>()
                .join("; ")
        };
        format!("{}: {why}", r.name)
    };
    near.into_iter().take(4).map(say).collect()
}

/// What to do where too few recipes give skill: those that still do and how often, the one learned
/// next, and what to add or change.
fn gap_advice(name: &str, p: &Profession, skill: i64, own: &[&RecipeReport]) -> Vec<String> {
    let mut out: Vec<String> = own
        .iter()
        .filter(|r| r.learn <= skill && skill < r.gray)
        .map(|r| {
            let chance = craft_chance(p, r, skill) * 100.0;
            format!(
                "{} gives skill here only {chance:.0}% of the time, and none from {}",
                r.name, r.gray
            )
        })
        .collect();
    let after = own.iter().filter(|r| r.learn > skill).min_by_key(|r| r.learn);
    let mut add = format!(
        "add a {name} recipe learned at skill {} to {skill}",
        (skill - 20).max(1)
    );
    if let Some(r) = after {
        out.push(format!(
            "{}, the next recipe, isn't learned till {}",
            r.name, r.learn
        ));
        add.push_str(&format!(", or have {} learned at {skill} or under", r.name));
    }
    out.push(add);
    out
}

/// What's wrong with an ingredient that's rare or not there near `level`, and where it comes from
/// now.
fn ingredient_advice(i: &Ingredient, level: usize) -> String {
    let how = match i.tier {
        Some(Tier::NoneNear) => format!("nothing near level {level} gives {}", i.name),
        _ => format!("{} is rare near level {level}", i.name),
    };
    let from: Vec<String> = i
        .sources
        .iter()
        .filter(|s| s.works)
        .take(3)
        .map(|s| match s.levels {
            Some(levels) => format!("{}, {}", s.text, levels_text(levels.map(|l| l as i64))),
            None => s.text.clone(),
        })
        .collect();
    format!("{how}: it comes from {}", from.join(", "))
}

impl Editing {
    /// The package as the game reads it, as it's saved but for the open Land's records, which are
    /// as they stand. One of Lands alone, with no World record, has the professions of the packages
    /// it needs, and only what its own Lands give: a World it's played in may give more.
    pub fn world_as_edited(&self) -> Result<World, String> {
        let set = self
            .surface
            .as_ref()
            .and_then(|s| s.set.clone())
            .ok_or("the packages haven't been read")?;
        let source = wanderdelve_world::source::Source::package(std::sync::Arc::new(set), self.slug())
            .map_err(|e| e.to_string())?
            .with_land(&self.land, Texts::from(&self.package.lands[&self.land].records))
            .alone();
        World::read(source).map_err(|e| e.to_string())
    }

    /// How each of the World's professions levels through zone `id`, with the World as it's edited
    /// (`world_as_edited`). It reads the whole World, so it isn't for every frame.
    pub fn skilling(&self, id: &str) -> Result<Skilling, String> {
        let world = self.world_as_edited()?;
        self.skilling_in(&world, id)
    }

    /// The same, in a World read already.
    pub fn skilling_in(&self, world: &World, id: &str) -> Result<Skilling, String> {
        let zone = self.zone(id)?;
        let levels = self
            .zone_levels(&zone)
            .ok_or_else(|| format!("zone {id} has no levels"))?;
        let (waters, biomes) = self.waters_and_biomes(&zone);
        let here = Here {
            world,
            zone: &zone,
            continent: &self.land,
            levels,
            waters,
            biomes,
        };
        Ok(table(&here, &recipe_report(world)))
    }

    /// The kinds of water in a zone, and the tags of its biomes, or None when they haven't been
    /// read, by its 64 ft squares.
    fn waters_and_biomes(&self, zone: &Zone) -> (BTreeSet<&'static str>, Option<Vec<String>>) {
        let tags = self.biome_tags();
        let (mut waters, mut codes) = (BTreeSet::new(), BTreeSet::new());
        let side = 8;
        let size = side as f64 * CELL_FT;
        let over = |d: usize| {
            let all = zone.points.iter().map(|p| (p[d] / size).floor() as i64);
            all.clone().min().unwrap_or(0)..=all.max().unwrap_or(-1)
        };
        self.terrain.read(|g| {
            for (sx, sz) in over(0).flat_map(|sx| over(1).map(move |sz| (sx, sz))) {
                let middle = [sx, sz].map(|s| (s as f64 + 0.5) * size);
                if !inside(&zone.points, middle) {
                    continue;
                }
                if let Some(code) = g.terrain(sx * side + side / 2, sz * side + side / 2) {
                    codes.insert(code / 16);
                }
                if let Some(w) = g.water(sx, sz).filter(|w| w.kind > 0 && w.wet != 0) {
                    waters.extend(WATER_TYPES.get(usize::from(w.kind) - 1).copied());
                }
            }
        });
        let biomes = (!tags.is_empty()).then(|| {
            let here = codes.into_iter().filter_map(|c| tags.get(usize::from(c)));
            here.flatten().cloned().collect()
        });
        (waters, biomes)
    }
}

#[cfg(test)]
#[path = "skilling_tests.rs"]
mod tests;

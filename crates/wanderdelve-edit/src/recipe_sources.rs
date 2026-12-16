//! Where each recipe's ingredients come from in a World, and how easily near the recipe's level,
//! after the old editor's `professions/recipeSources.js`.
//!
//! A recipe's level is the skill it's learned at over 5. Creatures placed within `NEAR` levels of
//! it, and gathering points in zones within `NEAR` of it, count toward how common an ingredient
//! is. A drop counts by what one kill of each such creature would give, its chance times its
//! count; a node by the points that can spawn it, each shared among the kinds it can spawn. What's
//! sold, made, caught or a quest's reward is always to be had, and isn't counted.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use wanderdelve_world::World;
use wanderdelve_world::professions::{Gathered, Recipe};
use wanderdelve_world::zones::zone_at;

/// How many levels either side of a recipe's count.
pub const NEAR: usize = 5;
const MOST_LEVEL: usize = 100;
/// The least an ingredient's counted as common and uncommon at, by kills and by points.
const KILLS: [f64; 2] = [2.0, 0.25];
const POINTS: [f64; 2] = [12.0, 4.0];

/// How easily something's come by near a level, best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tier {
    Common,
    Uncommon,
    Rare,
    NoneNear,
}

/// Somewhere an ingredient comes from.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ItemSource {
    /// loot, vendor, recipe, breakdown, node, corpse, catch, drop, opens or reward.
    pub kind: &'static str,
    /// Where, in words.
    pub text: String,
    /// Whether the World really gives it there.
    pub works: bool,
    /// For what's counted: how much there is near the recipe's level, how easily that is, and the
    /// lowest and highest levels it comes at anywhere.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub near: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tier: Option<Tier>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub levels: Option<[usize; 2]>,
}

/// Something a recipe uses.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Ingredient {
    pub item: String,
    pub name: String,
    pub count: i64,
    /// It's a tool it's made with, not used up.
    pub tool: bool,
    pub works: bool,
    /// How easily it's come by, or None where it's always to be had or never.
    pub tier: Option<Tier>,
    /// Why nothing gives it.
    pub missing: Option<String>,
    pub sources: Vec<ItemSource>,
}

/// A recipe, whether the World plays with it, and what it uses.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RecipeReport {
    pub profession: String,
    pub recipe: String,
    pub name: String,
    pub learn: i64,
    pub gray: i64,
    pub level: usize,
    pub works: bool,
    /// Whether it can be learned: from the start, a trainer or an item that teaches it. The items
    /// that teach a recipe play leaves out go with it.
    pub learnable: bool,
    /// What's missing, and why.
    pub missing: Vec<String>,
    /// Why play leaves it out though it has all it uses.
    pub left: Option<String>,
    pub ingredients: Vec<Ingredient>,
}

impl RecipeReport {
    /// Whether it helps a profession level: play has it, you can learn it, and nothing it uses is
    /// rare or missing near its level.
    pub fn counts(&self) -> bool {
        let easy = |i: &Ingredient| i.works && i.tier.is_none_or(|t| t < Tier::Rare);
        self.works && self.learnable && self.ingredients.iter().all(easy)
    }
}

/// How much comes at each level.
type ByLevel = Vec<f64>;

/// A source before it's read for a recipe's level.
struct Source {
    kind: &'static str,
    text: String,
    /// How much of the item it gives at each level, and whether that's by points, for what's
    /// counted.
    amounts: Option<(ByLevel, bool)>,
    /// Why it gives none.
    dead: String,
    works: bool,
}

#[derive(Default)]
struct Sources(BTreeMap<String, Vec<Source>>);

impl Sources {
    fn add(&mut self, item: &str, kind: &'static str, text: String, works: bool) {
        if item.is_empty() {
            return;
        }
        self.0.entry(item.to_string()).or_default().push(Source {
            kind,
            text,
            amounts: None,
            dead: String::new(),
            works,
        });
    }

    /// Adds what's counted: `amounts` of each item from one place.
    fn count(&mut self, amounts: BTreeMap<String, ByLevel>, kind: &'static str, text: &str, dead: &str) {
        for (item, by_level) in amounts.into_iter().filter(|(item, _)| !item.is_empty()) {
            self.0.entry(item).or_default().push(Source {
                kind,
                text: text.into(),
                works: by_level.iter().any(|&n| n > 0.0),
                amounts: Some((by_level, kind == "node")),
                dead: dead.into(),
            });
        }
    }
}

fn nothing() -> ByLevel {
    vec![0.0; MOST_LEVEL + 1]
}

fn clamped([a, b]: [i64; 2]) -> std::ops::RangeInclusive<usize> {
    let c = |v: i64| v.clamp(1, MOST_LEVEL as i64) as usize;
    c(a.min(b))..=c(a.max(b))
}

/// What a gather gives of an item on average.
fn expected(g: &Gathered) -> f64 {
    let chance = if g.chance > 0.0 { g.chance } else { 1.0 };
    chance * mean(g.count)
}

fn mean(count: Option<[i64; 2]>) -> f64 {
    count.map_or(1.0, |[a, b]| (a + b) as f64 / 2.0)
}

fn titled<'a>(name: &'a str, id: &'a str) -> &'a str {
    if name.is_empty() { id } else { name }
}

/// Every place each item comes from in `w`, by the item's full id.
fn sources(w: &World) -> Sources {
    let full = |id: &str| w.items.item(id).map_or(id, |it| it.id.as_str()).to_string();
    let item_name = |id: &str| {
        w.items
            .item(id)
            .map_or(id, |it| titled(&it.name, &it.id))
            .to_string()
    };
    let mut out = Sources::default();

    // How many of each creature are placed at each level, one placed across levels shared among
    // them.
    let mut placed: BTreeMap<&str, ByLevel> = BTreeMap::new();
    for m in &w.placed {
        for item in m.vendor.iter().flat_map(|v| &v.sells) {
            let who = match w.creature_of(m) {
                Some(c) if m.name.is_empty() => titled(&c.name, &m.id),
                _ => titled(&m.name, &m.id),
            };
            out.add(&full(item), "vendor", format!("sold by {who}"), true);
        }
        let Some(c) = w.creature(&m.creature) else {
            continue;
        };
        let (lo, hi) = m.levels_of(Some(c));
        let levels = clamped([lo, hi]);
        let share = 1.0 / levels.clone().count() as f64;
        let at = placed.entry(&c.id).or_insert_with(nothing);
        levels.for_each(|l| at[l] += share);
    }
    let standing = |id: &str| placed.get(id).map_or(&[][..], Vec::as_slice);
    /// Adds `amount` of `item` at `level`.
    fn give(to: &mut BTreeMap<String, ByLevel>, item: String, level: usize, amount: f64) {
        to.entry(item).or_insert_with(nothing)[level] += amount;
    }

    for c in &w.creatures {
        let mut amounts = BTreeMap::new();
        for i in c.loot.iter().flat_map(|l| &l.items) {
            let by_level = amounts.entry(full(&i.item)).or_insert_with(nothing);
            for (l, n) in standing(&c.id).iter().enumerate() {
                by_level[l] += n * i.chance;
            }
        }
        let name = titled(&c.name, &c.id);
        let dead = format!("{name} isn't placed");
        out.count(amounts, "loot", &format!("{name}'s loot"), &dead);
    }

    let mut seen = BTreeSet::new();
    for (id, p) in &w.professions {
        let of = titled(&p.name, id);
        let left = w.left_out.get(id).into_iter().flatten();
        for (r, works) in p
            .recipes
            .iter()
            .map(|r| (r, true))
            .chain(left.map(|r| (r, false)))
        {
            if let Some(m) = &r.makes {
                let name = if r.name.is_empty() {
                    item_name(&m.item)
                } else {
                    r.name.clone()
                };
                out.add(&full(&m.item), "recipe", format!("made by {of}: {name}"), works);
            }
            let broken: BTreeSet<String> = r
                .breaks_down
                .iter()
                .flat_map(|b| &b.loot)
                .map(|l| full(&l.item))
                .collect();
            for item in broken {
                out.add(
                    &item,
                    "breakdown",
                    format!("broken down from gear by {of}"),
                    works,
                );
            }
        }
        for c in &p.catches {
            out.add(&full(&c.item), "catch", format!("caught by {of}"), true);
        }

        // Each kind of node, by the points that can spawn it.
        let mut nodes: BTreeMap<&str, BTreeMap<String, ByLevel>> = BTreeMap::new();
        for n in &p.nodes {
            let amounts = nodes.entry(&n.id).or_default();
            for l in &n.loot {
                amounts.entry(full(&l.item)).or_insert_with(nothing);
            }
        }
        for (continent, g) in &w.gathering {
            let zones = w.zones.get(continent).map_or(&[][..], Vec::as_slice);
            for pt in g.points.iter().filter(|pt| pt.profession == *id) {
                let levels = zone_at(zones, pt.at[0], pt.at[1]).and_then(|z| z.levels);
                let kinds = p.nodes_for(pt, levels);
                for n in &kinds {
                    let span = clamped(levels.unwrap_or([n.level, n.level]));
                    let share = 1.0 / (kinds.len() * span.clone().count()) as f64;
                    let amounts = nodes.entry(&n.id).or_default();
                    for l in &n.loot {
                        span.clone()
                            .for_each(|at| give(amounts, full(&l.item), at, expected(l) * share));
                    }
                }
            }
        }
        for n in &p.nodes {
            let name = titled(&n.name, &n.id);
            let amounts = nodes.remove(n.id.as_str()).unwrap_or_default();
            let dead = format!("no points spawn {name}");
            out.count(amounts, "node", &format!("gathered from {name} ({of})"), &dead);
        }

        let mut bodies: BTreeMap<String, ByLevel> = p
            .corpses
            .iter()
            .flat_map(|c| &c.loot)
            .map(|l| (full(&l.item), nothing()))
            .collect();
        for c in &w.creatures {
            for (level, n) in standing(&c.id).iter().enumerate().filter(|(_, n)| **n > 0.0) {
                for l in p.corpse_of(c, level as i64).into_iter().flat_map(|k| &k.loot) {
                    give(&mut bodies, full(&l.item), level, n * expected(l));
                }
            }
        }
        let dead = "no placed skinnable creature gives it";
        out.count(bodies, "corpse", &format!("{of} from skinnable bodies"), dead);

        // Professions that share a drop each list it, and it rolls once.
        let drops = w.profession_drops.get(id).into_iter().flatten();
        for d in drops.filter(|d| seen.insert(d.id.clone())) {
            let mut amounts: BTreeMap<String, ByLevel> = std::iter::once(&d.item)
                .chain(&d.tiered)
                .filter(|i| !i.is_empty())
                .map(|i| (full(i), nothing()))
                .collect();
            for c in &w.creatures {
                for (level, n) in standing(&c.id).iter().enumerate().filter(|(_, n)| **n > 0.0) {
                    if d.fits(c, level as i64) {
                        let item = d.item_at(level as i64, &w.items);
                        give(&mut amounts, full(&item), level, n * d.chance * mean(d.count));
                    }
                }
            }
            let from = [
                (&d.from.r#type, format!("{} creatures", d.from.r#type)),
                (&d.from.family, d.from.family.clone()),
                (&d.from.creature, d.from.creature.clone()),
                (&d.from.tag, format!("creatures tagged {}", d.from.tag)),
            ];
            let from = from.into_iter().find(|(v, _)| !v.is_empty());
            let from = from.map_or_else(|| "creatures".into(), |(_, text)| text);
            let text = format!("dropped by {from} ({of})");
            out.count(amounts, "drop", &text, "no placed creature drops it");
        }
    }
    for q in w.quests.by_id.values() {
        let given: BTreeSet<String> = q.rewards.given().iter().map(|i| full(&i.item)).collect();
        for item in given {
            let name = titled(&q.name, &q.id);
            out.add(&item, "reward", format!("reward of the quest {name}"), true);
        }
    }
    // What opens into something gives it when it's to be had itself.
    let mut opens: Vec<(&str, String)> = w
        .items
        .items
        .iter()
        .filter_map(|(id, it)| Some((id.as_str(), full(&it.makes.as_ref()?.item))))
        .collect();
    opens.sort_unstable();
    for (id, makes) in &opens {
        out.add(makes, "opens", format!("from opening {}", item_name(id)), false);
    }
    loop {
        let comes = |id: &str, out: &Sources| out.0.get(id).is_some_and(|s| s.iter().any(|s| s.works));
        let next = opens.iter().find_map(|(id, makes)| {
            let text = format!("from opening {}", item_name(id));
            let k = out.0[makes]
                .iter()
                .position(|s| s.kind == "opens" && s.text == text && !s.works)?;
            comes(id, &out).then_some((makes, k))
        });
        let Some((makes, k)) = next else { break };
        out.0.get_mut(makes).expect("just found")[k].works = true;
    }
    out
}

/// The recipes of every profession of `w`, those play leaves out too, each with where what it uses
/// comes from.
pub fn recipe_report(w: &World) -> Vec<RecipeReport> {
    let from = sources(w);
    let teaches: BTreeSet<&str> = w.items.items.values().map(|it| it.teaches.as_str()).collect();
    let mut out = Vec::new();
    for (id, p) in &w.professions {
        let left = w.left_out.get(id).into_iter().flatten();
        let recipes = p
            .recipes
            .iter()
            .map(|r| (r, true))
            .chain(left.map(|r| (r, false)));
        for (r, works) in recipes {
            let taught = teaches.contains(format!("{id}/{}", r.id).as_str());
            out.push(report(w, &from, id, r, works, taught));
        }
    }
    out
}

fn report(w: &World, from: &Sources, id: &str, r: &Recipe, works: bool, taught: bool) -> RecipeReport {
    let learn = r.learn.max(1);
    let level = ((learn as f64 / 5.0).round() as usize).clamp(1, MOST_LEVEL);
    let mut ingredients: Vec<Ingredient> = r
        .reagents
        .iter()
        .map(|u| ingredient(w, from, &u.item, u.count.max(1), level, false))
        .collect();
    if !r.tool.is_empty() {
        ingredients.push(ingredient(w, from, &r.tool, 1, level, true));
    }
    let missing: Vec<String> = ingredients
        .iter()
        .filter_map(|i| Some(format!("{}: {}", i.name, i.missing.as_ref()?)))
        .collect();
    let made = r.makes.as_ref().and_then(|m| w.items.item(&m.item));
    let made = made.map_or("what it makes", |it| titled(&it.name, &it.id));
    let left = (!works && missing.is_empty()).then(|| {
        if r.if_needed {
            format!("only if needed, and something else gives {made}")
        } else if r.only_if_used {
            format!("nothing in the world uses {made}")
        } else {
            "what it uses comes only from recipes that are only if needed".into()
        }
    });
    RecipeReport {
        profession: id.to_string(),
        recipe: r.id.clone(),
        name: match (r.name.is_empty(), &r.makes) {
            (false, _) => r.name.clone(),
            (true, Some(_)) => made.to_string(),
            (true, None) => r.id.clone(),
        },
        learn,
        gray: r.gray,
        level,
        works,
        learnable: r.cost.is_some() || learn <= 1 || taught,
        missing,
        left,
        ingredients,
    }
}

fn ingredient(w: &World, from: &Sources, item: &str, count: i64, level: usize, tool: bool) -> Ingredient {
    let found = w.items.item(item);
    let id = found.map_or(item, |it| it.id.as_str());
    let all = from.0.get(id).map_or(&[][..], Vec::as_slice);
    let sources: Vec<ItemSource> = all.iter().map(|s| near_level(s, level)).collect();
    let works = sources.iter().any(|s| s.works);
    let working = || sources.iter().filter(|s| s.works);
    let always = working().any(|s| s.tier.is_none());
    Ingredient {
        item: id.to_string(),
        name: found.map_or(id, |it| titled(&it.name, &it.id)).to_string(),
        count,
        tool,
        works,
        tier: if always {
            None
        } else {
            working().filter_map(|s| s.tier).min()
        },
        missing: (!works).then(|| why_missing(all)),
        sources,
    }
}

/// Source `s` as a recipe of `level` finds it.
fn near_level(s: &Source, level: usize) -> ItemSource {
    let mut out = ItemSource {
        kind: s.kind,
        text: s.text.clone(),
        works: s.works,
        near: None,
        tier: None,
        levels: None,
    };
    if let Some((by_level, points)) = &s.amounts {
        let (low, high) = (level.saturating_sub(NEAR).max(1), (level + NEAR).min(MOST_LEVEL));
        let near: f64 = by_level[low..=high].iter().sum();
        let [common, uncommon] = if *points { POINTS } else { KILLS };
        out.near = Some(near);
        out.tier = Some(match near {
            n if n <= 0.0 => Tier::NoneNear,
            n if n >= common => Tier::Common,
            n if n >= uncommon => Tier::Uncommon,
            _ => Tier::Rare,
        });
        let first = by_level.iter().position(|&n| n > 0.0);
        let last = by_level.iter().rposition(|&n| n > 0.0);
        out.levels = first.zip(last).map(|(a, b)| [a, b]);
    }
    out
}

fn why_missing(all: &[Source]) -> String {
    let mut why: Vec<String> = Vec::new();
    for s in all {
        let say = match s.kind {
            "recipe" => format!("{} isn't there", s.text.trim_start_matches("made by ")),
            _ => s.dead.clone(),
        };
        if !say.is_empty() && !why.contains(&say) {
            why.push(say);
        }
    }
    match (all.is_empty(), why.is_empty()) {
        (true, _) => {
            "nothing gives it: no creature drops it, no points spawn a node of it, nobody sells it".into()
        }
        (_, true) => "nothing gives it".into(),
        _ => why.join("; "),
    }
}

#[cfg(test)]
#[path = "recipe_sources_tests.rs"]
pub(crate) mod tests;

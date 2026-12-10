//! Achievements (worlds/achievements.go and stockachievements.go): optional goals a character
//! works toward across play, outside any one quest. A world's own are in its achievements.json,
//! and the stock ones are filled in from what the world has, unless the file turns them off. Each
//! has one criterion: an event count, which counts only from when the achievement ships, or a
//! state check, which what a character already has can meet.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::World;
use crate::quests::QuestItem;
use crate::source::Source;

/// One achievement as play has it, its criterion resolved against the world.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Achievement {
    pub id: String,
    pub name: String,
    pub text: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub icon: String,
    pub category: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// What a character that's earned it can pick to be called, such as "the Ratcatcher".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// "account" for an aggregate met when the account's characters have earned its parts
    /// between them, which only the panel's account view shows and nothing grants.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub scope: String,
    /// Items that come by mail as it's earned.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<QuestItem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kill: Option<KillCount>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kill_each: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quests: Option<QuestCount>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gather: Option<ProfessionWork>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub craft: Option<ProfessionWork>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gather_each: Option<NodeSet>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coin: Option<Count>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<LevelReached>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explore: Option<PlaceRef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quests_done: Option<QuestSet>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skill: Option<SkillReached>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recipes: Option<ProfessionRef>,
    /// Makes it an aggregate, earned by earning each of these.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub achievements: Option<Vec<String>>,
    /// What a set needs, each once, worked out as the world's read.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub need: Vec<String>,
}

/// Kills of a creature, a classification or rare mobs, in a zone if it names one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KillCount {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub creature: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub classification: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub rare: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub zone: String,
    pub count: i64,
}

/// Quests handed in, in a zone if it names one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuestCount {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub zone: String,
    pub count: i64,
}

/// What's gathered or made, with a profession if it names one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfessionWork {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub profession: String,
    pub count: i64,
}

/// A profession's kinds of node, each to gather once.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NodeSet {
    pub profession: String,
    pub nodes: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Count {
    pub count: i64,
}

/// A level, as a class if it names one, and as an origin if it names one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LevelReached {
    pub level: i64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub class: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub origin: String,
}

/// A zone, by id, or a continent, by key.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaceRef {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub zone: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub continent: String,
}

/// Quests by id, or those of a zone or continent.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuestSet {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub quests: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub zone: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub continent: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SkillReached {
    pub profession: String,
    pub skill: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfessionRef {
    pub profession: String,
}

impl Achievement {
    /// The name of its criterion, as the file has it.
    pub fn kind(&self) -> &'static str {
        if self.kill.is_some() {
            "kill"
        } else if self.kill_each.is_some() {
            "killEach"
        } else if self.quests.is_some() {
            "quests"
        } else if self.gather.is_some() {
            "gather"
        } else if self.craft.is_some() {
            "craft"
        } else if self.gather_each.is_some() {
            "gatherEach"
        } else if self.coin.is_some() {
            "coin"
        } else if self.level.is_some() {
            "level"
        } else if self.explore.is_some() {
            "explore"
        } else if self.quests_done.is_some() {
            "questsDone"
        } else if self.skill.is_some() {
            "skill"
        } else if self.recipes.is_some() {
            "recipes"
        } else if self.achievements.is_some() {
            "achievements"
        } else {
            ""
        }
    }

    /// Whether it counts events, from when it ships, rather than checking state.
    pub fn counted(&self) -> bool {
        matches!(
            self.kind(),
            "kill" | "killEach" | "quests" | "gather" | "craft" | "gatherEach" | "coin"
        )
    }

    /// Whether it's met by the account's characters together, not one character.
    pub fn account_wide(&self) -> bool {
        self.scope == "account"
    }

    /// How much it takes: the count of a count, the size of a set, the level or the skill.
    pub fn goal(&self) -> i64 {
        let n = (self.kill.as_ref().map(|k| k.count))
            .or(self.quests.as_ref().map(|q| q.count))
            .or(self.gather.as_ref().or(self.craft.as_ref()).map(|w| w.count))
            .or(self.coin.as_ref().map(|c| c.count))
            .or(self.level.as_ref().map(|l| l.level))
            .or(self.skill.as_ref().map(|s| s.skill));
        if let Some(n) = n {
            return n;
        }
        self.need.len() as i64
    }
}

/// A world's achievements, in the order the panel lists them, and its version: a hash of them
/// all, which changes whenever any of them does.
#[derive(Debug, Clone, Default)]
pub struct Achievements {
    /// Who the letters with achievements' items come from.
    pub mail_from: String,
    pub list: Vec<Achievement>,
    pub by_id: BTreeMap<String, usize>,
    pub by_kind: BTreeMap<String, Vec<usize>>,
    pub version: String,
}

impl Achievements {
    pub fn get(&self, id: &str) -> Option<&Achievement> {
        self.by_id.get(id).map(|&i| &self.list[i])
    }

    /// The achievements completed by one kind of thing, as `kind` names it.
    pub fn of_kind(&self, kind: &str) -> impl Iterator<Item = &Achievement> {
        self.by_kind
            .get(kind)
            .into_iter()
            .flatten()
            .map(|&i| &self.list[i])
    }
}

/// Who achievements' items come from when achievements.json doesn't say.
pub const DEFAULT_MAIL_FROM: &str = "The Chronicler";

/// achievements.json as it's written.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct AchievementsFile {
    mail_from: String,
    off: Vec<String>,
    achievements: Vec<Achievement>,
}

/// Whether a list of what's turned off covers a stock achievement: its id, a template it's made
/// from, such as stock/coin for stock/coin/10000, or stock/*, every one.
pub fn stock_off(off: &[String], id: &str) -> bool {
    off.iter().any(|o| {
        let o = o.trim_end_matches('*').trim_end_matches('/');
        o == "stock" || id == o || id.starts_with(&format!("{o}/"))
    })
}

/// Reads the world's achievements.json, if it has one, and the stock achievements it doesn't
/// turn off, and works out what each covers. One that can't be read, or with an id that's taken
/// or isn't whole, is left out and logged.
pub(crate) fn read_achievements(w: &World, source: &Source) -> Achievements {
    let found = source
        .records("world")
        .into_iter()
        .find(|(id, _)| id == "achievements");
    let file: AchievementsFile = match found.map(|(_, v)| serde_json::from_value(v)).transpose() {
        Ok(f) => f.unwrap_or_default(),
        Err(e) => {
            tracing::warn!("skipping achievements.json: {e}");
            AchievementsFile::default()
        }
    };
    let mut list: Vec<Achievement> = stock_achievements(&stock_facts(w))
        .into_iter()
        .filter(|a| !stock_off(&file.off, &a.id))
        .collect();
    for a in file.achievements {
        if a.id.is_empty() || a.name.is_empty() || a.id.starts_with("stock/") || a.kind().is_empty() {
            tracing::warn!("skipping an achievement that isn't whole");
            continue;
        }
        list.push(a);
    }
    let mut out = resolve_achievements(w, list);
    if !file.mail_from.is_empty() {
        out.mail_from = file.mail_from;
    }
    out
}

/// Works out what each achievement's set needs, and the version, leaving out those with a taken
/// id.
pub fn resolve_achievements(w: &World, list: Vec<Achievement>) -> Achievements {
    let mut out = Achievements {
        mail_from: DEFAULT_MAIL_FROM.into(),
        ..Achievements::default()
    };
    for mut a in list {
        if out.by_id.contains_key(&a.id) {
            tracing::warn!("skipping achievement {}, whose id is taken", a.id);
            continue;
        }
        if !a.scope.is_empty() && (a.scope != "account" || a.achievements.is_none()) {
            tracing::warn!(
                "achievement {} is for the account, which only an aggregate can be",
                a.id
            );
            a.scope.clear();
        }
        a.need = achievement_needs(w, &a);
        a.items = achievement_items(w, &a);
        let i = out.list.len();
        out.by_id.insert(a.id.clone(), i);
        out.by_kind.entry(a.kind().into()).or_default().push(i);
        out.list.push(a);
    }
    // An aggregate needs the achievements it names that there are, but itself.
    for &i in out.by_kind.get("achievements").into_iter().flatten() {
        let a = &out.list[i];
        let need = a
            .achievements
            .iter()
            .flatten()
            .filter(|id| {
                let ok = out.by_id.contains_key(*id) && **id != a.id;
                if !ok {
                    tracing::warn!("aggregate achievement {} names {id}, which it can't have", a.id);
                }
                ok
            })
            .cloned()
            .collect();
        out.list[i].need = need;
    }
    let text = serde_json::to_vec(&out.list).unwrap_or_default();
    out.version = format!("{:016x}", fnv1a(&text));
    out
}

/// The 64-bit FNV-1a hash of some bytes: the same on every machine and every build.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// What an achievement's set needs, each once, in order.
fn achievement_needs(w: &World, a: &Achievement) -> Vec<String> {
    if let Some(k) = &a.kill_each {
        return k.clone();
    }
    if let Some(g) = &a.gather_each {
        return g.nodes.clone();
    }
    if let Some(e) = &a.explore {
        let mut out = Vec::new();
        for c in &w.continents {
            for l in w.locations.get(&c.key).into_iter().flatten() {
                if e.continent == c.key || (!e.zone.is_empty() && zone_of(w, &c.key, &l.points) == e.zone) {
                    out.push(l.id.clone());
                }
            }
        }
        return out;
    }
    if let Some(q) = &a.quests_done {
        if !q.quests.is_empty() {
            return q.quests.clone();
        }
        return w
            .quests
            .by_id
            .values()
            .filter(|x| !x.repeatable)
            .filter(|x| {
                (!q.zone.is_empty() && x.zone == q.zone)
                    || (!q.continent.is_empty() && x.continent == q.continent)
            })
            .map(|x| x.id.clone())
            .collect();
    }
    if let Some(r) = &a.recipes {
        return w
            .professions
            .get(&r.profession)
            .map(|p| p.recipes.iter().map(|r| r.id.clone()).collect())
            .unwrap_or_default();
    }
    Vec::new()
}

/// The id of the zone an outline's in, by its middle, or empty.
fn zone_of(w: &World, continent: &str, points: &[[f64; 2]]) -> String {
    if points.is_empty() {
        return String::new();
    }
    let n = points.len() as f64;
    let (x, z) = points.iter().fold((0.0, 0.0), |(x, z), p| (x + p[0], z + p[1]));
    w.zones
        .get(continent)
        .and_then(|zs| crate::zones::zone_at(zs, x / n, z / n))
        .map(|z| z.id.clone())
        .unwrap_or_default()
}

/// The items an achievement gives that the world has. Only one a character earns can give any.
fn achievement_items(w: &World, a: &Achievement) -> Vec<QuestItem> {
    if a.account_wide() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for given in &a.items {
        if !w.items.items.contains_key(&given.item) {
            tracing::warn!("achievement {} gives {}, which isn't an item", a.id, given.item);
            continue;
        }
        out.push(QuestItem {
            item: given.item.clone(),
            count: given.amount(),
        });
    }
    out
}

/// What the stock achievements are made from.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StockFacts {
    pub level_cap: i64,
    pub continents: Vec<StockContinent>,
    pub chains: Vec<StockChain>,
    pub professions: Vec<StockCraft>,
    pub classes: Vec<StockClass>,
    pub origins: Vec<StockClass>,
}

/// A continent, by key, and its zones in the order its layout lists them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StockContinent {
    pub key: String,
    pub name: String,
    pub zones: Vec<StockZone>,
}

/// A zone, how many named locations and quests that aren't repeatable it has, and the rare
/// creatures placed in it, by id in order.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StockZone {
    pub id: String,
    pub name: String,
    pub locations: i64,
    pub quests: i64,
    pub rares: Vec<String>,
}

/// A run of quests each the next of the one before, and its last quest's name.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StockChain {
    pub quests: Vec<String>,
    pub name: String,
}

/// A profession as the stock achievements see it: each of its ranks' highest skill, how many
/// recipes it has, and the kinds of node it gathers from, by id.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StockCraft {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub ranks: Vec<i64>,
    pub recipes: i64,
    pub nodes: Vec<String>,
}

/// A class or origin players can pick.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StockClass {
    pub id: String,
    pub name: String,
}

/// Reads what the stock achievements are made from out of the world.
pub fn stock_facts(w: &World) -> StockFacts {
    let mut f = StockFacts {
        level_cap: w.level_cap,
        ..StockFacts::default()
    };
    for c in &w.continents {
        let mut sc = StockContinent {
            key: c.key.clone(),
            name: c.name.clone(),
            zones: Vec::new(),
        };
        for zone in w.zones.get(&c.key).into_iter().flatten() {
            let mut sz = StockZone {
                id: zone.id.clone(),
                name: zone.name.clone(),
                ..StockZone::default()
            };
            sz.locations = w
                .locations
                .get(&c.key)
                .into_iter()
                .flatten()
                .filter(|l| zone_of(w, &c.key, &l.points) == zone.id)
                .count() as i64;
            sz.quests = w
                .quests
                .by_id
                .values()
                .filter(|q| q.continent == c.key && q.zone == zone.id && !q.repeatable)
                .count() as i64;
            for p in w.placed.iter().filter(|p| p.continent == c.key) {
                let rare = w.creature(&p.creature).is_some_and(|c| c.rare);
                if rare && !sz.rares.contains(&p.creature) && zone.holds(p.at.0[0], p.at.0[2]) {
                    sz.rares.push(p.creature.clone());
                }
            }
            sz.rares.sort();
            sc.zones.push(sz);
        }
        f.continents.push(sc);
    }
    f.chains = quest_chains(w);
    for p in w.professions.values() {
        let gathers = p.gathers.as_ref().is_some_and(|g| g.from == "node");
        f.professions.push(StockCraft {
            id: p.id.clone(),
            name: p.name.clone(),
            icon: p.icon.clone(),
            ranks: p.ranks.iter().map(|r| r.max).collect(),
            recipes: p.recipes.len() as i64,
            nodes: if gathers {
                p.nodes.iter().map(|n| n.id.clone()).collect()
            } else {
                Vec::new()
            },
        });
    }
    for c in &w.classes {
        f.classes.push(StockClass {
            id: c.id.clone(),
            name: c.name.clone(),
        });
    }
    for o in &w.origins {
        let name = w
            .origin(&o.origin)
            .map(|x| x.name)
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| o.origin.clone());
        f.origins.push(StockClass {
            id: o.origin.clone(),
            name,
        });
    }
    f
}

/// Every run of two or more quests, each the next of the one before, in order of the first's id.
/// A quest that more than one quest names as its next is where the runs into it stop, and starts
/// a run of its own, so each quest is in one chain at most.
fn quest_chains(w: &World) -> Vec<StockChain> {
    let quests = &w.quests.by_id;
    let joins = |id: &str| quests.get(id).is_some_and(|q| q.led_by.len() != 1);
    let mut out = Vec::new();
    for (id, q) in quests {
        if !joins(id) || !quests.contains_key(&q.next) {
            continue;
        }
        let mut chain = StockChain::default();
        let mut at = quests.get(id);
        while let Some(q) = at.filter(|q| !chain.quests.contains(&q.id)) {
            chain.quests.push(q.id.clone());
            chain.name = q.name.clone();
            if !quests.contains_key(&q.next) || joins(&q.next) {
                break;
            }
            at = quests.get(&q.next);
        }
        if chain.quests.len() > 1 {
            out.push(chain);
        }
    }
    out
}

/// The stock achievements for copper earned: 1, 10, 100 and 1000 gold.
pub const COIN_STEPS: [i64; 4] = [10_000, 100_000, 1_000_000, 10_000_000];

/// Makes the stock achievements from a world's facts, in the order the panel lists them.
pub fn stock_achievements(f: &StockFacts) -> Vec<Achievement> {
    let mut out: Vec<Achievement> = Vec::new();
    let made = |id: String, name: String, text: String, icon: &str, category: &str| Achievement {
        id,
        name,
        text,
        icon: icon.into(),
        category: category.into(),
        ..Achievement::default()
    };
    let mut level = 10;
    while level <= f.level_cap {
        out.push(Achievement {
            level: Some(LevelReached {
                level,
                ..LevelReached::default()
            }),
            ..made(
                format!("stock/level/{level}"),
                format!("Level {level}"),
                format!("Reach level {level}."),
                "stars-stack",
                "Levels",
            )
        });
        level += 10;
    }
    // A template's achievement for each zone that has some, and one for the continent when more
    // than one zone has.
    fn per_zone(
        out: &mut Vec<Achievement>,
        c: &StockContinent,
        has: impl Fn(&StockZone) -> bool,
        zone: impl Fn(&StockZone) -> Achievement,
        continent: impl FnOnce() -> Achievement,
    ) {
        let mut n = 0;
        for z in c.zones.iter().filter(|z| has(z)) {
            n += 1;
            out.push(zone(z));
        }
        if n > 1 {
            out.push(continent());
        }
    }
    for c in &f.continents {
        let name = continent_name(c);
        per_zone(
            &mut out,
            c,
            |z| z.locations > 0,
            |z| Achievement {
                explore: Some(PlaceRef {
                    zone: z.id.clone(),
                    ..PlaceRef::default()
                }),
                ..made(
                    format!("stock/explore-zone/{}", z.id),
                    format!("Explore {}", z.name),
                    format!("Discover every place in {}.", z.name),
                    "footprint",
                    "Exploration",
                )
            },
            || Achievement {
                explore: Some(PlaceRef {
                    continent: c.key.clone(),
                    ..PlaceRef::default()
                }),
                ..made(
                    format!("stock/explore-continent/{}", c.key),
                    format!("Explore {name}"),
                    format!("Discover every place in {name}."),
                    "tower-flag",
                    "Exploration",
                )
            },
        );
    }
    for c in &f.continents {
        let name = continent_name(c);
        per_zone(
            &mut out,
            c,
            |z| z.quests > 0,
            |z| Achievement {
                quests_done: Some(QuestSet {
                    zone: z.id.clone(),
                    ..QuestSet::default()
                }),
                ..made(
                    format!("stock/quests-zone/{}", z.id),
                    format!("Quests of {}", z.name),
                    format!("Finish every quest in {}.", z.name),
                    "scroll-unfurled",
                    "Quests",
                )
            },
            || Achievement {
                quests_done: Some(QuestSet {
                    continent: c.key.clone(),
                    ..QuestSet::default()
                }),
                ..made(
                    format!("stock/quests-continent/{}", c.key),
                    format!("Quests of {name}"),
                    format!("Finish every quest in {name}."),
                    "spell-book",
                    "Quests",
                )
            },
        );
    }
    for chain in &f.chains {
        out.push(Achievement {
            quests_done: Some(QuestSet {
                quests: chain.quests.clone(),
                ..QuestSet::default()
            }),
            ..made(
                format!("stock/chain/{}", chain.quests[0]),
                chain.name.clone(),
                format!(
                    "Finish the {} quests that end with {}.",
                    chain.quests.len(),
                    chain.name
                ),
                "tied-scroll",
                "Quests",
            )
        });
    }
    for c in &f.continents {
        let name = continent_name(c);
        let mut all: Vec<String> = c.zones.iter().flat_map(|z| z.rares.clone()).collect();
        all.sort();
        all.dedup();
        per_zone(
            &mut out,
            c,
            |z| !z.rares.is_empty(),
            |z| Achievement {
                kill_each: Some(z.rares.clone()),
                ..made(
                    format!("stock/rares-zone/{}", z.id),
                    format!("Hunter of {}", z.name),
                    format!("Kill every rare creature in {}.", z.name),
                    "dread-skull",
                    "Combat",
                )
            },
            || Achievement {
                kill_each: Some(all),
                ..made(
                    format!("stock/rares-continent/{}", c.key),
                    format!("Hunter of {name}"),
                    format!("Kill every rare creature in {name}."),
                    "death-skull",
                    "Combat",
                )
            },
        );
    }
    for p in &f.professions {
        let icon = if p.icon.is_empty() {
            "anvil-impact"
        } else {
            p.icon.as_str()
        };
        for &skill in p.ranks.iter().filter(|&&s| s >= 2) {
            out.push(Achievement {
                skill: Some(SkillReached {
                    profession: p.id.clone(),
                    skill,
                }),
                ..made(
                    format!("stock/skill/{}/{skill}", p.id),
                    format!("{} {skill}", p.name),
                    format!("Reach {skill} skill in {}.", p.name),
                    icon,
                    "Professions",
                )
            });
        }
        if p.recipes > 0 {
            out.push(Achievement {
                recipes: Some(ProfessionRef {
                    profession: p.id.clone(),
                }),
                ..made(
                    format!("stock/recipes/{}", p.id),
                    format!("Every {} Recipe", p.name),
                    format!("Know every recipe of {}.", p.name),
                    "open-book",
                    "Professions",
                )
            });
        }
        if p.nodes.len() > 1 {
            out.push(Achievement {
                gather_each: Some(NodeSet {
                    profession: p.id.clone(),
                    nodes: p.nodes.clone(),
                }),
                ..made(
                    format!("stock/nodes/{}", p.id),
                    format!("Every Kind of {}", p.name),
                    format!("Gather once from every kind of node {} gathers from.", p.name),
                    icon,
                    "Professions",
                )
            });
        }
    }
    // Each skill two professions or more reach, by every one of them, on the account.
    let mut skills: BTreeMap<i64, Vec<String>> = BTreeMap::new();
    for p in &f.professions {
        for &skill in p.ranks.iter().filter(|&&s| s >= 2) {
            skills
                .entry(skill)
                .or_default()
                .push(format!("stock/skill/{}/{skill}", p.id));
        }
    }
    for (skill, parts) in skills.into_iter().filter(|(_, p)| p.len() > 1) {
        out.push(Achievement {
            scope: "account".into(),
            achievements: Some(parts),
            ..made(
                format!("stock/skill-all/{skill}"),
                format!("Every Profession at {skill}"),
                format!("Reach {skill} skill in every profession that goes that far, on any of your characters here."),
                "anvil-impact",
                "Professions",
            )
        });
    }
    if f.level_cap > 1 {
        let cap = f.level_cap;
        let mut classes = Vec::new();
        for c in &f.classes {
            let id = format!("stock/class/{}", c.id);
            classes.push(id.clone());
            out.push(Achievement {
                level: Some(LevelReached {
                    level: cap,
                    class: c.id.clone(),
                    ..LevelReached::default()
                }),
                ..made(
                    id,
                    format!("{} at {cap}", c.name),
                    format!("Reach level {cap} as {}.", c.name),
                    "crown",
                    "Classes",
                )
            });
        }
        if classes.len() > 1 {
            out.push(Achievement {
                scope: "account".into(),
                achievements: Some(classes),
                ..made(
                    "stock/classes".into(),
                    format!("Every Class at {cap}"),
                    format!("Reach level {cap} as every class, on your characters here."),
                    "crown",
                    "Classes",
                )
            });
        }
        let mut origins = Vec::new();
        for o in &f.origins {
            let id = format!("stock/origin/{}", o.id);
            origins.push(id.clone());
            out.push(Achievement {
                level: Some(LevelReached {
                    level: cap,
                    origin: o.id.clone(),
                    ..LevelReached::default()
                }),
                ..made(
                    id,
                    format!("{} at {cap}", o.name),
                    format!("Reach level {cap} as {} {}.", article(&o.name), o.name),
                    "linked-rings",
                    "Origins",
                )
            });
        }
        if origins.len() > 1 {
            out.push(Achievement {
                scope: "account".into(),
                achievements: Some(origins),
                ..made(
                    "stock/origins".into(),
                    format!("Every Origin at {cap}"),
                    format!("Reach level {cap} as every origin, on your characters here."),
                    "linked-rings",
                    "Origins",
                )
            });
        }
    }
    for copper in COIN_STEPS {
        let gold = copper / 10_000;
        out.push(Achievement {
            coin: Some(Count { count: copper }),
            ..made(
                format!("stock/coin/{copper}"),
                coin_name(gold),
                format!("Earn {gold} gold."),
                "cut-diamond",
                "Wealth",
            )
        });
    }
    out
}

fn continent_name(c: &StockContinent) -> String {
    if c.name.is_empty() {
        c.key.clone()
    } else {
        c.name.clone()
    }
}

fn coin_name(gold: i64) -> String {
    match gold {
        1 => "Pocket Money".into(),
        10 => "A Full Purse".into(),
        100 => "Well Off".into(),
        1000 => "Rich".into(),
        _ => format!("{gold} Gold"),
    }
}

/// "an" before a name that starts with a vowel, and "a" before any other.
fn article(name: &str) -> &'static str {
    if name.starts_with(['a', 'e', 'i', 'o', 'u', 'A', 'E', 'I', 'O', 'U']) {
        "an"
    } else {
        "a"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stock_achievements_come_from_the_worlds_facts() {
        let f = StockFacts {
            level_cap: 20,
            continents: vec![StockContinent {
                key: "main".into(),
                name: "Mainland".into(),
                zones: vec![
                    StockZone {
                        id: "z1".into(),
                        name: "Vale".into(),
                        locations: 2,
                        quests: 1,
                        rares: vec!["wolf".into()],
                    },
                    StockZone {
                        id: "z2".into(),
                        name: "Fen".into(),
                        locations: 1,
                        ..StockZone::default()
                    },
                ],
            }],
            classes: vec![StockClass {
                id: "mage".into(),
                name: "Mage".into(),
            }],
            origins: vec![StockClass {
                id: "elf".into(),
                name: "Elf".into(),
            }],
            ..StockFacts::default()
        };
        let ids: Vec<String> = stock_achievements(&f).into_iter().map(|a| a.id).collect();
        assert_eq!(
            ids,
            [
                "stock/level/10",
                "stock/level/20",
                "stock/explore-zone/z1",
                "stock/explore-zone/z2",
                "stock/explore-continent/main",
                "stock/quests-zone/z1",
                "stock/rares-zone/z1",
                "stock/class/mage",
                "stock/origin/elf",
                "stock/coin/10000",
                "stock/coin/100000",
                "stock/coin/1000000",
                "stock/coin/10000000",
            ]
        );
        let origin = stock_achievements(&f)
            .into_iter()
            .find(|a| a.id == "stock/origin/elf")
            .unwrap();
        assert_eq!(origin.text, "Reach level 20 as an Elf.");
    }

    #[test]
    fn turning_off_covers_ids_templates_and_everything() {
        let off = |o: &str| vec![o.to_string()];
        assert!(stock_off(&off("stock/coin"), "stock/coin/10000"));
        assert!(!stock_off(&off("stock/coin"), "stock/coins"));
        assert!(stock_off(&off("stock/*"), "stock/level/10"));
        assert!(stock_off(&off("stock/level/10"), "stock/level/10"));
    }
}

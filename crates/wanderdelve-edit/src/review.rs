//! A zone's review, after the old editor's review layer (`create/checkViews.js`,
//! `create/reviewProblems.js`): what each check finds wrong in it, each thing with what to do
//! about it.
//!
//! - Hubs: those with no levels, or whose quests give too little of their goal's experience, and
//!   quests that open one from someone else without saying who.
//! - Mobs: those too high for the zone, and packs too spread out to fight together.
//! - Paths: its roads in trouble, and its caves someone can be stuck in.
//! - Water: its falls and the edges of its rivers and lakes that hang in the air (`hanging.rs`).
//! - Rewards: the gear none of its quests give.
//! - Secrets: its secrets and readables that break their rules.
//!
//! Two more take longer, so they're asked for by themselves: `Editing::trap_check` finds where a
//! character can't get out, and `Editing::skilling` whether each profession can level through it.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{Map, Value};
use wanderdelve_rules::combat::{quest_experience, to_next_level};
use wanderdelve_rules::items::{ARMOR_TYPES, Item, OFF_HANDS, ONE_HANDED, TWO_HANDED, durability};
use wanderdelve_world::PACK_FT;

use crate::Editing;
use crate::catalog::Catalog;
use crate::catalog_quests::{QUESTS, quest_pay};
use crate::outlines::inside;
use crate::ready::Found;
use crate::sketch::Pin;
use crate::units::Unit;
use crate::zones::Zone;

/// How many levels over its zone's highest a mob can be: players fight a level or two up.
pub const MOB_OVER: i64 = 2;
/// A word of an NPC's name shorter than this doesn't name it.
const NAME_LETTERS: usize = 3;
/// A hub whose quests give less than this share of its goal is short of it.
const SHORT_SHARE: f64 = 0.75;
/// How many more quests a hub wants than would just reach its goal, for players who skip fights.
const QUEST_PAD: f64 = 1.25;
/// How far a hub reaches when it doesn't say, ft.
pub(crate) const HUB_REACH_FT: f64 = 400.0;
/// Plate's only asked for in a zone whose levels go over this.
const PLATE_OVER: i64 = 40;
const ARMOR_PIECES: [&str; 8] = [
    "head",
    "shoulders",
    "chest",
    "wrists",
    "hands",
    "waist",
    "legs",
    "feet",
];

/// What each check finds wrong in a zone.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Review {
    pub hubs: Vec<Found>,
    pub mobs: Vec<Found>,
    pub paths: Vec<Found>,
    pub water: Vec<Found>,
    pub rewards: Vec<Found>,
    pub secrets: Vec<Found>,
}

impl Review {
    /// Whether nothing's wrong.
    pub fn is_fine(&self) -> bool {
        [
            &self.hubs,
            &self.mobs,
            &self.paths,
            &self.water,
            &self.rewards,
            &self.secrets,
        ]
        .iter()
        .all(|l| l.is_empty())
    }
}

/// A hub as the review shows it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct HubReview {
    pub id: String,
    pub name: String,
    pub at: [f64; 2],
    /// How far it reaches, ft.
    pub reach: f64,
    pub levels: Option<[i64; 2]>,
    /// Its quests, the experience they give in full, and how many it wants to reach its goal with
    /// some to spare.
    pub quests: usize,
    pub xp: i64,
    pub wanted: Option<usize>,
    /// The experience its goal in levels comes to.
    pub goal: Option<i64>,
    /// The vendors in its reach, those of them that repair gear, and the professions trained there.
    pub vendors: usize,
    pub repairs: usize,
    pub trains: BTreeSet<String>,
}

impl HubReview {
    /// About how many more quests it wants, where its own fall short of its goal.
    pub fn short(&self) -> Option<usize> {
        let goal = self.goal? as f64;
        ((self.xp as f64) < goal * SHORT_SHARE)
            .then(|| self.wanted.unwrap_or(0).saturating_sub(self.quests).max(1))
    }
}

/// A mob as the review shows it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MobReview {
    pub id: String,
    pub name: String,
    pub levels: [i64; 2],
    pub at: [f64; 2],
    /// How many levels over its zone's highest it can be; less than 0 for under. None in a zone
    /// with no levels.
    pub over: Option<i64>,
    /// How many levels under its zone's lowest it can be; less than 0 for over. None in a zone
    /// with no levels.
    pub under: Option<i64>,
}

/// A pin's own field `key`, if it's a number over 0.
pub(crate) fn pin_number(pin: &Pin, key: &str) -> Option<f64> {
    pin.rest.get(key).and_then(Value::as_f64).filter(|v| *v > 0.0)
}

/// "level 3" or "levels 3 to 5".
pub(crate) fn levels_text([a, b]: [i64; 2]) -> String {
    if a == b {
        format!("level {a}")
    } else {
        format!("levels {a} to {b}")
    }
}

fn counted(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// The experience `levels` levels take, from level `from`: 1.3 from 5 is all of 5 and 0.3 of 6.
pub fn levels_xp(levels: f64, from: i64) -> i64 {
    let (mut left, mut level, mut xp) = (levels.clamp(0.0, 100.0), from, 0.0);
    while left > 0.0 {
        let part = left.min(1.0);
        xp += part * to_next_level(level) as f64;
        (left, level) = (left - part, level + 1);
    }
    xp.round() as i64
}

fn pin_levels(h: &Pin) -> Option<[i64; 2]> {
    serde_json::from_value(h.rest.get("levels")?.clone()).ok()
}

/// About how many quests a hub of `levels` wants to give `goal` experience, with some to spare.
fn quests_wanted(goal: i64, [low, high]: [i64; 2]) -> usize {
    let each = (low..=high.max(low)).map(quest_experience);
    let count = each.clone().count() as f64;
    let mean = each.sum::<i64>() as f64 / count;
    (goal as f64 * QUEST_PAD / mean).ceil() as usize
}

fn hub_called(name: &str) -> &str {
    if name.is_empty() { "an unnamed hub" } else { name }
}

/// The hubs with no levels, or whose quests fall short of their goals.
fn hub_problems(hubs: &[HubReview]) -> Vec<Found> {
    let found = |h: &HubReview, why: &str, say: String, fixes: Vec<String>| Found {
        kind: "hub",
        id: h.id.clone(),
        name: hub_called(&h.name).into(),
        why: why.into(),
        say,
        fixes,
        at: Some(h.at),
        ..Found::default()
    };
    hubs.iter()
        .filter_map(|h| {
            let Some(levels) = h.levels else {
                let fixes = vec!["set its levels".into()];
                return Some(found(h, "nolevels", "it has no levels".into(), fixes));
            };
            let (goal, more) = (h.goal?, h.short()?);
            let say = format!("its quests give {} of its {goal} experience goal", h.xp);
            let fixes = vec![
                format!("add about {} for {}", counted(more, "quest"), levels_text(levels)),
                "or lower its goal".into(),
            ];
            Some(found(h, "short", say, fixes))
        })
        .collect()
}

/// The quests that have to be done before `q`.
fn after_of(q: &Map<String, Value>) -> Vec<&str> {
    let after = q.get("after").and_then(Value::as_array);
    after.into_iter().flatten().filter_map(Value::as_str).collect()
}

/// Whether quest `id` can only be done once `first` has been, by way of any between them.
fn comes_after(quests: &BTreeMap<String, Map<String, Value>>, id: &str, first: &str) -> bool {
    let (mut seen, mut left) = (BTreeSet::new(), vec![id]);
    while let Some(q) = left.pop().and_then(|id| quests.get(id)) {
        for before in after_of(q) {
            if before == first {
                return true;
            }
            if seen.insert(before) {
                left.push(before);
            }
        }
    }
    false
}

/// Whether `words` name the NPC called `name`: any of its words but the shortest will do, as
/// "Aubin" does for Keeper Aubin.
fn names(words: &str, name: &str) -> bool {
    let each = |t: &str| -> Vec<String> {
        t.split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.chars().count() >= NAME_LETTERS)
            .map(str::to_lowercase)
            .collect()
    };
    let said: BTreeSet<String> = each(words).into_iter().collect();
    each(name).iter().any(|w| w != "the" && said.contains(w))
}

/// The mobs whose highest level is more than MOB_OVER over a zone of `levels`' highest, or whose
/// lowest is more than MOB_OVER under its lowest, one for each creature at each levels and way, or
/// one for a zone with no levels.
fn mob_problems(mobs: &[MobReview], levels: Option<[i64; 2]>) -> Vec<Found> {
    if mobs.is_empty() {
        return Vec::new();
    }
    let Some([low, high]) = levels else {
        return vec![Found {
            kind: "zone",
            name: "the zone".into(),
            why: "nolevels".into(),
            say: format!(
                "it has no levels, so its {} can't be judged",
                counted(mobs.len(), "mob")
            ),
            fixes: vec!["set levels on its hubs, or on the zone".into()],
            ..Found::default()
        }];
    };
    let mut groups: BTreeMap<(bool, &str, [i64; 2]), Vec<&MobReview>> = BTreeMap::new();
    for m in mobs {
        if m.over.is_some_and(|o| o > MOB_OVER) {
            groups.entry((true, &m.name, m.levels)).or_default().push(m);
        }
        if m.under.is_some_and(|u| u > MOB_OVER) {
            groups.entry((false, &m.name, m.levels)).or_default().push(m);
        }
    }
    groups
        .into_iter()
        .map(|((high_up, name, [a, b]), mobs)| {
            let (count, top, bottom) = (mobs.len(), high + MOB_OVER, low - MOB_OVER);
            let it = if count > 1 { "them" } else { "it" };
            let (why, say, fix) = if high_up {
                (
                    "high",
                    format!(
                        "{}: {} over the zone's highest, {high}",
                        levels_text([a, b]),
                        b - high
                    ),
                    levels_text([a.min(top), top]),
                )
            } else {
                (
                    "low",
                    format!(
                        "{}: {} under the zone's lowest, {low}",
                        levels_text([a, b]),
                        low - a
                    ),
                    levels_text([bottom, b.max(bottom)]),
                )
            };
            Found {
                kind: "unit",
                stage: "",
                flow: String::new(),
                id: mobs[0].id.clone(),
                name: match count {
                    1 => name.to_string(),
                    n => format!("{n} × {name}"),
                },
                why: why.into(),
                say,
                fixes: vec![format!("make {it} {fix}, or move {it} to a zone that fits")],
                at: Some(mobs[0].at),
                spots: Vec::new(),
                lines: Vec::new(),
            }
        })
        .collect()
}

/// The packs among `units` that split into groups too far apart to fight together, one for each
/// group past the first, at its nearest gap to the rest. The game brings in each member within
/// PACK_FT of one already in, so a pack in a chain of short gaps is fine.
fn pack_problems(units: &[Unit]) -> Vec<Found> {
    let mut packs: BTreeMap<&str, Vec<&Unit>> = BTreeMap::new();
    for u in units.iter().filter(|u| !u.is_npc()) {
        let pack = u.settings.get("pack").and_then(Value::as_str).unwrap_or("");
        if !pack.is_empty() {
            packs.entry(pack).or_default().push(u);
        }
    }
    let apart = |a: &Unit, b: &Unit| (a.at.0 - b.at.0).hypot(a.at.2 - b.at.2);
    let mut out = Vec::new();
    for (pack, mut left) in packs {
        let mut groups: Vec<Vec<&Unit>> = Vec::new();
        while !left.is_empty() {
            let mut group = vec![left.remove(0)];
            let mut k = 0;
            while k < group.len() {
                let from = group[k];
                let (near, far) = left.into_iter().partition(|u| apart(from, u) <= PACK_FT);
                group.extend::<Vec<_>>(near);
                left = far;
                k += 1;
            }
            groups.push(group);
        }
        let mut joined = groups.remove(0);
        for group in groups {
            let pairs = group.iter().flat_map(|a| joined.iter().map(move |b| (*a, *b)));
            let nearest = pairs.min_by(|p, q| apart(p.0, p.1).total_cmp(&apart(q.0, q.1)));
            let (a, b) = nearest.expect("a group has someone in it");
            out.push(Found {
                kind: "unit",
                stage: "",
                flow: String::new(),
                id: a.id.clone(),
                name: format!("pack {pack}"),
                why: "spread".into(),
                say: format!(
                    "{} is {:.0} ft from {}, past the {PACK_FT} ft a pack can be spread over, so they won't fight together",
                    a.id,
                    apart(a, b),
                    b.id
                ),
                fixes: vec!["move them nearer each other, or put them in packs of their own".into()],
                at: Some([a.at.0, a.at.2]),
                lines: vec![vec![[a.at.0, a.at.2], [b.at.0, b.at.2]]],
                spots: Vec::new(),
            });
            joined.extend(group);
        }
    }
    out
}

/// The sort of gear an item is, as quests are asked to give each: (group, what it is), such as
/// ("cloth", "head") or ("two-hand", "staff"). None for what isn't asked for.
fn gear_of(item: &Map<String, Value>) -> Option<(&str, &str)> {
    let s = |k: &str| item.get(k).and_then(Value::as_str).filter(|s| !s.is_empty());
    let slot = s("slot")?;
    match (s("weaponType"), s("armorType")) {
        (Some(w), _) => Some((weapon_group(w), w)),
        (None, Some(a)) => Some((a, slot)),
        (None, None) if slot == "back" => Some(("", "a cloak")),
        _ => None,
    }
}

fn weapon_group(weapon: &str) -> &'static str {
    match weapon {
        w if ONE_HANDED.contains(&w) => "one-hand",
        w if TWO_HANDED.contains(&w) => "two-hand",
        _ => "off hand",
    }
}

/// The gear a zone of `levels` is asked to reward and `given` hasn't, one for each group.
fn reward_problems(given: &BTreeSet<(String, String)>, levels: Option<[i64; 2]>) -> Vec<Found> {
    let plate = levels.is_some_and(|l| l[1] > PLATE_OVER);
    let armor = ARMOR_TYPES
        .iter()
        .filter(|&&t| t != "plate" || plate)
        .map(|&t| (t, ARMOR_PIECES.to_vec()));
    let off: Vec<&str> = OFF_HANDS
        .iter()
        .copied()
        .filter(|w| !ONE_HANDED.contains(w))
        .collect();
    armor
        .chain([
            ("", vec!["a cloak"]),
            ("one-hand", ONE_HANDED.to_vec()),
            ("two-hand", TWO_HANDED.to_vec()),
            ("off hand", off),
        ])
        .filter_map(|(group, all)| {
            let missing: Vec<&str> = all
                .into_iter()
                .filter(|w| !given.contains(&(group.to_string(), w.to_string())))
                .collect();
            if missing.is_empty() {
                return None;
            }
            let what = missing.join(", ");
            let space = if group.is_empty() { "" } else { " " };
            Some(Found {
                kind: "quest",
                id: String::new(),
                name: if group.is_empty() { "cloaks" } else { group }.into(),
                why: "noreward".into(),
                say: format!("no quest in the zone rewards {group}{space}{what}"),
                fixes: vec![
                    "offer them in its quests' choices, at the hubs that have gone longest without".into(),
                ],
                ..Found::default()
            })
        })
        .collect()
}

impl Editing {
    /// What's wrong in zone `id`, by check. `catalog` is the package's, read among the others.
    pub fn review(&mut self, id: &str, catalog: &mut Catalog) -> Result<Review, String> {
        let zone = self.zone(id)?;
        let levels = self.zone_levels(&zone);
        let mut mobs = mob_problems(&self.zone_mobs(id)?, levels);
        // Every pack's looked at whole, as one just outside still comes in.
        let here = |f: &Found| f.at.is_some_and(|at| inside(&zone.points, at));
        mobs.extend(pack_problems(&self.units()).into_iter().filter(here));
        let mut paths = self.roads_not_ready()?;
        paths.extend(self.caves_not_ready());
        paths.retain(|f| here(f) || f.lines.iter().flatten().any(|&at| inside(&zone.points, at)));
        let mut hubs = hub_problems(&self.zone_hubs(id, catalog)?);
        hubs.extend(self.sending_nobody_on(id));
        Ok(Review {
            hubs,
            mobs,
            paths,
            water: self.hanging_water(&zone.points),
            rewards: reward_problems(&self.rewarded(id, catalog), levels),
            secrets: self.secrets_wrong(id)?,
        })
    }

    /// Zone `id`'s quests that open one from someone else, and whose handing-in words don't name
    /// them: whoever hands it in wouldn't know there's more.
    fn sending_nobody_on(&mut self, id: &str) -> Vec<Found> {
        let quests: BTreeMap<String, Map<String, Value>> = self
            .land_rows(QUESTS)
            .map(|(id, q)| (id.to_string(), q.clone()))
            .collect();
        let text = |q: &Map<String, Value>, key: &str| -> String {
            q.get(key).and_then(Value::as_str).unwrap_or("").to_string()
        };
        let mut out = Vec::new();
        for (next, then) in &quests {
            let giver = text(then, "giver");
            let Some(unit) = self.unit(&giver).filter(Unit::is_npc) else {
                continue;
            };
            let name = self.unit_name(&unit);
            let after = after_of(then);
            for &first in &after {
                // One of the others can only be done after it, so it's never the last.
                if after.iter().any(|&other| comes_after(&quests, other, first)) {
                    continue;
                }
                let Some(q) = quests.get(first).filter(|q| text(q, "zone") == id) else {
                    continue;
                };
                let turn_in = [text(q, "turnIn"), text(q, "giver")];
                let taker = turn_in.iter().find(|t| !t.is_empty());
                let done = q.get("text").and_then(|t| t.get("done"));
                let done = done.and_then(Value::as_str).unwrap_or("");
                if taker == Some(&giver) || names(done, &name) {
                    continue;
                }
                out.push(Found {
                    kind: "quest",
                    id: first.to_string(),
                    name: text(q, "name"),
                    why: "sends".into(),
                    say: format!(
                        "it opens {} ({next}) from {name}, but its `done` words don't name them",
                        text(then, "name")
                    ),
                    fixes: vec![format!("have whoever takes it send you to {name}, and say where")],
                    at: Some([unit.at.0, unit.at.2]),
                    ..Found::default()
                });
            }
        }
        out
    }

    /// Zone `id`'s hubs, each with its quests against its goal, and nothing yet of what's in its
    /// reach.
    pub fn hub_goals(&self, id: &str) -> Result<Vec<HubReview>, String> {
        let zone = self.zone(id)?;
        let mut out: Vec<HubReview> = self
            .pins("hubs")?
            .into_iter()
            .filter(|h| inside(&zone.points, h.at))
            .map(|h| {
                let levels = pin_levels(&h);
                let goal = pin_number(&h, "goal").map(|g| levels_xp(g, levels.map_or(1, |l| l[0])));
                HubReview {
                    reach: pin_number(&h, "reach").unwrap_or(HUB_REACH_FT),
                    levels,
                    quests: 0,
                    xp: 0,
                    wanted: goal.zip(levels).map(|(g, l)| quests_wanted(g, l)),
                    goal,
                    vendors: 0,
                    repairs: 0,
                    trains: BTreeSet::new(),
                    id: h.id,
                    name: h.name,
                    at: h.at,
                }
            })
            .collect();
        for (_, q) in self.land_rows(QUESTS) {
            let hub = q.get("hub").and_then(Value::as_str).unwrap_or("");
            if let Some(h) = out.iter_mut().find(|h| h.id == hub) {
                h.quests += 1;
                h.xp += quest_pay(&Value::Object(q.clone())).xp;
            }
        }
        Ok(out)
    }

    /// Zone `id`'s hubs, each with its quests and what's in its reach.
    pub fn zone_hubs(&self, id: &str, catalog: &mut Catalog) -> Result<Vec<HubReview>, String> {
        let mut out = self.hub_goals(id)?;
        for u in self.units().into_iter().filter(Unit::is_npc) {
            let far = |h: &HubReview| (u.at.0 - h.at[0]).hypot(u.at.2 - h.at[1]);
            let hub = out
                .iter_mut()
                .filter(|h| far(h) <= h.reach)
                .min_by(|a, b| far(a).total_cmp(&far(b)));
            let Some(hub) = hub else { continue };
            if let Some(vendor) = u.settings.get("vendor") {
                let sells = vendor.get("sells").and_then(Value::as_array);
                let sells: Vec<&str> = sells.into_iter().flatten().filter_map(Value::as_str).collect();
                hub.vendors += usize::from(!sells.is_empty());
                let repairs = vendor.get("repairs").and_then(Value::as_bool);
                hub.repairs += usize::from(
                    repairs.unwrap_or_else(|| sells.iter().any(|id| wears_out(catalog.item_named(id)))),
                );
            }
            let trains = u.settings.get("trains").and_then(|t| t.get("profession"));
            hub.trains
                .extend(trains.and_then(Value::as_str).map(String::from));
        }
        Ok(out)
    }

    /// Zone `id`'s mobs, and how each one's levels sit in the zone's.
    pub fn zone_mobs(&mut self, id: &str) -> Result<Vec<MobReview>, String> {
        let zone = self.zone(id)?;
        let levels = self.zone_levels(&zone);
        let mobs: Vec<Unit> = self
            .units()
            .into_iter()
            .filter(|u| !u.is_npc() && inside(&zone.points, [u.at.0, u.at.2]))
            .collect();
        Ok(mobs
            .into_iter()
            .map(|u| {
                let [lo, hi] = self.unit_levels(&u);
                MobReview {
                    name: self.unit_name(&u),
                    levels: [lo, hi],
                    at: [u.at.0, u.at.2],
                    over: levels.map(|l| hi - l[1]),
                    under: levels.map(|l| l[0] - lo),
                    id: u.id,
                }
            })
            .collect())
    }

    /// A zone's levels, its own or else its hubs'.
    pub fn zone_levels(&self, zone: &Zone) -> Option<[i64; 2]> {
        zone.levels
            .map(|l| l.map(i64::from))
            .or_else(|| self.hub_levels_in(&zone.points))
    }

    /// The sorts of gear zone `id`'s quests give.
    fn rewarded(&self, id: &str, catalog: &mut Catalog) -> BTreeSet<(String, String)> {
        let mut out = BTreeSet::new();
        let quests = self.land_rows(QUESTS);
        for (_, q) in quests.filter(|(_, q)| q.get("zone").and_then(Value::as_str) == Some(id)) {
            for list in ["items", "choice"] {
                let rewards = q
                    .get("rewards")
                    .and_then(|r| r.get(list))
                    .and_then(Value::as_array);
                for reward in rewards.into_iter().flatten() {
                    let item = reward.get("item").and_then(Value::as_str).unwrap_or("");
                    let item = catalog.item_named(item);
                    if let Some((group, what)) = item.as_ref().and_then(gear_of) {
                        out.insert((group.to_string(), what.to_string()));
                    }
                }
            }
        }
        out
    }

    /// Zone `id`'s secrets and readables that break their rules.
    fn secrets_wrong(&self, id: &str) -> Result<Vec<Found>, String> {
        let finds = self.finds(Some(id))?;
        let mut out = Vec::new();
        for f in finds["objects"].as_array().into_iter().flatten() {
            let problems: Vec<&str> = f["problems"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            if problems.is_empty() {
                continue;
            }
            let object = &f["object"];
            let own = [&object["settings"]["label"], &object["kind"]];
            let name = own.iter().find_map(|v| v.as_str().filter(|s| !s.is_empty()));
            // [x, z] on the ground, or [x, y, z].
            let at = object["at"].as_array();
            out.push(Found {
                kind: "object",
                id: object["id"].as_str().unwrap_or("").into(),
                name: name.unwrap_or("an object").into(),
                why: "secret".into(),
                say: problems.join("; "),
                at: at.and_then(|a| Some([a.first()?.as_f64()?, a.last()?.as_f64()?])),
                ..Found::default()
            });
        }
        Ok(out)
    }
}

/// Whether gear wears out, so who sells it repairs gear unless they're marked not to.
fn wears_out(item: Option<Map<String, Value>>) -> bool {
    item.and_then(|r| serde_json::from_value::<Item>(Value::Object(r)).ok())
        .is_some_and(|it| durability(&it) > 0)
}

#[cfg(test)]
#[path = "review_tests.rs"]
mod tests;

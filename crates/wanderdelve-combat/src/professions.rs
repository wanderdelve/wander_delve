//! Professions (game/professions.go, training.go, inspiration.go): a character learns a
//! profession's ranks from a trainer, a placed NPC that `trains` it. The first rank makes the
//! profession yours at skill 1, with its starter recipes, those learned at skill 1 that no one
//! sells; each rank after raises the most skill you can have, once your skill is within RANK_GAP
//! of the last rank's most. You hold MAX_PRIMARY primary professions and any number of secondary
//! ones, and can give one up for good. Recipes with `inspiration` cost a moment of inspiration
//! from their profession's pool, which starts with one as it learns its first such recipe and
//! gains one every INSPIRATION_EVERY after, holding up to INSPIRATION_MAX.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use wanderdelve_protocol::messages::{
    ProfessionsFromServer, ServerMessage, ShownProfession, ShownTeaches, TrainerFromServer, TrainerRank,
    TrainerRecipe,
};
use wanderdelve_world::gathering::{Gathering, Pool, Station};
use wanderdelve_world::professions::{Profession, Recipe};
use wanderdelve_world::zones::{Zone, zone_at};

use crate::combat::Combat;
use crate::state::CombatState;
use crate::time::{Duration, SECOND, Time};

/// How many primary professions a character can have.
pub const MAX_PRIMARY: usize = 2;
/// How near a rank's most skill you have to be to learn the next.
pub const RANK_GAP: i64 = 25;
/// The most moments of inspiration a profession holds.
pub const INSPIRATION_MAX: i64 = 7;
/// How long each moment of inspiration takes to come.
pub const INSPIRATION_EVERY: Duration = 24 * 3600 * SECOND;

/// A profession a player has: its skill, the rank it's trained to, the recipes it knows, by id,
/// and its moments of inspiration: how many it holds, and since when the next has been coming,
/// none till it knows a recipe that costs one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Known {
    pub skill: i64,
    pub rank: String,
    pub recipes: BTreeSet<String>,
    pub inspiration: i64,
    pub inspiration_at: Option<Time>,
}

impl Known {
    /// How many moments of inspiration it has at `now`, counting in those that have come since
    /// they were last looked at.
    pub fn inspired(&mut self, now: Time) -> i64 {
        let Some(mut at) = self.inspiration_at else {
            return self.inspiration; // none come till it knows a recipe that costs one
        };
        if at.after(now) {
            at = now;
        }
        let come = now.sub(at) / INSPIRATION_EVERY;
        if come > 0 {
            self.inspiration = INSPIRATION_MAX.min(self.inspiration + come);
            at = at.add(come * INSPIRATION_EVERY);
        }
        if self.inspiration >= INSPIRATION_MAX {
            at = now; // none come while it's full
        }
        self.inspiration_at = Some(at);
        self.inspiration
    }

    /// How long till the next moment of inspiration comes, 0 while it's full.
    pub fn next_inspiration(&mut self, now: Time) -> Duration {
        if self.inspired(now) >= INSPIRATION_MAX {
            return 0;
        }
        self.inspiration_at
            .map_or(0, |at| at.add(INSPIRATION_EVERY).sub(now))
    }

    /// Starts its moments of inspiration, with one, if it knows a recipe that costs one and they
    /// haven't started. It says whether they did.
    pub fn start_inspiring(&mut self, pr: &Profession, now: Time) -> bool {
        if self.inspiration_at.is_some()
            || !pr
                .recipes
                .iter()
                .any(|r| r.inspiration && self.recipes.contains(&r.id))
        {
            return false;
        }
        self.inspiration = self.inspiration.max(1);
        self.inspiration_at = Some(now);
        true
    }

    /// Uses up a moment of inspiration, which it has.
    pub fn spend_inspiration(&mut self, now: Time) {
        self.inspired(now);
        self.inspiration -= 1;
    }
}

/// What the world gives professions: the professions, by id, and each continent's zones,
/// gathering points, stations and pools.
#[derive(Debug, Clone, Default)]
pub struct ProfessionWorld {
    pub professions: BTreeMap<String, Arc<Profession>>,
    pub zones: BTreeMap<String, Vec<Zone>>,
    pub gathering: BTreeMap<String, Gathering>,
    pub stations: BTreeMap<String, Vec<Station>>,
    pub pools: BTreeMap<String, Vec<Pool>>,
}

impl ProfessionWorld {
    /// The recipe a reference, <profession>/<recipe id>, means, if the world has it.
    pub fn recipe(&self, reference: &str) -> Option<(&Arc<Profession>, &Recipe)> {
        let (p, r) = reference.split_once('/')?;
        let pr = self.professions.get(p)?;
        Some((pr, pr.recipes.iter().find(|x| x.id == r)?))
    }

    /// The zone a spot on a continent is in.
    pub fn zone_at(&self, continent: &str, x: f64, z: f64) -> Option<&Zone> {
        zone_at(self.zones.get(continent)?, x, z)
    }
}

/// A recipe a player's making: a recipe of a profession, how many more after this one, and for
/// a breakdown the backpack slot of the gear it breaks down.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CraftJob {
    pub profession: String,
    pub recipe: String,
    pub left: i64,
    pub from: String,
}

/// A player's line in the water: the profession it fishes for, where its bobber is, what the
/// water there is, the zone's level, any pool there, when something bites, and whether it is.
#[derive(Debug, Clone, Default)]
pub struct Line {
    pub profession: String,
    pub at: [f64; 3],
    pub water_type: String,
    pub biome_tags: Vec<String>,
    pub level: i64,
    pub pool: String,
    pub bites: Time,
    pub biting: bool,
}

/// What a player has of professions.
#[derive(Debug, Clone, Default)]
pub struct Crafter {
    pub known: BTreeMap<String, Known>,
    /// The profession whose crafting window it has open, or "".
    pub crafting: String,
    /// What adds to each profession's skill, and until when, by profession.
    pub boosts: BTreeMap<String, (i64, Time)>,
    pub fishing: Option<Line>,
    /// The nodes it was last told of, to tell when that changes.
    pub nodes_sent: String,
}

/// Professions' part of combat: the world's, each player's, and the nodes up.
#[derive(Default)]
pub struct CraftState {
    pub world: Arc<ProfessionWorld>,
    pub players: BTreeMap<i64, Crafter>,
    pub nodes: crate::gathering::Nodes,
}

impl<S: CombatState> Combat<S> {
    /// The mailboxes on a continent, in a steady order.
    pub fn mailboxes(&self, continent: &str) -> Vec<Station> {
        let all = self.crafts.world.stations.get(continent);
        all.into_iter()
            .flatten()
            .filter(|s| {
                s.tags
                    .iter()
                    .any(|t| t == wanderdelve_world::gathering::MAILBOX_TAG)
            })
            .cloned()
            .collect()
    }

    /// Uses a world's professions, and puts up its gathering nodes.
    pub fn set_profession_world(&mut self, w: Arc<ProfessionWorld>) {
        self.crafts.world = w;
        self.start_gathering();
    }

    /// What a player has of professions.
    pub fn crafter(&self, id: i64) -> Option<&Crafter> {
        self.crafts.players.get(&id)
    }

    pub(crate) fn crafter_mut(&mut self, id: i64) -> &mut Crafter {
        self.crafts.players.entry(id).or_default()
    }

    /// Gives a player entering the professions it has.
    pub fn set_professions(&mut self, id: i64, known: BTreeMap<String, Known>) {
        self.crafter_mut(id).known = known;
    }

    /// A profession's name in the world, or its id where the world hasn't got it.
    pub fn profession_name(&self, id: &str) -> String {
        self.crafts
            .world
            .professions
            .get(id)
            .map_or_else(|| id.to_string(), |p| p.name.clone())
    }

    /// A player's skill in a profession, its knacks counted, 0 without it.
    pub fn skill_in(&self, id: i64, profession: &str) -> i64 {
        let Some(k) = self.crafter(id).and_then(|c| c.known.get(profession)) else {
            return 0;
        };
        k.skill + self.knack_of(id, profession).0
    }

    /// What a player's knacks in a profession add (a status's `knack` effect): skill for what
    /// needs it, though not for raising it, and a share off the time its gathering and crafting
    /// take.
    pub(crate) fn knack_of(&self, id: i64, profession: &str) -> (i64, f64) {
        let Some(u) = self.units.get(&id) else {
            return (0, 0.0);
        };
        let (mut skill, mut speed) = (0, 0.0);
        for held in u.statuses.values() {
            for e in held
                .def
                .effects
                .iter()
                .filter(|e| e.r#type == "knack" && e.profession == profession)
            {
                skill += e.skill;
                speed += e.speed;
            }
        }
        (skill, speed.min(0.9))
    }

    /// How long one of a profession's actions takes a player, `seconds` by itself.
    pub(crate) fn knack_time(&self, id: i64, profession: &str, seconds: f64) -> f64 {
        seconds * (1.0 - self.knack_of(id, profession).1)
    }

    /// Whether a player has a status with an effect of a type.
    pub(crate) fn has_effect(&self, id: i64, kind: &str) -> bool {
        self.units.get(&id).is_some_and(|u| {
            u.statuses
                .values()
                .any(|h| h.def.effects.iter().any(|e| e.r#type == kind))
        })
    }

    /// Keeps a profession a player has, or forgets it.
    pub(crate) fn save_profession(&mut self, id: i64, profession: &str) {
        let k = self.crafter(id).and_then(|c| c.known.get(profession)).cloned();
        self.state.save_profession(id, profession, k.as_ref());
    }

    /// Tells a player the professions it has that the world has.
    pub fn send_professions(&mut self, id: i64) {
        let w = self.crafts.world.clone();
        let Some(c) = self.crafter(id) else { return };
        let mut out = Vec::new();
        for (pid, k) in &c.known {
            let Some(pr) = w.professions.get(pid) else {
                continue; // kept for a world that has it again
            };
            out.push(ShownProfession {
                id: pid.clone(),
                name: pr.name.clone(),
                kind: pr.kind.clone(),
                gathers: pr.gathers.as_ref().map(|g| g.from.clone()).unwrap_or_default(),
                icon: pr.icon.clone(),
                skill: k.skill,
                max: pr.rank_at(&k.rank).map_or(0, |i| pr.ranks[i].max),
                rank: k.rank.clone(),
                recipes: k.recipes.iter().cloned().collect(),
                knack: self.knack_of(id, pid).0,
            });
        }
        self.send(
            id,
            &ServerMessage::Professions(ProfessionsFromServer { professions: out }),
        );
        // A quest offered from a profession's skill may have just opened or closed.
        if self.lore.world.quests.skill_quests {
            self.send_quest_marks(id);
        }
    }

    /// What a recipe's called: its own name, or what it makes.
    pub(crate) fn recipe_name(&self, r: &Recipe) -> String {
        if !r.name.is_empty() {
            return r.name.clone();
        }
        if let Some(m) = &r.makes
            && let Some(it) = self.loot.items.items.get(&m.item)
        {
            return it.name.clone();
        }
        r.id.clone()
    }

    /// Whether a player can learn a recipe now, why not, and what's in the way, as a trainer's
    /// recipe's blockedBy says (skill, cost, or other; empty when it's known).
    pub(crate) fn can_learn_recipe(
        &self,
        id: i64,
        pr: &Profession,
        r: &Recipe,
    ) -> (bool, String, &'static str) {
        let k = self.crafter(id).and_then(|c| c.known.get(&pr.id));
        let gold = self.bags(id).gold;
        let Some(k) = k else {
            return (false, format!("Needs {}.", pr.name), "other");
        };
        if k.recipes.contains(&r.id) {
            return (false, "You know it.".into(), "");
        }
        if self.skill_in(id, &pr.id) < r.learn {
            return (false, format!("Needs {} skill.", r.learn), "skill");
        }
        if let Some(need) = &r.requires_standing
            && !self.has_standing(id, &need.faction, &need.standing)
        {
            return (
                false,
                format!("Needs {}.", self.standing_words(&need.faction, &need.standing)),
                "other",
            );
        }
        if r.cost.is_some_and(|c| gold < c) {
            return (false, "You can't afford it.".into(), "cost");
        }
        (true, String::new(), "")
    }

    /// Teaches a player a recipe it can learn, and tells it.
    pub(crate) fn learn_recipe(&mut self, id: i64, pr: &Profession, r: &Recipe) {
        let now = self.now();
        let inspired = {
            let Some(k) = self.crafter_mut(id).known.get_mut(&pr.id) else {
                return;
            };
            k.recipes.insert(r.id.clone());
            k.start_inspiring(pr, now)
        };
        self.save_profession(id, &pr.id);
        let name = self.recipe_name(r);
        self.answer(id, "reply", &format!("You've learned {name}."));
        if inspired {
            let text = format!(
                "You feel a moment of inspiration. {} gives you another each day, up to {INSPIRATION_MAX}.",
                pr.name
            );
            self.answer(id, "reply", &text);
        }
        self.send_professions(id);
    }

    /// What a recipe item shows about the recipe it teaches, or none for one that teaches none
    /// the world has.
    pub(crate) fn shown_teaches_for(&self, id: i64, reference: &str) -> Option<ShownTeaches> {
        let w = self.crafts.world.clone();
        let (pr, r) = w.recipe(reference)?;
        let known = self
            .crafter(id)
            .and_then(|c| c.known.get(&pr.id))
            .is_some_and(|k| k.recipes.contains(&r.id));
        Some(ShownTeaches {
            recipe: reference.to_string(),
            name: self.recipe_name(r),
            profession: pr.name.clone(),
            skill: r.learn,
            known,
            ready: self.can_learn_recipe(id, pr, r).0,
        })
    }

    /// Learns the recipe a recipe item teaches, using the item up.
    pub(crate) fn use_recipe_item(&mut self, id: i64, place: &str, reference: &str) {
        let w = self.crafts.world.clone();
        let Some((pr, r)) = w.recipe(reference) else {
            self.answer(id, "error", "It teaches nothing here.");
            return;
        };
        let (ok, why, _) = self.can_learn_recipe(id, pr, r);
        if !ok {
            self.answer(id, "error", &why);
            return;
        }
        if let Some(b) = self.loot.bags.get_mut(&id) {
            match b.at(place) {
                Some(mut e) if e.count > 1 => {
                    e.count -= 1;
                    b.put(place, Some(e));
                }
                _ => b.put(place, None),
            }
        }
        self.learn_recipe(id, pr, r);
        self.bags_changed(id);
    }

    /// The profession an NPC trains, and the last rank it teaches, if the world has them.
    fn trainer_of(&self, m: i64) -> Option<(Arc<Profession>, usize)> {
        let t = self.mob_of(m)?.placing.trains.as_ref()?;
        let pr = self.crafts.world.professions.get(&t.profession)?;
        Some((pr.clone(), pr.rank_at(&t.up_to)?))
    }

    /// Whether an NPC trains a profession the world has.
    pub(crate) fn trains(&self, m: i64) -> bool {
        self.trainer_of(m).is_some()
    }

    /// What a player says to have an NPC train it.
    pub(crate) fn train_text(&self, m: i64) -> String {
        let name = self
            .trainer_of(m)
            .map(|(p, _)| p.name.to_lowercase())
            .unwrap_or_default();
        format!("Train me in {name}.")
    }

    /// Opens an NPC's training in a player's talk with it.
    pub(crate) fn open_training(&mut self, id: i64, m: i64) {
        let Some((pr, up_to)) = self.trainer_of(m) else {
            self.answer(id, "error", "They have nothing to teach.");
            self.end_talk(id);
            return;
        };
        if let Some(t) = self.lore_mut(id).talk.as_mut() {
            t.training = true;
        }
        self.send_training(id, m, &pr, up_to);
    }

    fn send_training(&mut self, id: i64, m: i64, pr: &Profession, up_to: usize) {
        let k = self.crafter(id).and_then(|c| c.known.get(&pr.id)).cloned();
        let at = k.as_ref().and_then(|k| pr.rank_at(&k.rank));
        let ranks = pr.ranks[..=up_to]
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let (_, why, by) = self.can_learn(id, pr, i);
                TrainerRank {
                    name: r.name.clone(),
                    max: r.max,
                    level: r.level,
                    cost: r.cost,
                    known: at.is_some_and(|a| a >= i),
                    why,
                    blocked_by: by.into(),
                }
            })
            .collect();
        let recipes = pr
            .recipes
            .iter()
            .filter_map(|r| {
                let cost = r.cost?; // without, only recipe items and quests teach it
                let (_, why, by) = self.can_learn_recipe(id, pr, r);
                Some(TrainerRecipe {
                    id: r.id.clone(),
                    name: self.recipe_name(r),
                    learn: r.learn,
                    cost,
                    known: k.as_ref().is_some_and(|k| k.recipes.contains(&r.id)),
                    why,
                    blocked_by: by.into(),
                })
            })
            .collect();
        let msg = TrainerFromServer {
            npc: m,
            profession: pr.id.clone(),
            name: pr.name.clone(),
            skill: k.map_or(0, |k| k.skill),
            ranks,
            recipes,
        };
        self.send(id, &ServerMessage::Trainer(msg));
    }

    /// Whether a player can learn a profession's rank `i` now, why not, and what's in the way, as
    /// a trainer's rank's blockedBy says (level, cost, or other; empty when it's known).
    fn can_learn(&self, id: i64, pr: &Profession, i: usize) -> (bool, String, &'static str) {
        let r = &pr.ranks[i];
        let k = self.crafter(id).and_then(|c| c.known.get(&pr.id));
        let at = k.and_then(|k| pr.rank_at(&k.rank));
        let level = self
            .units
            .get(&id)
            .and_then(|u| u.fighter.as_ref())
            .map_or(1, |f| f.level.max(1));
        if at.is_some_and(|a| i <= a) {
            return (false, "You know it.".into(), "");
        }
        let next = at.map_or(0, |a| a + 1);
        if i > next {
            return (false, format!("Learn {} first.", pr.ranks[i - 1].name), "other");
        }
        if k.is_none() && pr.kind == "primary" && self.primaries(id) >= MAX_PRIMARY {
            let why = format!("You can have {MAX_PRIMARY} primary professions. Unlearn one first.");
            return (false, why, "other");
        }
        if let (Some(k), Some(a)) = (k, at)
            && k.skill < pr.ranks[a].max - RANK_GAP
        {
            return (
                false,
                format!("Needs {} skill.", pr.ranks[a].max - RANK_GAP),
                "other",
            );
        }
        if let Some(need) = &r.requires_standing
            && !self.has_standing(id, &need.faction, &need.standing)
        {
            return (
                false,
                format!("Needs {}.", self.standing_words(&need.faction, &need.standing)),
                "other",
            );
        }
        if level < r.level {
            return (false, format!("Needs level {}.", r.level), "level");
        }
        if self.bags(id).gold < r.cost {
            return (false, "You can't afford it.".into(), "cost");
        }
        (true, String::new(), "")
    }

    /// How many primary professions a player has that the world has.
    fn primaries(&self, id: i64) -> usize {
        let w = &self.crafts.world;
        self.crafter(id).map_or(0, |c| {
            c.known
                .keys()
                .filter(|p| w.professions.get(*p).is_some_and(|p| p.kind == "primary"))
                .count()
        })
    }

    /// Learns a rank, or a recipe, from the trainer a player has training open with (train).
    pub fn train(&mut self, id: i64, npc: i64, rank: &str, recipe: &str) {
        if !self.present(id) {
            return;
        }
        let Some(t) = self.lore(id).talk.filter(|t| t.npc == npc && t.training) else {
            return;
        };
        let continent = self
            .units
            .get(&id)
            .map(|u| u.body.continent.clone())
            .unwrap_or_default();
        if t.npc == 0 || self.mob(npc, &continent).is_none() || self.talk_over(id, npc) {
            self.end_talk(id);
            return;
        }
        let trainer = self.trainer_of(npc);
        if let Some((pr, up_to)) = &trainer
            && !recipe.is_empty()
        {
            self.train_recipe(id, npc, pr, *up_to, recipe);
            return;
        }
        let Some((pr, up_to)) = trainer else {
            self.answer(id, "error", "They don't teach that.");
            return;
        };
        let Some(i) = pr.rank_at(rank).filter(|i| *i <= up_to) else {
            self.answer(id, "error", "They don't teach that.");
            return;
        };
        let (ok, why, _) = self.can_learn(id, &pr, i);
        if !ok {
            self.answer(id, "error", &why);
            return;
        }
        if let Some(b) = self.loot.bags.get_mut(&id) {
            b.gold -= pr.ranks[i].cost;
        }
        let c = self.crafter_mut(id);
        let k = c.known.entry(pr.id.clone()).or_insert_with(|| Known {
            skill: 1,
            // its starter recipes
            recipes: pr
                .recipes
                .iter()
                .filter(|r| r.learn <= 1 && r.cost.is_none())
                .map(|r| r.id.clone())
                .collect(),
            ..Known::default()
        });
        k.rank = pr.ranks[i].name.clone();
        let text = format!("You've learned {} {}.", k.rank, pr.name);
        self.save_profession(id, &pr.id);
        self.bags_changed(id);
        self.answer(id, "reply", &text);
        self.send_professions(id);
        self.send_training(id, npc, &pr, up_to);
    }

    /// Learns a recipe a trainer teaches for its cost.
    fn train_recipe(&mut self, id: i64, npc: i64, pr: &Profession, up_to: usize, recipe: &str) {
        let Some(r) = pr.recipes.iter().find(|r| r.id == recipe && r.cost.is_some()) else {
            self.answer(id, "error", "They don't teach that.");
            return;
        };
        let (ok, why, _) = self.can_learn_recipe(id, pr, r);
        if !ok {
            self.answer(id, "error", &why);
            return;
        }
        if let Some(b) = self.loot.bags.get_mut(&id) {
            b.gold -= r.cost.unwrap_or(0);
        }
        self.learn_recipe(id, pr, r);
        self.bags_changed(id);
        self.send_training(id, npc, pr, up_to);
    }

    /// Gives up a profession for good (unlearn).
    pub fn unlearn(&mut self, id: i64, profession: &str) {
        if !self.present(id) {
            return;
        }
        if self.crafter_mut(id).known.remove(profession).is_none() {
            self.answer(id, "error", "You don't have that profession.");
            return;
        }
        self.state.save_profession(id, profession, None);
        let crafting_it = self
            .lore(id)
            .using
            .as_ref()
            .and_then(|u| u.craft.as_ref())
            .is_some_and(|j| j.profession == profession);
        if crafting_it {
            self.stop_using(id);
        }
        let c = self.crafter_mut(id);
        if c.crafting == profession {
            c.crafting.clear();
        }
        let name = self.profession_name(profession);
        self.answer(id, "reply", &format!("You've unlearned {name}."));
        self.send_professions(id);
        self.send_bags(id); // its recipe items' tooltips change
        if let Some(t) = self.lore(id).talk.filter(|t| t.training)
            && let Some((pr, up_to)) = self.trainer_of(t.npc)
        {
            self.send_training(id, t.npc, &pr, up_to);
        }
    }

    /// Raises a player's skill in a profession by 1 `chance` of the time, up to its rank's most.
    pub(crate) fn raise_skill(&mut self, id: i64, pr: &Profession, chance: f64) {
        let roll = (self.roll)();
        let Some(k) = self.crafter_mut(id).known.get_mut(&pr.id) else {
            return;
        };
        let Some(i) = pr.rank_at(&k.rank) else { return };
        if k.skill >= pr.ranks[i].max || roll >= chance {
            return;
        }
        k.skill += 1;
        let text = format!("Your skill in {} has increased to {}.", pr.name, k.skill);
        self.save_profession(id, &pr.id);
        self.answer(id, "reply", &text);
        self.send_professions(id);
    }
}

/// A length of time in whole hours, or minutes under one, or seconds under a minute, rounded
/// down: "3 hours", "1 minute", "40 seconds".
pub fn duration_words(d: Duration) -> String {
    let plural = |n: i64, unit: &str| {
        if n == 1 {
            format!("1 {unit}")
        } else {
            format!("{n} {unit}s")
        }
    };
    let secs = d / SECOND;
    if secs >= 3600 {
        plural(secs / 3600, "hour")
    } else if secs >= 60 {
        plural(secs / 60, "minute")
    } else {
        plural(secs.max(1), "second")
    }
}

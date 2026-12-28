//! What a world's people know of each player (game.go's Player quests, standings and talk): the
//! world's quests, dialogues, factions and areas (`QuestWorld`), and each player's quests, its
//! standing with each faction it's met and its talk with an NPC or a placed object.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use wanderdelve_protocol::messages::{FlagsFromServer, ServerMessage};
use wanderdelve_protocol::rails::{QuestProgress, Standing};
use wanderdelve_world::areas::Area;
use wanderdelve_world::dialogues::Dialogue;
use wanderdelve_world::factions::{Faction, clamp_points};
use wanderdelve_world::quests::{
    Drop, KIND_PREFIX, Objective, POOL_PREFIX, Quest, QuestObject, Quests, there,
};

use crate::Time;
use crate::combat::Combat;
use crate::state::CombatState;

/// Among a quest's saved objectives, marks a repeatable quest you're on again as finished
/// before, so quests that come after it stay open.
pub const DONE_KEY: &str = "done:";
/// Among a quest's saved objectives, when a quest with a time limit fails, in Unix seconds, so
/// its time runs on while you're away.
pub const UNTIL_KEY: &str = "until:";
/// When a daily quest was last handed in, in Unix seconds, kept with its completion.
pub const DAILY_KEY: &str = "dailyAt:";
/// Starts the key of an object used for a quest, used:<object key>.
pub const USED_PREFIX: &str = "used:";

/// The parts of a world quests, talk and reputation read.
#[derive(Debug, Clone, Default)]
pub struct QuestWorld {
    pub quests: Quests,
    pub dialogues: BTreeMap<String, Dialogue>,
    /// In the world's order.
    pub factions: Vec<Faction>,
    pub areas: BTreeMap<String, Vec<Area>>,
    /// The placed objects quests use, and quests' pools' objects, by continent.
    pub objects: BTreeMap<String, Vec<QuestObject>>,
    /// The hour UTC each day's daily quests open again.
    pub daily_reset: u32,
}

impl QuestWorld {
    pub fn faction(&self, id: &str) -> Option<&Faction> {
        self.factions.iter().find(|f| f.id == id)
    }

    pub fn area(&self, continent: &str, id: &str) -> Option<&Area> {
        self.areas.get(continent)?.iter().find(|a| a.id == id)
    }

    /// The outline an entry of a quest's objective's map areas shows: its own, an area's by its id,
    /// or with "pool:<id>" one round that pool's spots. None for one naming what isn't there.
    pub fn map_outline(&self, q: &Quest, entry: &serde_json::Value) -> Option<Vec<[f64; 2]>> {
        let points = match entry.as_str() {
            None => serde_json::from_value(entry.clone()).ok()?,
            Some(id) => match id.strip_prefix(wanderdelve_world::quests::POOL_PREFIX) {
                Some(pool) => q.object_pool(pool)?.outline(),
                None => self.area(&q.continent, id)?.points.clone(),
            },
        };
        (points.len() >= 3).then_some(points)
    }

    /// The objects of one of a quest's pools.
    pub fn pool_objects(&self, q: &Quest, id: &str) -> Vec<QuestObject> {
        let r = q.pool_ref(id);
        self.objects
            .get(&q.continent)
            .into_iter()
            .flatten()
            .filter(|o| o.pool == r)
            .cloned()
            .collect()
    }

    /// The objects on a quest's continent that one of its drops comes from.
    pub fn objects_for(&self, q: &Quest, d: &Drop) -> Vec<QuestObject> {
        if !d.pool.is_empty() {
            return self.pool_objects(q, &d.pool);
        }
        let area = self.area(&q.continent, &d.area);
        self.objects
            .get(&q.continent)
            .into_iter()
            .flatten()
            .filter(|o| o.pool.is_empty())
            .filter(|o| {
                (!d.object.is_empty() && o.id == d.object)
                    || (!d.object_kind.is_empty()
                        && o.r#type == d.object_kind
                        && area.is_some_and(|a| a.holds(o.x, o.z)))
            })
            .cloned()
            .collect()
    }

    /// The objects an objective's `use` names: a placed object by id, any of one of the quest's
    /// pools, or with kind:<type>, any placed object of that type in the objective's area.
    pub fn used_by(&self, q: &Quest, o: &Objective) -> Vec<QuestObject> {
        if let Some(id) = o.r#use.strip_prefix(POOL_PREFIX) {
            return self.pool_objects(q, id);
        }
        if let Some(kind) = o.r#use.strip_prefix(KIND_PREFIX) {
            let d = Drop {
                object_kind: kind.to_string(),
                area: o.area.clone(),
                ..Drop::default()
            };
            return self.objects_for(q, &d);
        }
        if o.r#use.is_empty() {
            return Vec::new();
        }
        let (c, id) = there(&q.continent, &o.r#use);
        self.object_named(c, id).cloned().into_iter().collect()
    }

    /// Whether any quest's objective names a placed object: to use, to act at, or for its items
    /// to drop from.
    pub fn pointed_at(&self, object: &QuestObject) -> bool {
        self.quests.by_id.values().any(|q| {
            q.objectives.iter().any(|o| {
                self.used_by(q, o)
                    .iter()
                    .any(|u| u.key() == object.key() && u.pool == object.pool)
                    || o.drops.iter().any(|d| {
                        self.objects_for(q, d)
                            .iter()
                            .any(|u| u.key() == object.key() && u.pool == object.pool)
                    })
                    || o.act
                        .iter()
                        .any(|a| !a.object.is_empty() && there(&q.continent, &a.object).1 == object.id)
            })
        })
    }

    /// The placed objects of a type within `reach` of (x, z) on a continent.
    pub fn objects_near(&self, continent: &str, kind: &str, x: f64, z: f64, reach: f64) -> Vec<&QuestObject> {
        self.objects
            .get(continent)
            .into_iter()
            .flatten()
            .filter(|o| o.pool.is_empty() && o.r#type == kind && (o.x - x).hypot(o.z - z) <= reach)
            .collect()
    }

    /// The placed object with an id on a continent.
    pub fn object_named(&self, continent: &str, id: &str) -> Option<&QuestObject> {
        self.objects
            .get(continent)?
            .iter()
            .find(|o| o.id == id && o.pool.is_empty())
    }
}

/// A quest a character is on or has finished. `have` counts objectives by their key.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct QuestState {
    pub have: BTreeMap<String, i64>,
    pub completed: bool,
    /// Stays in the log, counting nothing, until it's abandoned.
    pub failed: bool,
}

impl QuestState {
    /// Whether it can still make progress.
    pub fn open(&self) -> bool {
        !self.completed && !self.failed
    }

    pub fn have(&self, key: &str) -> i64 {
        self.have.get(key).copied().unwrap_or(0)
    }
}

/// A player's standing with a faction it's met.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Met {
    pub points: i64,
    pub at_war: bool,
    pub inactive: bool,
    pub watched: bool,
}

/// A player's talk with an NPC, or its dealings with a placed object's quests.
#[derive(Debug, Clone, Default)]
pub struct Talking {
    /// The NPC, or 0 for an object.
    pub npc: i64,
    /// The object it's dealing with instead, and its continent.
    pub object: Option<QuestObject>,
    pub continent: String,
    /// The NPC's dialogue, by id, if it has one.
    pub dialogue: String,
    /// Its shop is open, so you can buy and sell.
    pub shopping: bool,
    /// Its training is open, so you can learn from it.
    pub training: bool,
}

/// An object a player's busy using, a node or body it's gathering from, or a recipe it's making.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Using {
    /// The object's, node's or body's key; none for a craft.
    pub key: String,
    pub until: Time,
    /// What it's making, when it's crafting.
    pub craft: Option<crate::professions::CraftJob>,
    /// It's gathering from a node or skinning a body, which being hurt stops: `health` is the
    /// most it's had since it began.
    pub gather: bool,
    pub health: f64,
    /// It's climbing a ladder, which being hurt stops too, and where that puts it.
    pub climb: Option<crate::climbing::Climb>,
}

/// What the world's people know of a player.
#[derive(Debug, Clone, Default)]
pub struct Lore {
    pub quests: BTreeMap<String, QuestState>,
    pub standings: BTreeMap<String, Met>,
    /// The flags it has, by id, shared with what asks about them as it moves.
    pub flags: Arc<BTreeSet<String>>,
    pub talk: Option<Talking>,
    /// When it was last told a faction keeps it out.
    pub kept_out_at: Time,
    /// What it's busy using, gathering or making, and when it's done.
    pub using: Option<Using>,
    /// Objects used up for it till a time, by key, for quests whose objects come back.
    pub used_till: BTreeMap<String, Time>,
    /// The items its quests wanted when its bags were last sent, to tell when that changes.
    pub wanted_sent: String,
    /// The order each quest pool's objects show to it in, by the pool's ref.
    pub pool_order: BTreeMap<String, Vec<usize>>,
}

impl Lore {
    /// Whether it's finished a quest, at least once for a repeatable one.
    pub fn finished(&self, id: &str) -> bool {
        self.quests
            .get(id)
            .is_some_and(|s| s.completed || s.have(DONE_KEY) > 0)
    }

    /// Whether it has a quest in its log: on it and not handed in.
    pub fn in_log(&self, id: &str) -> bool {
        self.quests.get(id).is_some_and(|s| !s.completed)
    }
}

/// The world's people and what they know of each player.
#[derive(Default)]
pub struct LoreState {
    pub world: Arc<QuestWorld>,
    pub players: BTreeMap<i64, Lore>,
}

impl<S: CombatState> Combat<S> {
    /// Gives combat the world's quests, dialogues, factions and areas.
    pub fn set_quest_world(&mut self, world: Arc<QuestWorld>) {
        self.lore.world = world;
    }

    pub fn quest_world(&self) -> Arc<QuestWorld> {
        self.lore.world.clone()
    }

    /// What the world's people know of a player.
    pub fn lore(&self, id: i64) -> Lore {
        self.lore.players.get(&id).cloned().unwrap_or_default()
    }

    /// Whether a player's busy using an object, gathering or making something.
    pub fn is_using(&self, id: i64) -> bool {
        self.lore.players.get(&id).is_some_and(|l| l.using.is_some())
    }

    pub(crate) fn lore_mut(&mut self, id: i64) -> &mut Lore {
        self.lore.players.entry(id).or_default()
    }

    /// Reads what a character's on and its standings as it enters, before add_player, dropping
    /// quests the world no longer has, progress on objectives that have changed, and factions it
    /// hasn't got (startQuests, standingsFrom). A player still in keeps what it has.
    pub fn set_lore(&mut self, id: i64, quests: &[QuestProgress], standings: &[Standing], flags: &[String]) {
        let w = self.lore.world.clone();
        let mut lore = Lore {
            flags: Arc::new(flags.iter().cloned().collect()),
            ..Lore::default()
        };
        for saved in quests {
            if saved.completed {
                let mut state = QuestState {
                    completed: true,
                    ..QuestState::default()
                };
                if let Some(at) = saved.objectives.get(DAILY_KEY) {
                    state.have.insert(DAILY_KEY.into(), *at);
                }
                lore.quests.insert(saved.quest.clone(), state);
                continue;
            }
            let Some(q) = w.quests.get(&saved.quest) else {
                self.state.save_quest(id, &saved.quest, None);
                continue;
            };
            let mut state = QuestState {
                failed: saved.failed,
                ..QuestState::default()
            };
            for o in &q.objectives {
                if let Some(n) = saved.objectives.get(&o.key()) {
                    state.have.insert(o.key(), (*n).min(o.need()));
                }
            }
            // Objects used for an objective that's changed counted toward progress that's
            // dropped, so they're dropped too, or they'd stay used up for nothing.
            let kept_key = |k: &str| k == DONE_KEY || k == UNTIL_KEY;
            let changed = saved
                .objectives
                .keys()
                .any(|k| !state.have.contains_key(k) && !k.starts_with(USED_PREFIX) && !kept_key(k));
            for (k, n) in &saved.objectives {
                if (k.starts_with(USED_PREFIX) && !changed) || kept_key(k) {
                    state.have.insert(k.clone(), *n);
                }
            }
            lore.quests.insert(saved.quest.clone(), state);
        }
        for st in standings {
            if w.faction(&st.faction).is_some() {
                lore.standings.insert(
                    st.faction.clone(),
                    Met {
                        points: clamp_points(st.points),
                        at_war: st.at_war,
                        inactive: st.inactive,
                        watched: st.watched,
                    },
                );
            }
        }
        self.lore.players.insert(id, lore);
    }

    /// Keeps where a player is with a quest.
    pub(crate) fn save_quest(&mut self, id: i64, quest: &str) {
        let Some(state) = self.lore.players.get(&id).and_then(|l| l.quests.get(quest)) else {
            return;
        };
        let p = QuestProgress {
            quest: quest.to_string(),
            objectives: state.have.clone(),
            completed: state.completed,
            failed: state.failed,
        };
        self.state.save_quest(id, quest, Some(&p));
    }

    /// Keeps a player's standing with a faction.
    pub(crate) fn save_standing(&mut self, id: i64, faction: &str) {
        let Some(st) = self
            .lore
            .players
            .get(&id)
            .and_then(|l| l.standings.get(faction))
            .copied()
        else {
            return;
        };
        let s = Standing {
            faction: faction.to_string(),
            points: st.points,
            at_war: st.at_war,
            inactive: st.inactive,
            watched: st.watched,
        };
        self.state.save_standing(id, &s);
    }

    /// The flags a player has.
    /// Its place's switches on and units fighting among them, as flags (switches.rs).
    pub fn flags(&self, id: i64) -> Arc<BTreeSet<String>> {
        let own = self
            .lore
            .players
            .get(&id)
            .map(|l| l.flags.clone())
            .unwrap_or_default();
        let place = self
            .units
            .get(&id)
            .map(|u| self.place_flags(&u.body.continent))
            .unwrap_or_default();
        if place.is_empty() {
            return own;
        }
        let mut all = (*own).clone();
        all.extend(place);
        Arc::new(all)
    }

    /// Gives a player flag `flag`, or with `on` false takes it away, and keeps it. Says whether
    /// that changed anything.
    pub fn set_flag(&mut self, id: i64, flag: &str, on: bool) -> bool {
        let flags = Arc::make_mut(&mut self.lore_mut(id).flags);
        let changed = if on {
            flags.insert(flag.to_string())
        } else {
            flags.remove(flag)
        };
        if changed {
            self.state.save_flag(id, flag, on);
            self.send_flags(id);
        }
        changed
    }

    /// Tells a player entering the flags it has; it starts with none.
    pub fn greet_flags(&mut self, id: i64) {
        if !self.flags(id).is_empty() {
            self.send_flags(id);
        }
    }

    /// Tells a player the flags it has.
    pub fn send_flags(&mut self, id: i64) {
        let flags = self.flags(id).iter().cloned().collect();
        self.send(id, &ServerMessage::Flags(FlagsFromServer { flags }));
    }
}

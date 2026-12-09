//! What a world's people know of each player (game.go's Player quests, standings and talk): the
//! world's quests, dialogues, factions and areas (`QuestWorld`), and each player's quests, its
//! standing with each faction it's met and its talk with an NPC or a placed object.

use std::collections::BTreeMap;
use std::sync::Arc;

use wanderdelve_protocol::rails::{QuestProgress, Standing};
use wanderdelve_world::areas::Area;
use wanderdelve_world::dialogues::Dialogue;
use wanderdelve_world::factions::{Faction, clamp_points};
use wanderdelve_world::quests::{QuestObject, Quests};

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

/// What the world's people know of a player.
#[derive(Debug, Clone, Default)]
pub struct Lore {
    pub quests: BTreeMap<String, QuestState>,
    pub standings: BTreeMap<String, Met>,
    pub talk: Option<Talking>,
    /// When it was last told a faction keeps it out.
    pub kept_out_at: Time,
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

    pub(crate) fn lore_mut(&mut self, id: i64) -> &mut Lore {
        self.lore.players.entry(id).or_default()
    }

    /// Reads what a character's on and its standings as it enters, before add_player, dropping
    /// quests the world no longer has, progress on objectives that have changed, and factions it
    /// hasn't got (startQuests, standingsFrom). A player still in keeps what it has.
    pub fn set_lore(&mut self, id: i64, quests: &[QuestProgress], standings: &[Standing]) {
        let w = self.lore.world.clone();
        let mut lore = Lore::default();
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
}

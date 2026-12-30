//! Marks over targets: the numbers 1 to 9 for a kill order, the leader's attack order, and
//! symbols for players to talk with. A party shares its marks, and a player in no party has marks
//! of their own. Each mark is over one target at a time, and each target has one mark at most. A
//! mark goes when its target dies or goes, and a party's go when it ends.

use std::collections::BTreeMap;

use wanderdelve_protocol::messages::{MarksFromServer, ServerMessage, TargetMark};

use super::Game;

/// Every mark, in the order they're listed: the kill order, the leader's attack order, then the
/// symbols.
pub const MARKS: [&str; 16] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "attack", "skull", "cross", "star", "ring", "moon", "flame",
];

/// The symbols, which each of a party's hirelings takes one of to keep crowd-controlled.
pub const SYMBOLS: [&str; 6] = ["skull", "cross", "star", "ring", "moon", "flame"];

/// The mark only a party's leader can set.
pub const ATTACK: &str = "attack";

/// The marks, by whom they're shared among: a party by its number, a player alone by the negative
/// of their id. What each player was last told, by id.
#[derive(Default)]
pub(crate) struct Marks {
    sets: BTreeMap<i64, BTreeMap<String, i64>>,
    told: BTreeMap<i64, Vec<TargetMark>>,
}

impl Game {
    /// Whom a player's marks are shared among: their party's number, or the negative of their id.
    fn marks_key(&self, id: i64) -> i64 {
        self.combat.state.parties.of.get(&id).copied().unwrap_or(-id)
    }

    /// Puts `mark` over `target` for a player's party, as client.mark asks.
    pub(super) fn mark(&mut self, id: i64, target: i64, mark: &str) {
        if let Err(why) = self.set_mark(id, target, mark) {
            self.answer(id, "error", why);
        }
        self.tell_marks();
    }

    fn set_mark(&mut self, id: i64, target: i64, mark: &str) -> Result<(), &'static str> {
        let key = self.marks_key(id);
        if mark.is_empty() {
            let set = self.marks.sets.entry(key).or_default();
            if target == 0 {
                set.clear();
            } else {
                set.retain(|_, t| *t != target);
            }
            return Ok(());
        }
        if !MARKS.contains(&mark) {
            return Err("There's no such mark.");
        }
        if mark == ATTACK && self.party(id).is_some_and(|pt| pt.leader != id) {
            return Err("Only your party's leader can order an attack.");
        }
        if !self.markable(target) {
            return Err("You can't mark that.");
        }
        let set = self.marks.sets.entry(key).or_default();
        set.retain(|_, t| *t != target);
        set.insert(mark.to_string(), target);
        Ok(())
    }

    /// The marks party `n` shares, each with its target, by mark.
    pub(super) fn party_marks(&self, n: i64) -> BTreeMap<String, i64> {
        self.marks.sets.get(&n).cloned().unwrap_or_default()
    }

    /// Whether `target` is there and alive, to be marked.
    fn markable(&self, target: i64) -> bool {
        let Some(u) = self.combat.get(target) else {
            return false;
        };
        if u.player {
            self.player(target).is_some_and(|p| !p.dead && !p.ghost)
        } else {
            !u.body.dead
        }
    }

    /// Clears the marks of parties that have ended and of players who've joined one or left the
    /// game, and those over targets that have died or gone, then tells each player their marks
    /// where they've changed, as the game ticks.
    pub(super) fn tell_marks(&mut self) {
        let parties = &self.combat.state.parties.list;
        let players = &self.social.players;
        let of = &self.combat.state.parties.of;
        self.marks.sets.retain(|key, set| {
            let kept = if *key > 0 {
                parties.contains_key(key)
            } else {
                players.contains_key(&-key) && !of.contains_key(&-key)
            };
            kept && !set.is_empty()
        });
        let sets = std::mem::take(&mut self.marks.sets);
        self.marks.sets = sets
            .into_iter()
            .map(|(key, mut set)| {
                set.retain(|_, t| self.markable(*t));
                (key, set)
            })
            .filter(|(_, set)| !set.is_empty())
            .collect();
        self.marks.told.retain(|id, _| players.contains_key(id));
        let ids: Vec<i64> = self.social.players.keys().copied().collect();
        for id in ids {
            let marks: Vec<TargetMark> = self
                .marks
                .sets
                .get(&self.marks_key(id))
                .map(|set| {
                    MARKS
                        .iter()
                        .filter_map(|m| {
                            set.get(*m).map(|t| TargetMark {
                                mark: m.to_string(),
                                target: *t,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            let told = self.marks.told.get(&id).map_or(&[][..], |t| t.as_slice());
            if told == marks.as_slice() {
                continue;
            }
            self.send(
                id,
                &ServerMessage::Marks(MarksFromServer { marks: marks.clone() }),
            );
            self.marks.told.insert(id, marks);
        }
    }
}

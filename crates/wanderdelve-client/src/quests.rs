//! Your quests, as the server says them: those you're on and those you've finished, what each NPC
//! shows over its head for you, the quest you're looking at, and the moments an objective's done.

use std::collections::{BTreeMap, BTreeSet};

use wanderdelve_protocol::messages::{QuestEntry, QuestFromServer, QuestMark, ServerMessage};

/// How long an objective's moment shows, in seconds.
pub const MOMENT_S: f64 = 4.0;

/// A moment to show: the quest's name, what's done, and till when, in the scene's seconds.
#[derive(Debug, Clone, PartialEq)]
pub struct Moment {
    pub name: String,
    pub text: String,
    pub until: f64,
}

#[derive(Debug, Default)]
pub struct Quests {
    pub log: Vec<QuestEntry>,
    pub finished: BTreeSet<String>,
    /// What each NPC shows over its head for you, by its id.
    pub marks: BTreeMap<i64, QuestMark>,
    /// The quest you're looking at, as an NPC, an object or an item tells it.
    pub open: Option<QuestFromServer>,
    pub moments: Vec<Moment>,
}

impl Quests {
    /// Takes in what the server said, at `now` in seconds.
    pub fn hear(&mut self, message: &ServerMessage, now: f64) {
        match message {
            ServerMessage::QuestLog(m) => {
                self.log = m.quests.clone();
                self.finished = m.finished.iter().cloned().collect();
            }
            ServerMessage::QuestMarks(m) => {
                self.marks = m.marks.iter().map(|k| (k.npc, k.clone())).collect();
            }
            ServerMessage::Quest(m) => self.open = Some(m.clone()),
            ServerMessage::QuestMoment(m) => self.moments.push(Moment {
                name: m.name.clone(),
                text: m.text.clone(),
                until: now + MOMENT_S,
            }),
            _ => {}
        }
    }

    /// Whether quest `id` is in your log.
    pub fn in_log(&self, id: &str) -> bool {
        self.log.iter().any(|q| q.id == id)
    }

    /// The moments still showing at `now`.
    pub fn moments_at(&mut self, now: f64) -> &[Moment] {
        self.moments.retain(|m| m.until > now);
        &self.moments
    }
}

/// An objective as the log and tracker say it: `Wolf pelts: 3/5`.
pub fn objective_line(text: &str, have: i64, need: i64) -> String {
    if need > 1 {
        format!("{text}: {}/{need}", have.min(need))
    } else {
        text.to_string()
    }
}

/// What a quest's state says, beside its name in a talk.
pub fn state_words(state: &str) -> &'static str {
    match state {
        "ready" | "repeatReady" => "ready to hand in",
        "active" => "under way",
        _ => "new",
    }
}

/// The mark over an NPC's head: `!` for a quest to give, `?` for one to take, grey while it's
/// still under way, blue for a repeatable one, or none.
pub fn mark_of(mark: &str) -> Option<(&'static str, egui::Color32)> {
    let yellow = egui::Color32::from_rgb(0xff, 0xd3, 0x4d);
    let blue = egui::Color32::from_rgb(0x5a, 0xb4, 0xff);
    let grey = egui::Color32::from_rgb(0xa8, 0xa8, 0xa8);
    match mark {
        "offer" => Some(("!", yellow)),
        "ready" => Some(("?", yellow)),
        "repeat" => Some(("!", blue)),
        "repeatReady" => Some(("?", blue)),
        "active" => Some(("?", grey)),
        _ => None,
    }
}

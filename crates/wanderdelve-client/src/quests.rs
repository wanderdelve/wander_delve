//! Your quests, as the server says them: those you're on and those you've finished, what each NPC
//! shows over its head for you, the quest you're looking at, and the moments an objective's done.

use std::collections::{BTreeMap, BTreeSet};

use wanderdelve_protocol::messages::{QuestEntry, QuestFromServer, QuestMark, ServerMessage};

/// How long an objective's moment shows, in seconds.
pub const MOMENT_S: f64 = 4.0;
/// How long a line of progress shows, in seconds, and how many show at once.
pub const PROGRESS_S: f64 = 3.0;
const PROGRESS_LINES: usize = 4;

/// A line of progress on a quest, for a phone with no tracker showing: an objective that rose,
/// a quest ready to hand in, or one failed; and till when it shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    pub text: String,
    pub failed: bool,
    pub until: f64,
}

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
    /// The latest lines of progress, oldest first.
    pub progress: Vec<Progress>,
}

impl Quests {
    /// Takes in what the server said, at `now` in seconds.
    pub fn hear(&mut self, message: &ServerMessage, now: f64) {
        match message {
            ServerMessage::QuestLog(m) => {
                for (text, failed) in progressed(&self.log, &m.quests) {
                    self.progress.push(Progress {
                        text,
                        failed,
                        until: now + PROGRESS_S,
                    });
                }
                let over = self.progress.len().saturating_sub(PROGRESS_LINES);
                self.progress.drain(..over);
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

    /// The lines of progress still showing at `now`.
    pub fn progress_at(&mut self, now: f64) -> &[Progress] {
        self.progress.retain(|p| p.until > now);
        &self.progress
    }

    /// The moments still showing at `now`.
    pub fn moments_at(&mut self, now: f64) -> &[Moment] {
        self.moments.retain(|m| m.until > now);
        &self.moments
    }
}

/// What's moved on between quest log `was` and `now`, each with whether it's a failure: each
/// objective that rose, then a quest become ready to hand in, or failed. Quests new to the log
/// say nothing.
pub fn progressed(was: &[QuestEntry], now: &[QuestEntry]) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    for q in now {
        let Some(old) = was.iter().find(|o| o.id == q.id) else {
            continue;
        };
        if q.failed && !old.failed {
            out.push((format!("Quest failed: {}", q.name), true));
            continue;
        }
        for o in &q.objectives {
            let had = old
                .objectives
                .iter()
                .find(|p| p.text == o.text)
                .map_or(0, |p| p.have);
            if o.have > had {
                out.push((objective_line(&o.text, o.have, o.need), false));
            }
        }
        if q.ready && !old.ready {
            out.push((format!("{} is ready to hand in.", q.name), false));
        }
    }
    out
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

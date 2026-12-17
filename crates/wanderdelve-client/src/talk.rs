//! Talking to an NPC, which play walks itself, so nothing waits on the server: each NPC comes with
//! what its talk needs (its `talk`), its dialogue is a world file, and its quests for you come with
//! its quest mark. Starting a talk asks the server, which checks you can and faces the NPC to you.
//! Clicking an NPC within reach, or the Talk button with it targeted, starts a talk. Choosing a
//! line goes on to the next at once. What changes something, as opening a shop or
//! training, your mail, making an NPC your home or being restored, asks the server too (`talkDo`).
//! The lines and choices your quests open are the server's own rules (`DialogueWhen`).

use std::collections::BTreeMap;

use wanderdelve_protocol::messages::{
    Character, ClientMessage, NpcQuest, NpcTalk, TalkDoFromClient, TalkFromClient,
};
use wanderdelve_world::dialogues::{Dialogue, DialogueChoice, DialogueWhen};

use crate::quests::Quests;

/// How near an NPC you have to be to talk to it, in feet.
pub const TALK_REACH_FT: f64 = 20.0;

/// Whether you can talk to `c` from `at`: a living NPC that talks, within reach.
pub fn can_talk(c: &Character, at: [f64; 3]) -> bool {
    c.talk.is_some() && !c.dead && (c.at[0] - at[0]).hypot(c.at[2] - at[2]) <= TALK_REACH_FT
}

/// Whether all of a `when` holds of your quests.
pub fn holds(when: &DialogueWhen, quests: &Quests) -> bool {
    when.finished.iter().all(|id| quests.finished.contains(id))
        && when.not_finished.iter().all(|id| !quests.finished.contains(id))
        && when.in_log.iter().all(|id| quests.in_log(id))
        && when.not_in_log.iter().all(|id| !quests.in_log(id))
}

/// The line a dialogue starts at for you: its first opening whose `when` holds, or its start.
pub fn opening<'a>(dialogue: &'a Dialogue, quests: &Quests) -> &'a str {
    dialogue
        .openings
        .iter()
        .find(|o| holds(&o.when, quests))
        .map_or(dialogue.start.as_str(), |o| o.line.as_str())
}

/// What a choice in a talk does.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    /// Goes on to a dialogue's line, restoring you first when it says.
    Line(DialogueChoice),
    /// Asks the NPC to do what it offers: vendor, train, mail or home.
    Offer(String),
}

/// A choice as the talk shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub text: String,
    pub act: Act,
}

/// A talk under way.
#[derive(Debug, Clone)]
pub struct Talking {
    pub npc: i64,
    pub name: String,
    talk: NpcTalk,
    dialogue: Option<Dialogue>,
    /// The dialogue's line it's on, or what an NPC with none said.
    line: String,
    said: String,
    /// Whether its window shows: a shop or training it opened hides it.
    pub shown: bool,
}

impl Talking {
    /// Starts talking to `npc`, if it talks, giving the talk and what to send: `talk`, and with no
    /// dialogue and only one thing on offer and no quests, asking for that at once. `pick(n)` is a
    /// whole number under n, at random, for what it says.
    pub fn start(
        npc: &Character,
        dialogues: &BTreeMap<String, Dialogue>,
        quests: &Quests,
        pick: impl FnOnce(usize) -> usize,
    ) -> Option<(Talking, Vec<ClientMessage>)> {
        let talk = npc.talk.clone()?;
        let mut send = vec![ClientMessage::Talk(TalkFromClient {
            id: npc.id,
            ..Default::default()
        })];
        let dialogue = dialogues.get(&talk.dialogue).cloned();
        let mut talking = Talking {
            npc: npc.id,
            name: npc.name.clone(),
            line: String::new(),
            said: String::new(),
            dialogue,
            talk,
            shown: true,
        };
        let offers = talking.talk.offers.clone();
        if let Some(d) = &talking.dialogue {
            talking.line = opening(d, quests).to_string();
        } else if offers.len() == 1 && offers[0].r#do != "home" && talking.quests(quests).is_empty() {
            send.extend(talking.offer(&offers[0].r#do));
        } else if !talking.talk.says.is_empty() {
            talking.said =
                talking.talk.says[pick(talking.talk.says.len()).min(talking.talk.says.len() - 1)].clone();
        }
        Some((talking, send))
    }

    /// The quests the NPC has for you.
    pub fn quests<'a>(&self, quests: &'a Quests) -> &'a [NpcQuest] {
        quests.marks.get(&self.npc).map_or(&[], |m| m.quests.as_slice())
    }

    /// What it says now.
    pub fn text(&self) -> &str {
        match self.dialogue.as_ref().and_then(|d| d.lines.get(&self.line)) {
            Some(line) => &line.text,
            None => &self.said,
        }
    }

    /// Your choices now: those its line offers you, or what it offers with no dialogue.
    pub fn choices(&self, quests: &Quests) -> Vec<Choice> {
        match self.dialogue.as_ref().and_then(|d| d.lines.get(&self.line)) {
            Some(line) => line
                .choices
                .iter()
                .filter(|c| c.when.as_ref().is_none_or(|w| holds(w, quests)))
                .map(|c| Choice {
                    text: c.text.clone(),
                    act: Act::Line(c.clone()),
                })
                .collect(),
            None => self
                .talk
                .offers
                .iter()
                .map(|o| Choice {
                    text: o.text.clone(),
                    act: Act::Offer(o.r#do.clone()),
                })
                .collect(),
        }
    }

    /// Takes a choice: it restores you, does what it does, or goes on to its next line. Gives what
    /// to send, and whether the talk's over.
    pub fn choose(&mut self, act: &Act) -> (Vec<ClientMessage>, bool) {
        match act {
            Act::Offer(what) => {
                let send = self.offer(what);
                (send, matches!(what.as_str(), "mail" | "home"))
            }
            Act::Line(c) => {
                let mut send = Vec::new();
                if c.restore {
                    send.push(self.talk_do("restore"));
                }
                if !c.r#do.is_empty() && c.r#do != "close" {
                    send.extend(self.offer(&c.r#do));
                    return (send, matches!(c.r#do.as_str(), "mail" | "home"));
                }
                if self.closes(act) {
                    send.push(leave());
                    return (send, true);
                }
                self.line = c.next.clone();
                (send, false)
            }
        }
    }

    /// Whether a choice ends the talk and does nothing more with the NPC: it closes it, or leads
    /// to no line.
    pub fn closes(&self, act: &Act) -> bool {
        let Act::Line(c) = act else {
            return false;
        };
        let leads_on = self
            .dialogue
            .as_ref()
            .is_some_and(|d| d.lines.contains_key(&c.next));
        c.r#do == "close" || (c.r#do.is_empty() && !leads_on)
    }

    /// Asks the NPC to do what it offers.
    fn offer(&mut self, what: &str) -> Vec<ClientMessage> {
        // Its shop or training hides the talk while it's open.
        if matches!(what, "vendor" | "train") {
            self.shown = false;
        }
        vec![self.talk_do(what)]
    }

    fn talk_do(&self, what: &str) -> ClientMessage {
        ClientMessage::TalkDo(TalkDoFromClient {
            id: self.npc,
            r#do: what.into(),
            ..Default::default()
        })
    }
}

/// Ends the talk you're in.
pub fn leave() -> ClientMessage {
    ClientMessage::Talk(TalkFromClient {
        id: 0,
        ..Default::default()
    })
}

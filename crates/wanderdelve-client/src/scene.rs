//! What you know of the game around you, as the server tells it.

use std::collections::BTreeMap;

use wanderdelve_protocol::messages::{Character, ServerMessage};

/// You and everyone near you.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Scene {
    /// You, once welcomed.
    pub you: Option<Character>,
    /// Everyone else near you, by id.
    pub near: BTreeMap<i64, Character>,
    /// The classes you may pick from, when the server asks you to pick one.
    pub classes: Vec<String>,
}

impl Scene {
    /// Takes in what the server said.
    pub fn hear(&mut self, message: &ServerMessage) {
        match message {
            ServerMessage::PickClass(m) => self.classes = m.classes.clone(),
            ServerMessage::Welcome(m) => {
                self.classes.clear();
                self.you = Some(m.you.clone());
            }
            ServerMessage::Snapshot(m) => {
                self.near = m
                    .characters
                    .iter()
                    .filter(|c| Some(c.id) != self.you_id())
                    .map(|c| (c.id, c.clone()))
                    .collect();
            }
            ServerMessage::Appear(m) if Some(m.character.id) != self.you_id() => {
                self.near.insert(m.character.id, m.character.clone());
            }
            ServerMessage::Moved(m) => {
                if let Some(c) = self.character_mut(m.id) {
                    c.at = m.at;
                    c.yaw = m.yaw;
                }
            }
            ServerMessage::Vanish(m) => {
                self.near.remove(&m.id);
            }
            _ => {}
        }
    }

    fn you_id(&self) -> Option<i64> {
        self.you.as_ref().map(|c| c.id)
    }

    fn character_mut(&mut self, id: i64) -> Option<&mut Character> {
        if self.you_id() == Some(id) {
            return self.you.as_mut();
        }
        self.near.get_mut(&id)
    }
}

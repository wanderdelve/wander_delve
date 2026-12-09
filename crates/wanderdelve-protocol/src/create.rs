//! A player's characters on a server: listing them (`GET /characters?player=`), making one
//! (`POST /characters`), and a character's own keys (`GET` and `PUT /characters/{id}/keys`). The server makes the character from the player's choices; the app never
//! writes one itself.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One of a player's characters, as Play lists it. Characters have no names: they're their class
/// and level.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Owned {
    pub id: i64,
    pub class: Option<String>,
    pub specialization: Option<String>,
    pub level: i64,
}

/// The choices a new character is made from.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct NewCharacter {
    /// Whose it is: the player's name in this Game, which it goes by in play.
    pub player: String,
    pub origin: String,
    pub class: String,
    /// How it looks, as the body's rules allow.
    pub look: serde_json::Map<String, serde_json::Value>,
}

/// What a server answers.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Created {
    /// The new character's id, or 0 if it wasn't made.
    pub id: i64,
    /// Why it wasn't made.
    pub error: String,
}

/// A character's keys: whether it keeps its own, and when it does, those that aren't their
/// action's default, by action id (`Shift+Digit1`). One that doesn't plays with its player's.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct CharacterKeys {
    pub own: bool,
    pub keys: BTreeMap<String, String>,
}

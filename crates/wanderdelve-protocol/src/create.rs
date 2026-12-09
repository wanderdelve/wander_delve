//! Making a character: what the app sends a server (`POST /characters`), and its answer. The
//! server makes the character from these choices; the app never writes one itself.

use serde::{Deserialize, Serialize};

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

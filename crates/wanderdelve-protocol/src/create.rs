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

/// A character's keys: whether it plays with its own, or with its player's, and its own, those
/// that aren't their action's default, by action id (`Shift+Digit1`). It has its own still while it
/// plays with its player's, and none if it never had any.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct CharacterKeys {
    pub own: bool,
    pub keys: Option<BTreeMap<String, String>>,
}

/// The kinds of problem a player can report.
pub const REPORT_KINDS: [&str; 6] = ["bug", "world", "quest", "balance", "player", "other"];

/// A problem report a player files from play (`POST /reports`).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ProblemReport {
    /// One of [`REPORT_KINDS`].
    pub kind: String,
    pub note: String,
    /// The character they were playing, if they were.
    pub character: Option<i64>,
    /// The app's build, and the World and its release.
    pub build: String,
    pub world: String,
    pub release: String,
    /// Where they were, which way they faced, the camera and their target, as the app says them.
    pub place: String,
    pub facing: f64,
    pub camera: String,
    pub target: String,
    /// The app's recent warnings and errors, a line each.
    pub log: String,
    /// A JPEG of the world as they saw it, in base64, or empty.
    pub screenshot: String,
}

/// What a server answers a report: its id, or 0 and why it wasn't filed.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Filed {
    pub id: i64,
    pub error: String,
}

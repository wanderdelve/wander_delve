//! What a server says about itself at `GET /status`, to anyone and before any login, for the Join
//! screen's list.

use serde::{Deserialize, Serialize};

/// The status a server gives.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Status {
    pub name: String,
    pub message: String,
    /// The app's version, which players read, and the protocol's, which must match theirs.
    pub version: String,
    pub protocol: u32,
    pub players: usize,
    pub max_players: usize,
    pub game: String,
    pub world: Package,
    /// How players log in.
    pub login: crate::login::Mode,
    /// Whether players may download what it runs from it.
    pub downloads: bool,
    /// Everything it runs: a Game's packages, or just the world it runs without one.
    pub packages: Vec<Package>,
    /// Whether its Game is running, so players can join; running for a server that doesn't say.
    pub state: GameState,
}

/// Where a server's Game is: running, so players can join; stopping, on a countdown; stopped,
/// for its admin to change it; or starting again.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum GameState {
    #[default]
    Running,
    Stopping,
    Stopped,
    Starting,
}

impl GameState {
    /// How players see it, as a word.
    pub fn word(self) -> &'static str {
        match self {
            GameState::Running => "running",
            GameState::Stopping => "stopping",
            GameState::Stopped => "stopped",
            GameState::Starting => "starting",
        }
    }
}

/// Something a server runs, named, with the hash of its files.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Package {
    pub name: String,
    /// Its version, where it's a package's release.
    #[serde(default)]
    pub version: String,
    pub hash: String,
    /// The size of its download, in bytes, once the server has it ready; 0 till then.
    #[serde(default)]
    pub size: u64,
    /// Whether its download is a package's release, its hash the release's, to install among
    /// the packages; else it's a world packed in one zip, its hash its files'.
    #[serde(default)]
    pub release: bool,
}

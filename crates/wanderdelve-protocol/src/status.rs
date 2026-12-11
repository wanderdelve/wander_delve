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

//! Logging in to a server: a player's name and password, and on a server open to newcomers, the
//! host's shared password. The app sends them on every request, as HTTP basic auth (name and
//! password) and the [`SHARED_HEADER`] header.

use serde::{Deserialize, Serialize};

/// The header the host's shared password goes in.
pub const SHARED_HEADER: &str = "wanderdelve-shared-password";

/// Who's logging in.
#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Credentials {
    pub name: String,
    pub password: String,
    /// The host's shared password, which a newcomer gives once to claim their name.
    pub shared: String,
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Credentials")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// How players log in to a server.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// By name alone, as on this machine or a trusted network.
    #[default]
    Trusted,
    /// A newcomer gives their name, a password of their own and the host's shared password. The
    /// first to do so claims the name; after that, their own password is enough.
    Open,
    /// The host hands each friend an invite; the first to join with its code claims the name they
    /// give, and the code is their password from then on.
    Invite,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Trusted => "trusted",
            Mode::Open => "open",
            Mode::Invite => "invite",
        }
    }

    /// The mode a setting names, if it names one.
    pub fn parse(text: &str) -> Option<Mode> {
        match text {
            "trusted" => Some(Mode::Trusted),
            "open" => Some(Mode::Open),
            "invite" => Some(Mode::Invite),
            _ => None,
        }
    }
}

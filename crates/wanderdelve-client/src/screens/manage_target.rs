//! What Manage works on: a Game on this machine, by its folder, or a remote one, through its
//! admin routes (plans/remote-manage-78.md). Each call blocks, so the screen makes them through
//! `Loading`.

use std::path::PathBuf;

use wanderdelve_saves::{ManagedCharacter, Report};

use crate::manage::{self, Change, Users};
use crate::remote_admin::Remote;

/// A Game Manage works on.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// The Game in this folder, on this machine.
    Local(PathBuf),
    /// A remote server's Game, as one of its admins.
    Remote(Remote),
}

impl Target {
    /// The name of the admin logged in as, for a remote Game.
    pub fn me(&self) -> Option<&str> {
        match self {
            Target::Local(_) => None,
            Target::Remote(remote) => Some(remote.name()),
        }
    }

    /// Its players and how they join. Refused while it's running.
    pub fn users(&self) -> Result<Users, String> {
        match self {
            Target::Local(folder) => manage::users(folder),
            Target::Remote(remote) => remote.users(),
        }
    }

    /// A player's characters. Refused while it's running.
    pub fn characters(&self, player: i64) -> Result<Vec<ManagedCharacter>, String> {
        match self {
            Target::Local(folder) => manage::characters(folder, player),
            Target::Remote(remote) => remote.characters(player),
        }
    }

    /// Makes `change`. Refused while it's running.
    pub fn change(&self, change: &Change) -> Result<(), String> {
        match self {
            Target::Local(folder) => manage::change(folder, change),
            Target::Remote(remote) => remote.change(change),
        }
    }

    /// Its problem reports. Refused while it's running.
    pub fn reports(&self) -> Result<Vec<Report>, String> {
        match self {
            Target::Local(folder) => manage::reports(folder),
            Target::Remote(remote) => remote.reports(),
        }
    }

    /// A report's screenshot, a JPEG, if it has one.
    pub fn screenshot(&self, report: i64) -> Result<Option<Vec<u8>>, String> {
        match self {
            Target::Local(folder) => manage::report_screenshot(folder, report),
            Target::Remote(remote) => remote.screenshot(report),
        }
    }
}

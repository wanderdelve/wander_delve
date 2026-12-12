//! A remote Game's admin routes (plans/remote-manage-78.md), as one of its admins: its state,
//! stopping and starting it, and, while it's stopped, what Manage does to a Game on this machine.
//! Every call blocks, so screens make them through `Loading`.

use std::sync::Arc;

use serde::de::DeserializeOwned;
use wanderdelve_protocol::login::Credentials;
use wanderdelve_saves::{ManagedCharacter, Report};
use wanderdelve_server::admin::{GameShown, Shown};
use wanderdelve_server::manage::{Change, Users};

use crate::net;
use crate::pins::Pins;

/// The server at `addr`, logged in to as `who`.
#[derive(Clone)]
pub struct Remote {
    pub addr: String,
    pins: Arc<Pins>,
    who: Credentials,
}

impl std::fmt::Debug for Remote {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Remote")
            .field("addr", &self.addr)
            .field("who", &self.who)
            .finish_non_exhaustive()
    }
}

impl PartialEq for Remote {
    fn eq(&self, other: &Remote) -> bool {
        self.addr == other.addr && self.who.name == other.who.name
    }
}

impl Remote {
    pub fn new(addr: &str, pins: Arc<Pins>, who: Credentials) -> Remote {
        Remote {
            addr: addr.to_string(),
            pins,
            who,
        }
    }

    /// The name logged in with.
    pub fn name(&self) -> &str {
        &self.who.name
    }

    /// Asks `method path` as its admin, sending `body` if given: the status code and what came
    /// back.
    fn ask(&self, method: &str, path: &str, body: Option<net::Body<'_>>) -> Result<(u16, Vec<u8>), String> {
        let who = Some(&self.who);
        net::ask_bytes(
            &self.addr,
            &self.pins,
            method,
            path,
            who,
            body,
            net::MAX_ANSWER,
            &|_| {},
        )
    }

    /// What came back, read as JSON.
    fn read<T: DeserializeOwned>(&self, bytes: &[u8]) -> Result<T, String> {
        serde_json::from_slice(bytes).map_err(|e| format!("{} answered oddly: {e}", self.addr))
    }

    /// Asks `method path`, sending `json` if given: what it answered, or why not.
    fn call<T: DeserializeOwned>(&self, method: &str, path: &str, json: Option<String>) -> Result<T, String> {
        let body = json
            .as_deref()
            .map(|json| net::Body::new("application/json", json.as_bytes()));
        match self.ask(method, path, body)? {
            (200..300, bytes) => self.read(&bytes),
            (_, why) => Err(said(&why)),
        }
    }

    /// The Game's state, or None where the login isn't an admin's there, or the server serves no
    /// Game to manage.
    pub fn state(&self) -> Result<Option<Shown>, String> {
        match self.ask("GET", "/admin/state", None)? {
            (200, bytes) => self.read(&bytes).map(Some),
            (401 | 403 | 404, _) => Ok(None),
            (_, why) => Err(said(&why)),
        }
    }

    /// Stops the Game in `secs` seconds.
    pub fn stop(&self, secs: i64) -> Result<Shown, String> {
        self.call("POST", &format!("/admin/stop?in={secs}"), None)
    }

    /// Starts the stopped Game.
    pub fn start(&self) -> Result<Shown, String> {
        self.call("POST", "/admin/start", None)
    }

    /// The Game, its World and packages.
    pub fn game(&self) -> Result<GameShown, String> {
        self.call("GET", "/admin/game", None)
    }

    /// Its players and how they join. Refused while it's running.
    pub fn users(&self) -> Result<Users, String> {
        self.call("GET", "/admin/users", None)
    }

    /// A player's characters. Refused while it's running.
    pub fn characters(&self, player: i64) -> Result<Vec<ManagedCharacter>, String> {
        self.call("GET", &format!("/admin/players/{player}/characters"), None)
    }

    /// Makes `change`. Refused while it's running.
    pub fn change(&self, change: &Change) -> Result<(), String> {
        let body = serde_json::to_string(change).map_err(|e| e.to_string())?;
        self.call("POST", "/admin/change", Some(body))
    }

    /// Makes an invite: the link to hand a friend, which only this shows. Refused while it's
    /// running.
    pub fn invite(&self) -> Result<String, String> {
        let made: wanderdelve_server::admin::InviteMade = self.call("POST", "/admin/invites", None)?;
        Ok(made.link)
    }

    /// Its problem reports. Refused while it's running.
    pub fn reports(&self) -> Result<Vec<Report>, String> {
        self.call("GET", "/admin/reports", None)
    }

    /// Supplies release `zip` for one of its missing packages, telling `sent` how many bytes have
    /// gone so far. Refused while it's running, and for a release it doesn't pin.
    pub fn supply(&self, zip: &[u8], sent: &dyn Fn(u64)) -> Result<(), String> {
        let body = net::Body {
            kind: "application/zip",
            bytes: zip,
            sent,
        };
        match self.ask("POST", "/admin/packages", Some(body))? {
            (200..300, _) => Ok(()),
            (_, why) => Err(said(&why)),
        }
    }

    /// A report's screenshot, a JPEG, if it has one.
    pub fn screenshot(&self, report: i64) -> Result<Option<Vec<u8>>, String> {
        match self.ask("GET", &format!("/admin/reports/{report}/screenshot"), None)? {
            (200, jpeg) => Ok(Some(jpeg)),
            (404, _) => Ok(None),
            (_, why) => Err(said(&why)),
        }
    }
}

/// Why the server refused, as it said it.
fn said(why: &[u8]) -> String {
    String::from_utf8_lossy(why).into_owned()
}

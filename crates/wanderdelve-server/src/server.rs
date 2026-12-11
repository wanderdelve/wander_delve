//! The server as it serves its Game through the Game's states (plans/game-states-76.md): it
//! keeps listening while the Game runs, stops on a countdown, sits stopped for its admin to change
//! it, and starts again. Only `/up` and `/status` answer while the Game isn't running; every other
//! route works on the running Game, and refuses otherwise.

use std::sync::{Arc, RwLock};

use axum::extract::FromRequestParts;
use axum::http::StatusCode;
use axum::http::request::Parts;
use wanderdelve_protocol::status::{GameState, Status};

use crate::AppState;
use crate::status::{About, status_of};

/// Where the Game is, with what's running it while it runs.
#[derive(Clone)]
enum Phase {
    Running(AppState),
    /// Stopped, saying why where it didn't mean to be.
    Stopped {
        about: Arc<About>,
        why: String,
    },
}

/// The server: its Game's state, and the game, saver and world while it runs.
#[derive(Clone)]
pub struct Server {
    phase: Arc<RwLock<Phase>>,
}

impl From<AppState> for Server {
    fn from(state: AppState) -> Server {
        Server::running(state)
    }
}

impl Server {
    /// A server whose Game runs on `state`.
    pub fn running(state: AppState) -> Server {
        Server {
            phase: Arc::new(RwLock::new(Phase::Running(state))),
        }
    }

    fn phase(&self) -> Phase {
        self.phase.read().expect("the server's phase").clone()
    }

    /// Where its Game is.
    pub fn state(&self) -> GameState {
        match self.phase() {
            Phase::Running(_) => GameState::Running,
            Phase::Stopped { .. } => GameState::Stopped,
        }
    }

    /// Why the Game's stopped where it didn't mean to be, such as a start that failed; empty
    /// otherwise.
    pub fn why(&self) -> String {
        match self.phase() {
            Phase::Stopped { why, .. } => why,
            _ => String::new(),
        }
    }

    /// What runs the Game, while it's running.
    pub fn live(&self) -> Option<AppState> {
        match self.phase() {
            Phase::Running(state) => Some(state),
            _ => None,
        }
    }

    /// The status it gives: its Game's as it last ran, in the state it's in.
    pub fn status(&self) -> Status {
        let (about, players) = match self.phase() {
            Phase::Running(s) => (s.about.clone(), s.playing.count()),
            Phase::Stopped { about, .. } => (about, 0),
        };
        Status {
            state: self.state(),
            ..status_of(&about, players)
        }
    }

    /// Stops its game, if one's running, saving everyone; the server then says it's stopped.
    pub async fn stop_game(&self) {
        let Some(state) = self.live() else { return };
        state.game.stop().await;
        *self.phase.write().expect("the server's phase") = Phase::Stopped {
            about: state.about.clone(),
            why: String::new(),
        };
    }
}

/// The running Game, for a route that works on it: refused while it isn't running.
impl FromRequestParts<Server> for AppState {
    type Rejection = (StatusCode, String);

    async fn from_request_parts(_: &mut Parts, server: &Server) -> Result<Self, Self::Rejection> {
        server.live().ok_or_else(|| {
            (
                StatusCode::SERVICE_UNAVAILABLE,
                format!("the Game is {}", server.state().word()),
            )
        })
    }
}

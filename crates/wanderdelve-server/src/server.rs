//! The server as it serves its Game through the Game's states (plans/game-states-76.md): it
//! keeps listening while the Game runs, stops on a countdown, sits stopped for its admin to change
//! it, and starts again. Only `/up` and `/status` answer while the Game isn't running; every other
//! route works on the running Game, and refuses otherwise.

use std::sync::{Arc, Mutex, RwLock};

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
    /// On its countdown: those playing play on, but no one new comes in.
    Stopping(AppState),
    /// Stopped, saying why where it didn't mean to be.
    Stopped {
        about: Arc<About>,
        why: String,
    },
    Starting {
        about: Arc<About>,
    },
}

/// What starts a Game again: reads it and its World afresh and starts its game and saver, taking
/// its lock first, or says why it can't.
pub type Starter = Arc<dyn Fn() -> Result<(AppState, wanderdelve_game::Running), String> + Send + Sync>;

/// Where a phase has the Game.
fn state_of(phase: &Phase) -> GameState {
    match phase {
        Phase::Running(_) => GameState::Running,
        Phase::Stopping(_) => GameState::Stopping,
        Phase::Stopped { .. } => GameState::Stopped,
        Phase::Starting { .. } => GameState::Starting,
    }
}

/// The server: its Game's state, and the game, saver and world while it runs.
#[derive(Clone)]
pub struct Server {
    phase: Arc<RwLock<Phase>>,
    /// Its Game's lock, held while the Game runs or stops, let go once it's stopped so Manage can
    /// work on it.
    lock: Arc<Mutex<Option<wanderdelve_game::Running>>>,
    /// What starts its Game again, where it serves one.
    starter: Option<Starter>,
    /// Its Game's folder and the packages folder the Game loads from, where it serves a Game.
    pub(crate) game: Option<GameFolders>,
    /// It serves the admin routes on its own port too, to its Game's admins.
    pub(crate) admin_logins: bool,
    /// Where friends reach it, host:port, for its invites.
    address: Option<String>,
}

/// Where a served Game is: its folder, and the packages folder it loads from.
#[derive(Clone, Debug)]
pub struct GameFolders {
    pub folder: std::path::PathBuf,
    pub packages: std::path::PathBuf,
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
            lock: Arc::default(),
            starter: None,
            game: None,
            admin_logins: false,
            address: None,
        }
    }

    /// A server whose Game runs on `state`, holding the Game's lock `lock` till it's stopped, and
    /// started again by `starter`.
    pub fn of_game(state: AppState, lock: wanderdelve_game::Running, starter: Starter) -> Server {
        let mut server = Server::running(state);
        server.starter = Some(starter);
        *server.lock.lock().expect("the Game's lock") = Some(lock);
        server
    }

    /// It serves the Game in `folder`, which loads its packages from `packages`, so its admin
    /// routes can manage the Game while it's stopped.
    pub fn in_game(mut self, folder: std::path::PathBuf, packages: std::path::PathBuf) -> Server {
        self.game = Some(GameFolders { folder, packages });
        self
    }

    /// It's reached by friends at `address`, host:port, as its invites say.
    pub fn reached_at(mut self, address: Option<String>) -> Server {
        self.address = address;
        self
    }

    /// Where friends reach it, host:port, if it was told.
    pub fn address(&self) -> Option<&str> {
        self.address.as_deref()
    }

    /// Where its Game is, if it serves one.
    pub fn game_folders(&self) -> Option<&GameFolders> {
        self.game.as_ref()
    }

    /// It serves the admin routes on its own port too, to its Game's admins logging in against
    /// the Game's save file. Only for a server of a Game (`in_game`) speaking TLS, as the
    /// password comes with each request.
    pub fn with_admin_logins(mut self) -> Server {
        self.admin_logins = true;
        self
    }

    /// Whether it holds its Game's lock.
    pub fn holds_lock(&self) -> bool {
        self.lock.lock().expect("the Game's lock").is_some()
    }

    fn phase(&self) -> Phase {
        self.phase.read().expect("the server's phase").clone()
    }

    /// Where its Game is.
    pub fn state(&self) -> GameState {
        state_of(&self.phase())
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

    /// What runs the Game, while it's running or stopping.
    pub fn playing(&self) -> Option<AppState> {
        match self.phase() {
            Phase::Running(state) | Phase::Stopping(state) => Some(state),
            _ => None,
        }
    }

    /// The status it gives: its Game's as it last ran, in the state it's in.
    pub fn status(&self) -> Status {
        let (about, players) = match self.phase() {
            Phase::Running(s) | Phase::Stopping(s) => (s.about.clone(), s.playing.count()),
            Phase::Stopped { about, .. } | Phase::Starting { about } => (about, 0),
        };
        Status {
            state: self.state(),
            ..status_of(&about, players)
        }
    }

    /// Stops the running Game in `secs` seconds: everyone playing hears the restart warnings
    /// (`game/restart.rs`) and plays on, no one new comes in, and then it stops as `stop_game`
    /// does. With no one playing it stops at once. Refused unless it's running.
    pub async fn stop_in(&self, secs: i64) -> Result<(), String> {
        self.stopping(secs)?.await;
        Ok(())
    }

    /// Stopping as `stop_in` does: the Game's stopping once this answers, and the countdown and
    /// stop are the future it gives, to await or spawn.
    pub fn stopping(&self, secs: i64) -> Result<impl Future<Output = ()> + Send + 'static, String> {
        let state = {
            let mut phase = self.phase.write().expect("the server's phase");
            let Phase::Running(state) = &*phase else {
                return Err(format!("the Game is {}", state_of(&phase).word()));
            };
            let state = state.clone();
            *phase = Phase::Stopping(state.clone());
            state
        };
        let server = self.clone();
        Ok(async move {
            let playing = state.game.restarting(secs).await;
            if playing > 0 && secs > 0 {
                tokio::time::sleep(std::time::Duration::from_secs(secs as u64)).await;
            }
            server.stop_game().await;
        })
    }

    /// Stops its game, if one's running or stopping, saving everyone, which closes their
    /// connections with no reason given, so play tries to enter again till the Game's back. The
    /// server then says it's stopped, and lets go of its Game's lock.
    pub async fn stop_game(&self) {
        let Some(state) = self.playing() else { return };
        state.game.stop().await;
        *self.phase.write().expect("the server's phase") = Phase::Stopped {
            about: state.about.clone(),
            why: String::new(),
        };
        self.lock.lock().expect("the Game's lock").take();
    }
}

impl Server {
    /// Starts the stopped Game again: reads it and its World afresh, with whatever's changed
    /// while it was stopped, and runs it. One that won't start stays stopped, saying why. Refused
    /// unless it's stopped, or where the server doesn't serve a Game.
    pub async fn start(&self) -> Result<(), String> {
        self.starting()?.await
    }

    /// Starting as `start` does: the Game's starting once this answers, and reading and running
    /// it are the future it gives, to await or spawn.
    pub fn starting(&self) -> Result<impl Future<Output = Result<(), String>> + Send + 'static, String> {
        let Some(starter) = self.starter.clone() else {
            return Err("this server runs a World, not a Game, so it can't start again".into());
        };
        let about = {
            let mut phase = self.phase.write().expect("the server's phase");
            let Phase::Stopped { about, .. } = &*phase else {
                return Err(format!("the Game is {}", state_of(&phase).word()));
            };
            let about = about.clone();
            *phase = Phase::Starting { about: about.clone() };
            about
        };
        let server = self.clone();
        Ok(async move {
            let started = tokio::task::spawn_blocking(move || starter())
                .await
                .map_err(|e| format!("starting it failed: {e}"))
                .and_then(|started| started);
            let mut phase = server.phase.write().expect("the server's phase");
            match started {
                Ok((state, lock)) => {
                    *server.lock.lock().expect("the Game's lock") = Some(lock);
                    *phase = Phase::Running(state);
                    Ok(())
                }
                Err(why) => {
                    *phase = Phase::Stopped {
                        about,
                        why: why.clone(),
                    };
                    Err(why)
                }
            }
        })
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

//! Manage's remote Games (plans/remote-manage-78.md): of the servers saved to join, those whose
//! remembered login is an admin's there. Each is asked how its Game is every few seconds while
//! Manage is open. One whose login isn't an admin's isn't asked again till Manage is opened again,
//! so a stale password isn't tried over and over.

use std::time::{Duration, Instant};

use wanderdelve_protocol::login::Credentials;
use wanderdelve_protocol::status::GameState;
use wanderdelve_server::admin::Shown;

use crate::Shared;
use crate::loading::Loading;
use crate::remote_admin::Remote;

/// How often a remote Game is asked how it is.
const ASK_EVERY: Duration = Duration::from_secs(3);

/// A saved server, asked whether its login is an admin's there.
#[derive(Debug)]
pub struct RemoteGame {
    /// What the server's saved as.
    pub name: String,
    pub remote: Remote,
    /// How its Game was when last asked, once it's said, if the login is an admin's.
    pub shown: Option<Shown>,
    /// Why it last didn't answer.
    pub problem: Option<String>,
    asking: Option<Loading<Result<Option<Shown>, String>>>,
    asked: Option<Instant>,
    /// The login isn't an admin's there: it's not asked again.
    not_admin: bool,
}

impl RemoteGame {
    /// A line on how it stands, as Manage lists it.
    pub fn summary(&self) -> String {
        match &self.shown {
            None => "Asking…".into(),
            Some(shown) => match shown.state {
                GameState::Running | GameState::Stopping => {
                    format!("{} · {} playing", word(shown.state), shown.players)
                }
                state => word(state).into(),
            },
        }
    }
}

/// A Game's state as Manage lists it, capitalised.
fn word(state: GameState) -> &'static str {
    match state {
        GameState::Running => "Running",
        GameState::Stopping => "Stopping",
        GameState::Stopped => "Stopped",
        GameState::Starting => "Starting",
    }
}

/// The remote Games, once the saved servers are read.
#[derive(Debug, Default)]
pub struct RemoteGames {
    games: Option<Vec<RemoteGame>>,
}

impl RemoteGames {
    /// Reads the saved servers again when next asked.
    pub fn forget(&mut self) {
        self.games = None;
    }

    /// Reads the saved servers that have a remembered login, if it hasn't, then asks each that's
    /// due how its Game is, and takes in the answers.
    pub fn ask(&mut self, ctx: &egui::Context, shared: &Shared) {
        let games = self.games.get_or_insert_with(|| {
            crate::servers::load(&shared.folders.servers())
                .into_iter()
                .filter_map(|saved| {
                    let login = shared.keychain.get(&saved.address)?;
                    let who = Credentials {
                        name: login.name,
                        password: login.password,
                        ..Default::default()
                    };
                    Some(RemoteGame {
                        name: saved.name,
                        remote: Remote::new(&saved.address, shared.pins.clone(), who),
                        shown: None,
                        problem: None,
                        asking: None,
                        asked: None,
                        not_admin: false,
                    })
                })
                .collect()
        });
        for game in games.iter_mut() {
            if let Some(answer) = game.asking.as_ref().and_then(Loading::take) {
                game.asking = None;
                match answer {
                    Ok(Some(shown)) => {
                        game.shown = Some(shown);
                        game.problem = None;
                    }
                    Ok(None) => {
                        game.shown = None;
                        game.not_admin = true;
                    }
                    Err(why) => game.problem = Some(why),
                }
            }
            let due = game.asked.is_none_or(|at| at.elapsed() >= ASK_EVERY);
            if game.asking.is_none() && !game.not_admin && due {
                game.asked = Some(Instant::now());
                let remote = game.remote.clone();
                game.asking = Some(Loading::start(ctx, move || remote.state()));
            }
        }
        // Asked again in a while, whether or not anything else moves the screen.
        ctx.request_repaint_after(ASK_EVERY);
    }

    /// The Games whose logins are admins', as they've said.
    pub fn listed(&self) -> impl Iterator<Item = &RemoteGame> {
        self.games
            .iter()
            .flatten()
            .filter(|g| g.shown.is_some() && !g.not_admin)
    }

    /// The Game of the server at `addr`.
    pub fn get(&self, addr: &str) -> Option<&RemoteGame> {
        self.games.iter().flatten().find(|g| g.remote.addr == addr)
    }

    /// Asks the Game of the server at `addr` how it is as soon as it can.
    pub fn ask_soon(&mut self, addr: &str) {
        if let Some(game) = self.games.iter_mut().flatten().find(|g| g.remote.addr == addr) {
            game.asked = None;
        }
    }
}

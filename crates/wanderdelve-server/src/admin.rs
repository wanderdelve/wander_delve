//! The admin routes a Game's server serves to its own machine (plans/game-states-76.md): its
//! Game's state, and stopping and starting it. They listen on a port of their own, on the loopback
//! address alone, and take only the token the server writes into the Game's folder, with that
//! port, in `admin.json`, which only the folder's owner can read. The file goes as the server
//! stops.

use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};

use axum::Json;
use axum::Router;
use axum::extract::{Query, Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;
use wanderdelve_protocol::status::GameState;

use crate::server::Server;

/// The file in a Game's folder that says how to reach its server's admin routes.
pub const ADMIN_FILE: &str = "admin.json";

/// How long a stop waits for those playing, unless told otherwise, in seconds.
pub const STOP_IN: i64 = crate::game::restart::RESTART_WARNING_SECS;

/// What `admin.json` holds: the admin routes' port on the loopback address, and the token they
/// take.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AdminFile {
    pub port: u16,
    pub token: String,
}

impl AdminFile {
    /// The admin file in Game folder `game`, if its server's running.
    pub fn read(game: &Path) -> Result<AdminFile, String> {
        let path = game.join(ADMIN_FILE);
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("no server is running this Game ({}: {e})", path.display()))?;
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Writes it into Game folder `game`, readable by its owner alone.
    fn write(&self, game: &Path) -> std::io::Result<PathBuf> {
        use std::io::Write;
        let path = game.join(ADMIN_FILE);
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&path)?;
        file.write_all(serde_json::to_string_pretty(self)?.as_bytes())?;
        Ok(path)
    }
}

/// A new token: 32 random bytes, as hex.
fn token() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| format!("couldn't make the admin token: {e}"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Where a Game is, as the admin routes say it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shown {
    pub state: GameState,
    /// Why it's stopped where it didn't mean to be; empty otherwise.
    #[serde(default)]
    pub why: String,
    pub players: usize,
}

/// What it says of the Game's state.
fn shown(server: &Server) -> Shown {
    Shown {
        state: server.state(),
        why: server.why(),
        players: server.status().players,
    }
}

#[derive(Deserialize)]
struct StopQuery {
    #[serde(default = "stop_in", rename = "in")]
    secs: i64,
}

fn stop_in() -> i64 {
    STOP_IN
}

/// What the admin routes answer a refusal with.
fn refused(why: String) -> Response {
    (StatusCode::CONFLICT, why).into_response()
}

async fn state_route(State(server): State<Server>) -> Json<Shown> {
    Json(shown(&server))
}

/// Starts stopping the running Game, in `in` seconds, and says it's stopping.
async fn stop_route(State(server): State<Server>, Query(q): Query<StopQuery>) -> Response {
    match server.stopping(q.secs.max(0)) {
        Ok(stopping) => {
            tokio::spawn(stopping);
            (StatusCode::ACCEPTED, Json(shown(&server))).into_response()
        }
        Err(why) => refused(why),
    }
}

/// Starts starting the stopped Game, and says it's starting.
async fn start_route(State(server): State<Server>) -> Response {
    match server.starting() {
        Ok(starting) => {
            tokio::spawn(async move {
                if let Err(why) = starting.await {
                    tracing::warn!(%why, "couldn't start the Game");
                }
            });
            (StatusCode::ACCEPTED, Json(shown(&server))).into_response()
        }
        Err(why) => refused(why),
    }
}

/// The admin routes, taking only `token`.
pub fn router(server: Server, token: String) -> Router {
    let token = format!("Bearer {token}");
    Router::new()
        .route("/admin/state", get(state_route))
        .route("/admin/stop", post(stop_route))
        .route("/admin/start", post(start_route))
        .layer(middleware::from_fn(move |request: Request, next: Next| {
            let token = token.clone();
            async move {
                let given = request
                    .headers()
                    .get(header::AUTHORIZATION)
                    .and_then(|v| v.to_str().ok());
                if given != Some(token.as_str()) {
                    return (StatusCode::UNAUTHORIZED, "the admin token isn't right").into_response();
                }
                next.run(request).await
            }
        }))
        .with_state(server)
}

/// The admin routes being served, and the file that says how to reach them, which goes as it's
/// dropped.
pub struct Serving {
    pub addr: SocketAddr,
    file: PathBuf,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Serving {
    fn drop(&mut self) {
        self.task.abort();
        let _ = std::fs::remove_file(&self.file);
    }
}

/// Serves `server`'s admin routes on the loopback address, on a port of their own, and writes
/// how to reach them into Game folder `game`.
pub async fn serve(server: Server, game: &Path) -> Result<Serving, String> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .await
        .map_err(|e| format!("couldn't listen for admin: {e}"))?;
    let addr = listener
        .local_addr()
        .map_err(|e| format!("couldn't listen for admin: {e}"))?;
    let token = token()?;
    let file = AdminFile {
        port: addr.port(),
        token: token.clone(),
    }
    .write(game)
    .map_err(|e| format!("couldn't write {ADMIN_FILE} in {}: {e}", game.display()))?;
    let routes = router(server, token);
    let task = tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, routes).await {
            tracing::warn!("the admin routes stopped: {e}");
        }
    });
    Ok(Serving { addr, file, task })
}

/// Asks the admin routes of the server running the Game in folder `game`: `method path`, with
/// the Game's token. Gives the status code and body.
fn call(game: &Path, method: &str, path: &str) -> Result<(u16, String), String> {
    use std::io::{Read, Write};
    let file = AdminFile::read(game)?;
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, file.port));
    let wait = std::time::Duration::from_secs(10);
    let gone = |e: std::io::Error| format!("couldn't reach the Game's server at {addr}: {e}");
    let mut conn = std::net::TcpStream::connect_timeout(&addr, wait).map_err(gone)?;
    conn.set_read_timeout(Some(wait)).map_err(gone)?;
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        file.token
    );
    conn.write_all(request.as_bytes()).map_err(gone)?;
    let mut reply = String::new();
    conn.read_to_string(&mut reply).map_err(gone)?;
    let code = reply
        .get(9..12)
        .and_then(|c| c.parse().ok())
        .ok_or_else(|| format!("the Game's server answered oddly: {reply}"))?;
    let body = reply.split_once("\r\n\r\n").map(|(_, b)| b).unwrap_or("");
    Ok((code, body.to_string()))
}

/// What the routes said, or why they refused.
fn answer(game: &Path, method: &str, path: &str) -> Result<Shown, String> {
    let (code, body) = call(game, method, path)?;
    match code {
        200 | 202 => {
            serde_json::from_str(&body).map_err(|e| format!("the Game's server answered oddly: {e}"))
        }
        _ => Err(body),
    }
}

/// The Game in folder `game`'s state, as its server says it.
pub fn state_of(game: &Path) -> Result<Shown, String> {
    answer(game, "GET", "/admin/state")
}

/// Has the server running the Game in folder `game` stop it in `secs` seconds.
pub fn stop(game: &Path, secs: i64) -> Result<Shown, String> {
    answer(game, "POST", &format!("/admin/stop?in={secs}"))
}

/// Has the server of the stopped Game in folder `game` start it again.
pub fn start(game: &Path) -> Result<Shown, String> {
    answer(game, "POST", "/admin/start")
}

/// Waits till the Game in folder `game` is `state`, or stopped saying why it didn't start.
pub fn until(game: &Path, state: GameState) -> Result<Shown, String> {
    loop {
        let shown = state_of(game)?;
        if shown.state == state || (shown.state == GameState::Stopped && !shown.why.is_empty()) {
            return Ok(shown);
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}

/// A Game's state in words.
pub fn said(shown: &Shown) -> String {
    match (shown.state, shown.why.is_empty()) {
        (GameState::Stopped, false) => format!("It's stopped: {}.", shown.why),
        (GameState::Running | GameState::Stopping, _) => {
            format!("It's {}, with {} playing.", shown.state.word(), shown.players)
        }
        (state, _) => format!("It's {}.", state.word()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_games_state_is_said_in_words() {
        let shown = |state, why: &str, players| Shown {
            state,
            why: why.into(),
            players,
        };
        assert_eq!(
            said(&shown(GameState::Running, "", 3)),
            "It's running, with 3 playing."
        );
        assert_eq!(
            said(&shown(GameState::Stopping, "", 1)),
            "It's stopping, with 1 playing."
        );
        assert_eq!(said(&shown(GameState::Stopped, "", 0)), "It's stopped.");
        assert_eq!(said(&shown(GameState::Starting, "", 0)), "It's starting.");
        assert_eq!(
            said(&shown(GameState::Stopped, "its World doesn't read", 0)),
            "It's stopped: its World doesn't read."
        );
    }
}

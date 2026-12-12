//! The admin routes a Game's server serves (plans/game-states-76.md, plans/admin-logins-77.md):
//! its Game's state, and stopping and starting it.
//!
//! To its own machine they listen on a port of their own, on the loopback address alone, and take
//! only the token the server writes into the Game's folder, with that port, in `admin.json`,
//! which only the folder's owner can read. The file goes as the server stops.
//!
//! Over TLS, the server's own port serves them too, to an admin of the Game logging in with their
//! name and password (`auth::admin_log_in`). Wrong passwords are throttled by name.
//!
//! While the Game's stopped, they manage it as the app's Manage does a Game on its machine
//! (plans/remote-manage-78.md): the same `manage` functions, on the Game's own folder, each
//! refused while the Game holds its lock.

use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::Json;
use axum::Router;
use axum::extract::{Path as UrlPath, Query, Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;
use wanderdelve_protocol::status::GameState;

use crate::auth::AdminRefused;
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

/// A Game as remote Manage shows it: its name, the packages it pins, each installed or not in the
/// packages folder it loads from, and a newer version of its World installed there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GameShown {
    pub name: String,
    /// Its World's slug, or "" for none.
    pub world: String,
    pub packages: Vec<(wanderdelve_game::Pin, bool)>,
    pub newer_world: Option<String>,
}

/// The player an admin login is, on a request that came with one.
#[derive(Clone, Copy, Debug)]
struct LoggedIn(i64);

/// Runs `work` on the served Game's folders off the async threads, answering with `answer` of
/// what it gives, or with why it was refused: 409, as a running Game is, or 404 for a server that
/// serves none.
async fn on_game_as<T: Send + 'static>(
    server: &Server,
    work: impl FnOnce(&crate::server::GameFolders) -> Result<T, String> + Send + 'static,
    answer: impl FnOnce(T) -> Response,
) -> Response {
    let Some(game) = server.game_folders().cloned() else {
        return (StatusCode::NOT_FOUND, "this server doesn't serve a Game").into_response();
    };
    match tokio::task::spawn_blocking(move || work(&game)).await {
        Ok(Ok(done)) => answer(done),
        Ok(Err(why)) => refused(why),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// As `on_game_as`, answering with what `work` gives as JSON.
async fn on_game<T: Serialize + Send + 'static>(
    server: &Server,
    work: impl FnOnce(&crate::server::GameFolders) -> Result<T, String> + Send + 'static,
) -> Response {
    on_game_as(server, work, |done| Json(done).into_response()).await
}

async fn game_route(State(server): State<Server>) -> Response {
    on_game(&server, |g| {
        let game = wanderdelve_game::Game::read(&g.folder).map_err(|e| e.to_string())?;
        Ok(GameShown {
            name: game.file.name.clone(),
            world: game.world_pin().map(|p| p.slug.clone()).unwrap_or_default(),
            packages: game.pins_installed(&g.packages),
            newer_world: game
                .newer_world(&g.packages)
                .map(|newer| newer.manifest.version.to_string()),
        })
    })
    .await
}

async fn users_route(State(server): State<Server>) -> Response {
    on_game(&server, |g| crate::manage::users(&g.folder)).await
}

async fn characters_route(State(server): State<Server>, UrlPath(player): UrlPath<i64>) -> Response {
    on_game(&server, move |g| crate::manage::characters(&g.folder, player)).await
}

/// Makes a change. An admin logged in can't stop being one here, which would leave them locked
/// out halfway through.
async fn change_route(
    State(server): State<Server>,
    who: Option<axum::Extension<LoggedIn>>,
    Json(change): Json<crate::manage::Change>,
) -> Response {
    if let (Some(axum::Extension(LoggedIn(me))), crate::manage::Change::Unadmin(id)) = (who, &change)
        && me == *id
    {
        return refused("you can't stop being an admin while you're managing the Game".into());
    }
    on_game(&server, move |g| crate::manage::change(&g.folder, &change)).await
}

async fn reports_route(State(server): State<Server>) -> Response {
    on_game(&server, |g| crate::manage::reports(&g.folder)).await
}

/// A report's screenshot, a JPEG, or 404 for one without.
async fn screenshot_route(State(server): State<Server>, UrlPath(id): UrlPath<i64>) -> Response {
    let shot = move |g: &crate::server::GameFolders| crate::manage::report_screenshot(&g.folder, id);
    on_game_as(&server, shot, |jpeg| match jpeg {
        Some(jpeg) => ([(header::CONTENT_TYPE, "image/jpeg")], jpeg).into_response(),
        None => (StatusCode::NOT_FOUND, "it has no screenshot").into_response(),
    })
    .await
}

/// An invite just made: the link to hand a friend, which only this shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InviteMade {
    pub link: String,
}

/// Makes an invite to the stopped Game, for a server told where friends reach it.
async fn invite_route(State(server): State<Server>) -> Response {
    let Some(address) = server.address().map(str::to_string) else {
        return refused(
            "this server wasn't given its --hostname, so its invites can't say where it is".into(),
        );
    };
    on_game(&server, move |g| {
        crate::manage::make_invite_link(&g.folder, &address).map(|link| InviteMade { link })
    })
    .await
}

/// The largest release an admin can supply.
pub const MAX_RELEASE: usize = 256 << 20;

/// Supplies a release, the body, for one of the stopped Game's missing packages.
async fn supply_route(State(server): State<Server>, zip: axum::body::Bytes) -> Response {
    on_game(&server, move |g| {
        crate::manage::supply_release(&g.packages, &g.folder, &zip)
    })
    .await
}

/// The admin routes, unguarded.
fn routes() -> Router<Server> {
    Router::new()
        .route("/admin/state", get(state_route))
        .route("/admin/stop", post(stop_route))
        .route("/admin/start", post(start_route))
        .route("/admin/game", get(game_route))
        .route("/admin/users", get(users_route))
        .route("/admin/players/{id}/characters", get(characters_route))
        .route("/admin/change", post(change_route))
        .route("/admin/reports", get(reports_route))
        .route("/admin/invites", post(invite_route))
        .route("/admin/reports/{id}/screenshot", get(screenshot_route))
        .route(
            "/admin/packages",
            post(supply_route).layer(axum::extract::DefaultBodyLimit::max(MAX_RELEASE)),
        )
}

/// The admin routes, taking only `token`.
pub fn router(server: Server, token: String) -> Router {
    let token = format!("Bearer {token}");
    routes()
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

/// How many failed logins in a row a name has before each try waits.
pub const FAILS_FREE: u32 = 5;
/// The first wait, which doubles with each failure after.
pub const FIRST_WAIT: Duration = Duration::from_secs(30);
/// The longest wait.
pub const LONGEST_WAIT: Duration = Duration::from_secs(15 * 60);
/// How many names it keeps failures for before it forgets those whose wait is over.
const NAMES_KEPT: usize = 10_000;

/// Failed admin logins by name, which slow the next tries once there are too many in a row.
#[derive(Default)]
pub struct Throttle {
    /// Each name's failures in a row, and till when its next try waits.
    fails: HashMap<String, (u32, Instant)>,
}

impl Throttle {
    /// How long a try for `name` must still wait at `now`, if it must.
    pub fn wait(&self, name: &str, now: Instant) -> Option<Duration> {
        let (_, until) = self.fails.get(&name.trim().to_lowercase())?;
        (*until > now).then(|| *until - now)
    }

    /// Counts a failed login for `name` at `now`.
    pub fn failed(&mut self, name: &str, now: Instant) {
        if self.fails.len() >= NAMES_KEPT {
            self.fails.retain(|_, (_, until)| *until > now);
        }
        let (count, until) = self.fails.entry(name.trim().to_lowercase()).or_insert((0, now));
        *count += 1;
        if *count >= FAILS_FREE {
            let doublings = (*count - FAILS_FREE).min(16);
            *until = now + (FIRST_WAIT * 2u32.pow(doublings)).min(LONGEST_WAIT);
        }
    }

    /// Forgets `name`'s failures, as it logs in.
    pub fn passed(&mut self, name: &str) {
        self.fails.remove(&name.trim().to_lowercase());
    }
}

/// Admin logins, checked against the save file of the Game in `folder`.
struct Logins {
    folder: PathBuf,
    throttle: Mutex<Throttle>,
}

/// Lets a request on to the admin routes only with an admin's login: 401 for a wrong one, which
/// the throttle counts, and 403 for a player who isn't an admin, which it doesn't, as they know
/// their password.
async fn admin_login(State(logins): State<Arc<Logins>>, mut request: Request, next: Next) -> Response {
    let Some(who) = crate::auth::credentials(request.headers()) else {
        return (StatusCode::UNAUTHORIZED, "log in as an admin").into_response();
    };
    let throttle = || logins.throttle.lock().expect("the admin logins' throttle");
    if let Some(wait) = throttle().wait(&who.name, Instant::now()) {
        let secs = wait.as_secs().max(1);
        return (
            StatusCode::TOO_MANY_REQUESTS,
            [(header::RETRY_AFTER, secs.to_string())],
            format!(
                "too many failed logins as {}: try again in {secs} seconds",
                who.name.trim()
            ),
        )
            .into_response();
    }
    let checking = logins.clone();
    let name = who.name.clone();
    let checked = tokio::task::spawn_blocking(move || {
        let failed = |e: String| AdminRefused::Failed(e);
        let game = wanderdelve_game::Game::read(&checking.folder).map_err(|e| failed(e.to_string()))?;
        let saves = wanderdelve_saves::Saves::open(game.save()).map_err(|e| failed(e.to_string()))?;
        crate::auth::admin_log_in(&saves, &who)
    })
    .await
    .unwrap_or_else(|e| Err(AdminRefused::Failed(e.to_string())));
    match checked {
        Ok(id) => {
            throttle().passed(&name);
            request.extensions_mut().insert(LoggedIn(id));
            next.run(request).await
        }
        Err(AdminRefused::Wrong) => {
            throttle().failed(&name, Instant::now());
            (StatusCode::UNAUTHORIZED, AdminRefused::Wrong.to_string()).into_response()
        }
        Err(AdminRefused::NotAdmin(why)) => {
            throttle().passed(&name);
            (StatusCode::FORBIDDEN, why).into_response()
        }
        Err(AdminRefused::Failed(why)) => (StatusCode::INTERNAL_SERVER_ERROR, why).into_response(),
    }
}

/// The admin routes for the server's own port, taking an admin's login, checked against the save
/// file of the Game in `folder`. Serve them only over TLS, as the password comes with each
/// request.
pub fn remote_routes(folder: PathBuf) -> Router<Server> {
    let logins = Arc::new(Logins {
        folder,
        throttle: Mutex::default(),
    });
    routes().layer(middleware::from_fn_with_state(logins, admin_login))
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
    fn failed_logins_wait_longer_and_longer_after_five() {
        let mut throttle = Throttle::default();
        let now = Instant::now();
        for _ in 1..FAILS_FREE {
            throttle.failed("Nev", now);
            assert_eq!(throttle.wait("Nev", now), None);
        }
        throttle.failed("nev", now);
        assert_eq!(throttle.wait("NEV", now), Some(FIRST_WAIT), "the fifth waits");
        assert_eq!(throttle.wait("Ada", now), None, "by name");
        let later = now + FIRST_WAIT;
        assert_eq!(throttle.wait("Nev", later), None);
        throttle.failed("Nev", later);
        assert_eq!(throttle.wait("Nev", later), Some(FIRST_WAIT * 2));
        for _ in 0..20 {
            throttle.failed("Nev", later);
        }
        assert_eq!(throttle.wait("Nev", later), Some(LONGEST_WAIT));
        throttle.passed("Nev");
        assert_eq!(throttle.wait("Nev", later), None);
    }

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

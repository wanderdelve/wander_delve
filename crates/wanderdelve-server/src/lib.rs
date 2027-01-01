//! The game server: the WebSocket players play over, and what it runs on (plans/native-server.md).

pub mod admin;
pub mod auth;
pub mod cli;
pub mod compact;
pub mod connection;
pub mod content;
pub mod create;
pub mod drafting;
pub mod export;
pub mod game;
pub mod import;
pub mod keys;
pub mod lan;
pub mod load_test;
pub mod manage;
pub mod manage_cli;
pub mod motion;
pub mod release;
pub mod reports;
pub mod saver;
pub mod server;
pub mod stamps;
pub mod status;
pub mod tls;

use axum::Router;
use axum::routing::get;
use game::{Game, GameHandle};
use saver::Saver;
use std::future::Future;
use std::sync::Arc;
use wanderdelve_protocol::login::{Credentials, Mode};
use wanderdelve_saves::Saves;
use wanderdelve_world::World;

/// What the routes reach: the game and the save file.
#[derive(Clone)]
pub struct AppState {
    pub game: GameHandle,
    pub saver: Saver,
    pub world: Arc<World>,
    /// What the server says about itself, and how many are playing.
    pub about: Arc<status::About>,
    pub playing: status::Playing,
    /// The players with a character in play.
    pub online: connection::Online,
}

impl AppState {
    /// Who a client plays as, once its login's checked as the server's mode says: the player it
    /// logs in as, or on a trusted server, the one it names. Gives their name.
    pub async fn player(&self, given: Option<Credentials>, named: &str) -> Result<String, String> {
        let who = match given {
            Some(who) => who,
            None if self.about.login == Mode::Trusted => Credentials {
                name: named.into(),
                ..Credentials::default()
            },
            None => return Err("log in with your name and password".into()),
        };
        let name = who.name.trim().to_string();
        self.saver.log_in(who).await?;
        Ok(name)
    }

    /// Starts the game and the saver for a world and its save file.
    pub fn start(world: Arc<World>, saves: Saves) -> AppState {
        AppState::start_logging(world, saves, &game::meter::Logging::default())
    }

    /// Starts them, logging fights as `logging` asks.
    pub fn start_logging(world: Arc<World>, saves: Saves, logging: &game::meter::Logging) -> AppState {
        let about = status::About::of(&world, "");
        AppState::start_about(world, saves, logging, about)
    }

    /// Starts them, logging fights as `logging` asks and saying `about` of the server.
    pub fn start_about(
        world: Arc<World>,
        saves: Saves,
        logging: &game::meter::Logging,
        about: status::About,
    ) -> AppState {
        AppState::start_derived(world, saves, logging, about, None)
    }

    /// Starts them as `start_about` does, keeping what's derived from the ground in a cache on disk,
    /// under a key (`manage::derived_of`), where there is one.
    pub fn start_derived(
        world: Arc<World>,
        saves: Saves,
        logging: &game::meter::Logging,
        mut about: status::About,
        derived: Option<(wanderdelve_ground::derived::Cache, String)>,
    ) -> AppState {
        about.login = auth::mode(&saves).unwrap_or_else(|e| {
            tracing::warn!("couldn't read how players log in, so they log in by name: {e}");
            Default::default()
        });
        let people = saves.people().unwrap_or_else(|e| {
            tracing::warn!("couldn't read who's friends, allies and ignored: {e}");
            wanderdelve_saves::People::default()
        });
        let letters = saves.letters().unwrap_or_else(|e| {
            tracing::warn!("couldn't read the letters: {e}");
            Vec::new()
        });
        let achievements = saves.all_achievements().unwrap_or_else(|e| {
            tracing::warn!("couldn't read the achievements: {e}");
            Vec::new()
        });
        let ways_in = saves.ways_in().unwrap_or_else(|e| {
            tracing::warn!("couldn't read the ways characters came into dungeons: {e}");
            Vec::new()
        });
        let return_stones = saves.return_stones().unwrap_or_else(|e| {
            tracing::warn!("couldn't read characters' return stones: {e}");
            Vec::new()
        });
        let taverns: Vec<String> = wanderdelve_world::hirelings::taverns(&world)
            .into_keys()
            .collect();
        if let Err(e) = saves.keep_rosters(&taverns) {
            tracing::warn!("couldn't drop the rosters of Taverns the World no longer has: {e}");
        }
        let rosters = saves.rosters().unwrap_or_else(|e| {
            tracing::warn!("couldn't read the Taverns' rosters: {e}");
            Default::default()
        });
        let hired = saves.hired().unwrap_or_else(|e| {
            tracing::warn!("couldn't read the hirelings characters manage: {e}");
            Default::default()
        });
        let seed = saves.seed().unwrap_or_else(|e| {
            tracing::warn!("couldn't keep the Game's seed, so its Taverns' rosters are made from none: {e}");
            0
        });
        let saver = Saver::start(saves);
        let game = Game::new(world.clone(), Some(saver.clone()))
            .with_people(people)
            .with_letters(letters)
            .with_achievements(achievements)
            .with_ways_in(ways_in, return_stones)
            .with_taverns(seed, rosters)
            .with_hired(hired)
            .with_logging(logging)
            .with_derived(derived)
            .with_warming()
            .start();
        AppState {
            game,
            saver,
            world,
            about: Arc::new(about),
            playing: status::Playing::default(),
            online: connection::Online::default(),
        }
    }
}

/// The server's routes: the health check, its status, making characters, filing problem reports,
/// and the WebSocket players play over. All but the first two need the Game running. A server
/// with admin logins serves the admin routes too.
pub fn router(server: impl Into<server::Server>) -> Router {
    let server = server.into();
    let routes = Router::new()
        .route("/up", get(|| async { "ok" }))
        .route("/play", get(connection::play))
        .route("/status", get(status::status))
        .route("/characters", get(create::list).post(create::route))
        .route("/characters/{id}/keys", get(keys::get).put(keys::put))
        .route("/content/{hash}", get(content::route))
        .route("/reports", axum::routing::post(reports::post));
    let routes = match (&server.game, server.admin_logins) {
        (Some(game), true) => routes.merge(admin::remote_routes(game.folder.clone())),
        _ => routes,
    };
    routes.with_state(server)
}

/// Serves the routes on `listener`, plain or TLS, until `stop` finishes, then stops the game,
/// saving everyone.
pub async fn serve<L>(
    listener: L,
    server: impl Into<server::Server>,
    stop: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()>
where
    L: axum::serve::Listener,
    L::Addr: std::fmt::Debug,
{
    let server = server.into();
    serve_until(listener, server.clone(), stop).await?;
    server.stop_game().await;
    Ok(())
}

/// Serves the routes on `listener` until `stop` finishes, leaving the game running, as an app
/// does that opens its own game to the network for a while.
pub async fn serve_until<L>(
    listener: L,
    server: impl Into<server::Server>,
    stop: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()>
where
    L: axum::serve::Listener,
    L::Addr: std::fmt::Debug,
{
    axum::serve(listener, router(server))
        .with_graceful_shutdown(stop)
        .await
}

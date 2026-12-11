//! `GET /status`: what a server says about itself to anyone who asks, before any login, for the
//! Join screen's list. The client times the request for its ping.

use axum::Json;
use axum::extract::State;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use wanderdelve_protocol::PROTOCOL_VERSION;
use wanderdelve_protocol::login::Mode;
use wanderdelve_protocol::status::{Package, Status};
use wanderdelve_world::World;

use crate::AppState;

/// The most players a server takes, unless told otherwise.
pub const MAX_PLAYERS: usize = 40;

/// What the host says about the server.
#[derive(Clone, Debug)]
pub struct About {
    /// Its name in the server list, and a line under it.
    pub name: String,
    pub message: String,
    /// The most players it takes at once.
    pub max_players: usize,
    /// The Game it runs, which its save file holds.
    pub game: String,
    /// Its world's name and the hash of its files.
    pub world: String,
    pub world_hash: String,
    /// How players log in, as its save file says.
    pub login: Mode,
    /// Whether players may download its world from it.
    pub downloads: bool,
    /// A Game's packages, its World among them, each a release it hands out as it is. None for
    /// a world run without a Game, which it hands out packed in one zip.
    pub packages: Vec<Served>,
}

/// A package a Game's server runs: named, with its release's hash and size, and where it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Served {
    pub name: String,
    pub version: String,
    pub hash: String,
    pub size: u64,
    pub path: std::path::PathBuf,
}

impl About {
    /// A world's server, named for the world, its Game named game.
    pub fn of(world: &World, game: &str) -> About {
        let world_hash = world.source.hash().unwrap_or_else(|e| {
            tracing::warn!("couldn't hash the world's package: {e}");
            String::new()
        });
        About {
            name: world.name.clone(),
            message: String::new(),
            max_players: MAX_PLAYERS,
            game: game.into(),
            world: world.name.clone(),
            world_hash,
            login: Mode::Trusted,
            downloads: true,
            packages: Vec::new(),
        }
    }
}

/// How many are playing, kept by the connections as they enter and leave.
#[derive(Clone, Debug, Default)]
pub struct Playing(Arc<AtomicUsize>);

impl Playing {
    pub fn count(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }

    /// Counts one more in, unless that's more than max, giving a seat that counts it out as it
    /// goes.
    pub fn sit(&self, max: usize) -> Option<Seat> {
        self.0
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                (n < max).then_some(n + 1)
            })
            .ok()
            .map(|_| Seat(self.clone()))
    }
}

/// One player's place in the count, given up as it's dropped.
pub struct Seat(Playing);

impl Drop for Seat {
    fn drop(&mut self) {
        self.0.0.fetch_sub(1, Ordering::Relaxed);
    }
}

/// The status this server gives.
pub fn status_of(about: &About, players: usize) -> Status {
    let served: Vec<Package> = about
        .packages
        .iter()
        .map(|p| Package {
            name: p.name.clone(),
            version: p.version.clone(),
            hash: p.hash.clone(),
            size: p.size,
            release: true,
        })
        .collect();
    let world = served
        .iter()
        .find(|p| p.hash == about.world_hash)
        .cloned()
        .unwrap_or_else(|| Package {
            name: about.world.clone(),
            version: String::new(),
            hash: about.world_hash.clone(),
            size: 0,
            release: false,
        });
    Status {
        name: about.name.clone(),
        message: about.message.clone(),
        version: env!("CARGO_PKG_VERSION").into(),
        protocol: PROTOCOL_VERSION,
        players,
        max_players: about.max_players,
        game: about.game.clone(),
        packages: if served.is_empty() {
            vec![world.clone()]
        } else {
            served
        },
        world,
        login: about.login,
        downloads: about.downloads && !about.packages.is_empty(),
    }
}

pub async fn status(State(state): State<AppState>) -> Json<Status> {
    Json(status_of(&state.about, state.playing.count()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seats_count_players_up_to_the_most() {
        let p = Playing::default();
        let a = p.sit(2).expect("a seat");
        let b = p.sit(2).expect("another");
        assert!(p.sit(2).is_none(), "full");
        assert_eq!(p.count(), 2);
        drop(a);
        assert_eq!(p.count(), 1);
        let _c = p.sit(2).expect("a freed seat");
        drop(b);
        assert_eq!(p.count(), 1);
    }

    fn about(packages: Vec<Served>) -> About {
        About {
            name: "A server".into(),
            message: String::new(),
            max_players: MAX_PLAYERS,
            game: "Mine".into(),
            world: "Small".into(),
            world_hash: "w".repeat(64),
            login: Mode::Trusted,
            downloads: true,
            packages,
        }
    }

    fn served(name: &str, hash: &str, size: u64) -> Served {
        Served {
            name: name.into(),
            version: "1.2.3".into(),
            hash: hash.into(),
            size,
            path: format!("/packages/{name}.zip").into(),
        }
    }

    #[test]
    fn a_games_server_lists_its_packages_with_their_release_sizes() {
        let world = served("small", &"w".repeat(64), 300);
        let stock = served("stock-bits", &"s".repeat(64), 20);
        let status = status_of(&about(vec![stock.clone(), world.clone()]), 0);
        assert_eq!(
            (status.world.name.as_str(), status.world.version.as_str()),
            ("small", "1.2.3")
        );
        assert_eq!(status.world.size, 300);
        assert!(status.world.release);
        assert_eq!(status.packages.len(), 2);
        assert_eq!(status.packages[0].hash, stock.hash);
        assert!(status.downloads);

        let mut closed = about(vec![world]);
        closed.downloads = false;
        assert!(!status_of(&closed, 0).downloads);
    }

    #[test]
    fn a_world_alone_lists_just_itself() {
        let status = status_of(&about(Vec::new()), 0);
        assert_eq!(status.world.name, "Small");
        assert!(!status.world.release);
        assert_eq!(status.packages, std::slice::from_ref(&status.world));
        assert!(!status.downloads, "it hands out only a Game's releases");
    }
}

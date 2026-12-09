//! `GET /status`: what a server says about itself to anyone who asks, before any login, for the
//! Join screen's list. The client times the request for its ping.

use axum::Json;
use axum::extract::State;
use serde::Serialize;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use wanderdelve_protocol::PROTOCOL_VERSION;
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
}

impl About {
    /// A world's server, named for the world, its Game named game.
    pub fn of(world: &World, game: &str) -> About {
        let world_hash = world.files.hash().unwrap_or_else(|e| {
            tracing::warn!("couldn't hash the world's files: {e}");
            String::new()
        });
        About {
            name: world.name.clone(),
            message: String::new(),
            max_players: MAX_PLAYERS,
            game: game.into(),
            world: world.name.clone(),
            world_hash,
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

/// The status a server gives.
#[derive(Debug, Serialize, serde::Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub name: String,
    pub message: String,
    /// The app's version, which players read, and the protocol's, which must match theirs.
    pub version: String,
    pub protocol: u32,
    pub players: usize,
    pub max_players: usize,
    pub game: String,
    pub world: Package,
    /// Whether players may download what it runs from it.
    pub downloads: bool,
    /// Everything it runs, for the info button. Just the world, until packages.
    pub packages: Vec<Package>,
}

/// Something a server runs, named, with the hash of its files.
#[derive(Clone, Debug, Serialize, serde::Deserialize, PartialEq)]
pub struct Package {
    pub name: String,
    pub hash: String,
}

impl Status {
    pub fn of(about: &About, players: usize) -> Status {
        let world = Package {
            name: about.world.clone(),
            hash: about.world_hash.clone(),
        };
        Status {
            name: about.name.clone(),
            message: about.message.clone(),
            version: env!("CARGO_PKG_VERSION").into(),
            protocol: PROTOCOL_VERSION,
            players,
            max_players: about.max_players,
            game: about.game.clone(),
            packages: vec![world.clone()],
            world,
            downloads: false,
        }
    }
}

pub async fn status(State(state): State<AppState>) -> Json<Status> {
    Json(Status::of(&state.about, state.playing.count()))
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
}

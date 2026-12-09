//! The game's rules, ported from the Go server's `internal` packages: so far `items`, what an
//! item's level gives it (game-server/internal/items), and `rotation`, the order a sim's bots use
//! their abilities in (game-server/internal/rotation).

pub mod combat;
mod error;
pub mod gomath;
pub mod items;
pub mod rotation;
pub mod schemarefs;

pub use error::{Error, Result};

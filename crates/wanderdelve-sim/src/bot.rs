//! A bot: what it knows of the game from the server's messages, how it moves and acts, and the
//! strategies that drive it.

mod state;
#[cfg(test)]
mod state_tests;

pub use state::{Lasting, State, distance};

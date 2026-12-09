//! A bot: what it knows of the game from the server's messages, how it moves and acts, and the
//! strategies that drive it.

mod controls;
#[cfg(test)]
mod controls_tests;
mod state;
#[cfg(test)]
mod state_tests;
#[cfg(test)]
mod test_grounds;
mod walk;
#[cfg(test)]
mod walk_tests;

pub use controls::Controls;
pub use state::{Lasting, State, distance};

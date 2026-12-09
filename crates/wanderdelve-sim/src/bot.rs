//! A bot: what it knows of the game from the server's messages, how it moves and acts, and the
//! strategies that drive it.

mod controls;
#[cfg(test)]
mod controls_tests;
mod log;
mod runner;
#[cfg(test)]
mod runner_tests;
mod state;
#[cfg(test)]
mod state_tests;
mod strategies;
#[cfg(test)]
mod test_grounds;
mod walk;
#[cfg(test)]
mod walk_tests;

pub use controls::Controls;
pub use log::Log;
pub use runner::{ClassOf, Conn, GroundOf, Runner, TICK};
pub use state::{Lasting, State, distance};
pub use strategies::{Config, ConfigError, Strategy, build};

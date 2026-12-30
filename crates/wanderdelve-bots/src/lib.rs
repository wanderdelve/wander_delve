//! Bots that play the game as players do (the Go server's internal/bot): what a bot knows of the
//! game from the server's messages, how it moves and acts, and the strategies that drive it. A bot
//! plays over any connection that meets `Conn`: the sims' in memory, the load test's WebSocket or
//! the app's.

mod controls;
#[cfg(test)]
mod controls_tests;
mod fight;
#[cfg(test)]
mod fight_tests;
mod harm;
#[cfg(test)]
mod harm_tests;
mod hireling;
#[cfg(test)]
mod hireling_tests;
mod log;
mod roles;
#[cfg(test)]
mod roles_tests;
mod rotations;
#[cfg(test)]
mod rotations_tests;
mod runner;
#[cfg(test)]
mod runner_tests;
mod state;
#[cfg(test)]
mod state_tests;
mod strategies;
#[cfg(test)]
mod test_grounds;
mod trail;
#[cfg(test)]
mod trail_tests;
mod upkeep;
#[cfg(test)]
mod upkeep_tests;
mod walk;
#[cfg(test)]
mod walk_tests;

pub use controls::Controls;
pub use fight::Fight;
pub use hireling::{Hireling, Order};
pub use log::Log;
pub use runner::{ClassOf, Conn, GroundOf, Runner, TICK};
pub use state::{Lasting, State, distance};
pub use strategies::{Config, ConfigError, Follow, Strategy, build};
pub use trail::Trail;
pub use upkeep::{SLOPPINESSES, Sloppiness};

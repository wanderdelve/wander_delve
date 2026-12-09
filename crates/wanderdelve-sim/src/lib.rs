//! Bots that play the game as players do, through its messages, and sims that run them through
//! the game in-process, on a clock the sim steps, to size combat (the Go server's internal/bot
//! and internal/sim).

pub mod bot;
pub mod sim;
pub mod table;
pub mod tools;

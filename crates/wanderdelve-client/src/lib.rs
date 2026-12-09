//! The game app's screens: the start screen, Play, Options and the rest, drawn with egui. The
//! `wanderdelve` binary puts them in a window.

pub mod app;
pub mod screen;
pub mod screens;
pub mod theme;

#[cfg(test)]
mod app_tests;
#[cfg(test)]
mod pictures_tests;

pub use app::App;
pub use screen::{Nav, Screen};

/// What every screen can reach: today nothing, later the data folder and the options.
#[derive(Debug, Default)]
pub struct Shared {}

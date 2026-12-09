//! The game app's screens: the start screen, Play, Options and the rest, drawn with egui. The
//! `wanderdelve` binary puts them in a window.

pub mod app;
pub mod folders;
pub mod screen;
pub mod screens;
pub mod theme;

#[cfg(test)]
mod app_tests;
#[cfg(test)]
mod folders_tests;
#[cfg(test)]
mod pictures_tests;

pub use app::App;
pub use folders::Folders;
pub use screen::{Nav, Screen};

/// What every screen can reach: the app's folders, and later the options.
#[derive(Debug)]
pub struct Shared {
    /// Where the app keeps its files.
    pub folders: Folders,
}

impl Shared {
    /// What the screens share, with the app's files in `folders`.
    pub fn new(folders: Folders) -> Shared {
        Shared { folders }
    }
}

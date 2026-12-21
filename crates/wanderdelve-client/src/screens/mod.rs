//! The app's screens, one module each.

#[cfg(feature = "editor")]
pub mod build;
pub mod characters;
pub mod credits;
#[cfg(feature = "editor")]
pub mod edit;
pub mod get_worlds;
pub mod join;
pub mod manage;
pub mod manage_parts;
pub mod manage_remote;
pub mod manage_remote_packages;
pub mod manage_reports;
pub mod manage_target;
pub mod new_character;
pub mod options;
pub mod packages;
pub mod play;
pub mod playing;
#[cfg(feature = "editor")]
pub mod records;
pub mod server;
pub mod start;
#[cfg(feature = "editor")]
mod widgets;

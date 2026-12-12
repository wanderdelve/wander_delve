//! The app's side of the editor: its camera (`fly`) and its terrain as the renderer draws it
//! (`tiles`). The editor's model is `wanderdelve_edit`'s.

pub mod fly;
#[cfg(test)]
mod fly_tests;
pub mod tiles;
#[cfg(test)]
mod tiles_tests;

//! The app's side of the editor: its camera (`fly`), its terrain as the renderer draws it
//! (`tiles`), finding the ground under the cursor (`pick`), the ground brushes as the view runs
//! them (`brush`), and the overlay over ground too steep to walk (`steep`). The editor's model is
//! `wanderdelve_edit`'s.

pub mod brush;
#[cfg(test)]
mod brush_tests;
pub mod fly;
#[cfg(test)]
mod fly_tests;
pub mod pick;
#[cfg(test)]
mod pick_tests;
pub mod steep;
#[cfg(test)]
mod steep_tests;
pub mod tiles;
#[cfg(test)]
mod tiles_tests;

//! A port of the old client's `character/quadruped.js`: not ported yet, so it builds nothing.

use super::super::bodies::Bodies;
use super::super::body::BodyMesh;
use super::super::look::Look;
use super::{Posed, Roles};

/// The mesh of a look on this frame.
pub fn mesh(_look: &Look, _bodies: &Bodies) -> Option<BodyMesh> {
    None
}

/// A look's clips on this frame.
pub fn clips(_look: &Look, _bodies: &Bodies) -> Vec<Posed> {
    Vec::new()
}

/// The clip for each creature role.
pub fn roles(_look: &Look, _bodies: &Bodies) -> Roles {
    Vec::new()
}

//! What points out gathering nodes near you, as the old client's `play/gatherNodes.js` has it:
//! gold motes rising off those you can gather, so a small herb shows in the grass, and off the
//! objects for your quests.

use wanderdelve_render::Camera;
use wanderdelve_render::shapes::Shape;

use crate::clickables::Standing;
use crate::cursors::Kind;

/// The motes rising off those of `standing` that are nodes you can gather or objects for your
/// quests, seen from `camera` at `now` seconds.
pub fn motes(standing: &[Standing], camera: &Camera, now: f64) -> Vec<Shape> {
    standing
        .iter()
        .filter(|s| s.clickable.pointer == Some(Kind::Gather) || s.clickable.glows)
        .flat_map(|s| {
            let [x, middle, z] = s.middle;
            crate::motes::rising([x, middle - s.height / 2.0, z], camera, now)
        })
        .collect()
}

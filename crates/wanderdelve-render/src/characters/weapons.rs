//! Weapons and off-hand items as someone in the game holds them, each from its model
//! (`wanderdelve_models::held` places them).

use std::collections::HashMap;

pub use wanderdelve_models::held::*;

use super::look::Look;
use super::math::V3;

/// The items a humanoid look holds, its weapon's and its off hand's, each in hand and put away,
/// as characterMesh.js's hold and sheathe place them, each made from its model in `models` (by
/// `<kind>-<style>`). One with no model isn't held, and that's said once.
pub fn items_from(look: &Look, models: &HashMap<String, super::gltf::Model>) -> Vec<Item> {
    let made = |kind: &str, colors: [V3; 4], style: &str| {
        let id = format!("{kind}-{style}");
        match models.get(&id) {
            Some(model) => Some(from_model(model, colors)),
            None => {
                static SAID: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
                let mut said = SAID.lock().expect("the warnings' lock");
                if !said.contains(&id) {
                    tracing::warn!("no package has the weapon {id}, so it isn't held");
                    said.push(id);
                }
                None
            }
        }
    };
    items_with(look, &made)
}

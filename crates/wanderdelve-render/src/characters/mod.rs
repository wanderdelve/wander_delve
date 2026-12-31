//! Characters, as the old browser client's `character/` builds them: a look resolved from a
//! recipe (`recipe`), on a body from a characters package (`bodies`), built into a skinned mesh
//! (`body`) with its head (`head`), what it has besides arms and legs (`extras`) and its armor
//! (`armor`), painted by its coloration (`paint`); a creature's body is built by its skeleton's
//! frame (`frames`) instead.

pub mod armor;
pub mod beast_export;
pub mod body;
pub mod cast;
pub mod creature_source;
pub mod export;
pub mod extras;
pub mod figures;
pub mod frames;
pub mod head;
pub mod import;
pub mod people;
pub mod source;
pub mod toon;
pub mod weapon_builder;
pub mod weapons;

pub use wanderdelve_models::{
    assemble, bodies, clips, gltf, look, math, mesh, paint, posed, quat, rules, vary,
};

pub use bodies::{Bodies, BodyDef};
pub use body::{BodyMesh, Bone, body_mesh, skeleton};
pub use look::Look;
pub use recipe::{resolve_recipe, resolve_recipe_value};

/// Looks resolved from recipes, a creature on a frame sized by the frame's builder.
pub mod recipe {
    pub use wanderdelve_models::recipe::*;

    use serde_json::{Map, Value};

    use super::{Bodies, Look};

    /// A look with every choice made, as JSON (the models' `resolve_recipe_value`).
    pub fn resolve_recipe_value(
        own: &Value,
        bodies: &Bodies,
        random: &mut dyn FnMut() -> f64,
    ) -> Map<String, Value> {
        wanderdelve_models::recipe::resolve_recipe_value(own, bodies, &super::frames::native_height, random)
    }

    /// A look with every choice made, as a Look (the models' `resolve_recipe`).
    pub fn resolve_recipe(own: &Value, bodies: &Bodies, random: &mut dyn FnMut() -> f64) -> Look {
        wanderdelve_models::recipe::resolve_recipe(own, bodies, &super::frames::native_height, random)
    }
}

#[cfg(test)]
mod assemble_tests;
#[cfg(test)]
mod body_tests;
#[cfg(test)]
mod cast_tests;
#[cfg(test)]
mod clips_tests;
#[cfg(test)]
mod export_tests;
#[cfg(test)]
mod figures_tests;
#[cfg(test)]
mod import_tests;
#[cfg(test)]
mod people_tests;
#[cfg(test)]
mod posed_tests;
#[cfg(test)]
mod recipe_tests;
#[cfg(test)]
mod source_tests;
pub mod swing_check;
#[cfg(test)]
mod swing_check_tests;
#[cfg(test)]
mod toon_tests;
#[cfg(test)]
mod vary_tests;
#[cfg(test)]
mod weapons_tests;

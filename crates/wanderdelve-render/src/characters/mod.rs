//! Characters, as the old browser client's `character/` builds them: a look resolved from a
//! recipe (`recipe`), on a body from a characters package (`bodies`), built into a skinned mesh
//! (`body`) with its head (`head`), what it has besides arms and legs (`extras`) and its armor
//! (`armor`), painted by its coloration (`paint`); a creature's body is built by its skeleton's
//! frame (`frames`) instead.

pub mod armor;
pub mod assemble;
pub mod bodies;
pub mod body;
pub mod cast;
pub mod clips;
pub mod export;
pub mod extras;
pub mod figures;
pub mod frames;
pub mod gltf;
pub mod head;
pub mod import;
pub mod look;
pub mod math;
pub mod mesh;
pub mod paint;
pub mod people;
pub mod posed;
mod quat;
pub mod recipe;
pub mod source;
pub mod toon;
pub mod vary;
pub mod weapons;

pub use bodies::{Bodies, BodyDef};
pub use body::{BodyMesh, Bone, body_mesh, skeleton};
pub use look::Look;
pub use recipe::{resolve_recipe, resolve_recipe_value};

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
mod gltf_tests;
#[cfg(test)]
mod import_tests;
#[cfg(test)]
mod paint_tests;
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

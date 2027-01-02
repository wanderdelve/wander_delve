//! Characters' and creatures' models as the game reads them. A body file and a look say what a
//! character is; a glTF model, put together for the look, gives its mesh, painted by area in its
//! colors and moved by its clips. `import` reads the model repos' files into package models. The
//! builders that make the models use these types too.

pub mod assemble;
pub mod bodies;
pub mod body;
pub mod clips;
pub mod files;
pub mod gltf;
pub mod held;
pub mod import;
pub mod look;
pub mod math;
pub mod mesh;
pub mod offers;
pub mod paint;
pub mod posed;
pub mod quat;
pub mod recipe;
pub mod rules;
pub mod vary;

pub use bodies::{Bodies, BodyDef};
pub use body::{BodyMesh, Bone};
pub use look::Look;
pub use recipe::{resolve_recipe, resolve_recipe_value};

#[cfg(test)]
mod body_tests;
#[cfg(test)]
mod coloration_tests;
#[cfg(test)]
mod gltf_tests;
#[cfg(test)]
mod offers_tests;
#[cfg(test)]
mod paint_tests;
#[cfg(test)]
mod rules_tests;

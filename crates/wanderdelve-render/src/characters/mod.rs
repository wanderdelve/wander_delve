//! Characters as the game draws them: each unit's look filled in from its recipe (`recipe`), on a
//! body from a package (`bodies`), put together from the package's model of it (`assemble`),
//! posed by its clips (`clips`) and holding its items (`weapons`), kept as a figure (`cast`,
//! `figures`). The models come from the model repos, read in by `import`.

pub mod cast;
pub mod figures;
pub mod weapons;

pub use wanderdelve_models::{
    assemble, bodies, body, clips, gltf, import, look, math, mesh, paint, posed, quat, recipe, rules, vary,
};

pub use bodies::{Bodies, BodyDef};
pub use body::{BodyMesh, Bone};
pub use look::Look;

#[cfg(test)]
mod assemble_tests;
#[cfg(test)]
mod cast_tests;
#[cfg(test)]
mod clips_tests;
#[cfg(test)]
mod figures_tests;
#[cfg(test)]
mod posed_tests;
#[cfg(test)]
mod recipe_tests;
pub mod swing_check;
#[cfg(test)]
mod swing_check_tests;
#[cfg(test)]
mod vary_tests;
#[cfg(test)]
mod weapons_tests;

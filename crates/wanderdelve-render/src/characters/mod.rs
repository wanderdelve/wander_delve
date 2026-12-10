//! Characters, as the old browser client's `character/` builds them: a look resolved from a
//! recipe (`recipe`), on a body from a characters package (`bodies`).

pub mod bodies;
pub mod look;
pub mod math;
pub mod recipe;

pub use bodies::{Bodies, BodyDef};
pub use look::Look;
pub use recipe::{resolve_recipe, resolve_recipe_value};

#[cfg(test)]
mod recipe_tests;

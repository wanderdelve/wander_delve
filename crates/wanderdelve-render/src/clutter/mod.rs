//! Ground clutter: small walk-through plants and stones, worked out for each cell of a tile from
//! its ground and water where it's drawn, never stored, so it's the same every time. Its kinds are
//! objects in packages, named by the rules as a variant set or a kind; every instance gets its own
//! variant, size and turn, and its colours from its kind's ranges. Where each grows is `place.rs`.

pub mod cells;
pub mod covers;
pub mod place;

#[cfg(test)]
mod tests;

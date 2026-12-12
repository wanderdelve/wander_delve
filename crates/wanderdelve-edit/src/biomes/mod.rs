//! A Land's biomes: each cell's worked out from the biomes painted on its 64 ft squares, and
//! where none is painted, from the kind of ground it is and its climate.

pub mod bake;
pub mod climate;
pub mod kinds;
pub mod land;
pub mod paint;
pub mod seeds;

pub use seeds::*;

//! The ground: each tile's heights and colours on the GPU, drawn from one shared grid.

pub mod cdlod;
pub mod colors;
pub mod loader;
pub mod tiles;

#[cfg(test)]
mod cdlod_tests;
#[cfg(test)]
mod colors_tests;
#[cfg(test)]
mod loader_tests;
#[cfg(test)]
mod tiles_tests;

pub use tiles::TileSource;

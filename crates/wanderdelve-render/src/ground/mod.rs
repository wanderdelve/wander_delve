//! The ground: each tile's heights and colours on the GPU, drawn from one shared grid.

pub mod cave_decals;
pub mod cave_veins;
pub mod caves;
pub mod cdlod;
pub mod cliffs;
pub mod colors;
pub mod far;
pub mod features;
pub mod holes;
pub mod loader;
pub mod noise;
pub mod paint_maps;
pub mod skyline;
pub mod textures;
pub mod tiles;
pub mod water;
pub mod ways;

#[cfg(test)]
mod cave_decals_tests;
#[cfg(test)]
mod caves_tests;
#[cfg(test)]
mod cdlod_tests;
#[cfg(test)]
mod cliffs_tests;
#[cfg(test)]
mod colors_tests;
#[cfg(test)]
mod far_tests;
#[cfg(test)]
mod features_tests;
#[cfg(test)]
mod holes_tests;
#[cfg(test)]
mod loader_tests;
#[cfg(test)]
mod noise_tests;
#[cfg(test)]
mod paint_maps_tests;
#[cfg(test)]
mod skyline_tests;
#[cfg(test)]
mod textures_tests;
#[cfg(test)]
mod tiles_tests;
#[cfg(test)]
mod water_tests;
#[cfg(test)]
mod ways_tests;

pub use tiles::TileSource;

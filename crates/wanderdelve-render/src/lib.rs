//! The game's renderer: draws a world on the GPU with wgpu, in feet, y up.
//!
//! A frame is a plain list of passes drawn in order (`Pass`), over one set of frame uniforms: the
//! camera, the fog and the sky's colors. Depth is reversed-Z with no far plane, so it's as precise a
//! mile off as at your feet. Every pipeline is built when its pass is made, so no frame waits on a
//! shader compiling.

pub mod budget;
pub mod camera;
pub mod characters;
pub mod clutter;
pub mod day_night;
pub mod frame;
#[cfg(test)]
mod frame_tests;
pub mod gpu;
pub mod gpu_times;
pub mod ground;
pub mod lighting;
pub mod looks;
pub mod masses;
pub mod objects;
pub mod offscreen;
pub mod particles;
pub mod passes;
pub mod plans;
pub mod renderer;
pub mod scenery;
pub mod settings;
pub mod shapes;
pub mod sky;
pub mod slabs;
pub mod structures;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod thumbnails;
pub mod timing;
pub mod views;

pub use camera::Camera;
pub use frame::{Fog, Within};
pub use gpu::Gpu;
pub use offscreen::Offscreen;
pub use renderer::Renderer;
pub use settings::Settings;

#[cfg(test)]
mod budget_tests;
#[cfg(test)]
mod camera_tests;
#[cfg(test)]
mod day_night_tests;
#[cfg(test)]
mod looks_tests;
#[cfg(test)]
mod particles_tests;
#[cfg(test)]
mod renderer_tests;
#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod shaders_tests;
#[cfg(test)]
mod shapes_tests;
#[cfg(test)]
mod testworld;
#[cfg(test)]
mod views_tests;

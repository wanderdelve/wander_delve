//! The passes a frame draws, in order.

use crate::budget::Budget;
use crate::ground::loader::Shared;
use crate::{Camera, Gpu, Settings};

pub mod caves;
pub mod clutter;
pub mod ground;
pub mod objects;
pub mod particles;
pub mod sea;
pub mod shapes;
pub mod sky;
pub mod skyline;
pub mod slabs;
pub mod stretch;

/// What a pass needs to build its pipelines: the device, the frame's bind group layout (group 0
/// in every pass) and the targets' formats.
pub struct Context<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub frame_layout: &'a wgpu::BindGroupLayout,
}

/// What a pass may look at as a frame's made, before it's drawn.
pub struct Prepare<'a> {
    pub gpu: &'a Gpu,
    pub camera: &'a Camera,
    pub settings: &'a Settings,
    /// Where the ground comes from, or None for no ground.
    pub ground: Option<&'a Shared>,
    /// Ability effects' particles, or None for none.
    pub particles: Option<&'a crate::particles::SharedParticles>,
    /// Ability effects' shapes, or None for none.
    pub shapes: Option<&'a crate::shapes::SharedShapes>,
    /// The frame's time for making what's drawn.
    pub budget: &'a mut Budget,
}

/// One pass of a frame. It builds its pipelines when it's made, so drawing never waits on a
/// shader. Each frame it prepares what it draws, then draws into the frame's main color and depth
/// targets with the frame's uniforms bound as group 0.
pub trait Pass {
    fn name(&self) -> &'static str;
    fn prepare(&mut self, _prepare: &mut Prepare<'_>) {}
    /// Whether it's still making ready what it would draw.
    fn busy(&self) -> bool {
        false
    }
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>);
}

/// The frame's shared shader code, then a pass's own.
pub fn source(own: &str) -> String {
    format!("{}\n{own}", include_str!("frame.wgsl"))
}

/// Every shader's source by name, for checking them without a GPU.
pub fn sources() -> Vec<(&'static str, String)> {
    vec![
        ("sky", source(include_str!("sky.wgsl"))),
        ("skyline", source(include_str!("skyline.wgsl"))),
        ("sea", source(include_str!("sea.wgsl"))),
        ("ground", source(include_str!("ground.wgsl"))),
        ("caves", source(include_str!("caves.wgsl"))),
        ("slabs", source(include_str!("slabs.wgsl"))),
        ("objects", source(include_str!("objects.wgsl"))),
        ("clutter", source(include_str!("clutter.wgsl"))),
        ("water", source(include_str!("water.wgsl"))),
        ("particles", source(include_str!("particles.wgsl"))),
        ("shapes", source(include_str!("shapes.wgsl"))),
        ("stretch", include_str!("stretch.wgsl").to_owned()),
    ]
}

/// A pass's shader: the frame's shared code, then its own.
pub fn shader(context: &Context<'_>, name: &str, own: &str) -> wgpu::ShaderModule {
    let source = source(own);
    context.device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(name),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

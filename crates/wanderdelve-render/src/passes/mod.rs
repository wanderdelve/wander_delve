//! The passes a frame draws, in order.

pub mod sky;
pub mod stretch;

/// What a pass needs to build its pipelines: the device, the frame's bind group layout (group 0
/// in every pass) and the targets' formats.
pub struct Context<'a> {
    pub device: &'a wgpu::Device,
    pub frame_layout: &'a wgpu::BindGroupLayout,
}

/// One pass of a frame. It builds its pipelines when it's made, so drawing never waits on a
/// shader, and draws into the frame's main color and depth targets with the frame's uniforms
/// bound as group 0.
pub trait Pass {
    fn name(&self) -> &'static str;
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

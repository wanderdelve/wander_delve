//! The passes a frame draws, in order.

pub mod sky;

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

/// A pass's shader: the frame's shared code, then its own.
pub fn shader(context: &Context<'_>, name: &str, own: &str) -> wgpu::ShaderModule {
    let source = format!("{}\n{own}", include_str!("frame.wgsl"));
    context.device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(name),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

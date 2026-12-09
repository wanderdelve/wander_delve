//! Draws a frame: the passes in order, over the frame's uniforms.

use wgpu::util::DeviceExt;

use crate::frame::FrameUniforms;
use crate::passes::sky::SkyPass;
use crate::passes::{Context, Pass};
use crate::sky::Sky;
use crate::{Camera, Fog, Gpu};

/// What the renderer draws into. Not sRGB: colors are worked out in sRGB as the old client works
/// them out, and written as they are.
pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Depth, reversed: 1 at the near plane, 0 at infinity, nearer things greater.
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Samples a pixel, for smooth edges.
pub const SAMPLES: u32 = 4;

/// The renderer: its passes, in the order they draw, and what they share.
pub struct Renderer {
    pub fog: Fog,
    pub sky: Sky,
    uniforms: wgpu::Buffer,
    frame: wgpu::BindGroup,
    passes: Vec<Box<dyn Pass>>,
    targets: Option<Targets>,
}

/// The frame's own targets, many samples a pixel, resolved into what it's drawn for.
struct Targets {
    size: (u32, u32),
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
}

impl Renderer {
    /// A renderer with every pass's pipeline built.
    pub fn new(gpu: &Gpu) -> Renderer {
        let sky = Sky::day();
        let fog = Fog::PLAY;
        let camera = Camera {
            at: glam::Vec3::ZERO,
            heading: 0.0,
            tilt: 0.0,
            fov: 60.0,
            aspect: 1.0,
        };
        let uniforms = gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("frame"),
            contents: bytemuck::bytes_of(&FrameUniforms::new(&camera, fog, &sky)),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let frame_layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("frame"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });
        let frame = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        let context = Context {
            device: &gpu.device,
            frame_layout: &frame_layout,
        };
        let passes: Vec<Box<dyn Pass>> = vec![Box::new(SkyPass::new(&context))];
        Renderer {
            fog,
            sky,
            uniforms,
            frame,
            passes,
            targets: None,
        }
    }

    /// The passes' names, in the order they draw.
    pub fn passes(&self) -> Vec<&'static str> {
        self.passes.iter().map(|pass| pass.name()).collect()
    }

    /// Draws what `camera` sees into `target`, `size` pixels, of `COLOR_FORMAT`.
    pub fn draw(&mut self, gpu: &Gpu, camera: &Camera, target: &wgpu::TextureView, size: (u32, u32)) {
        let uniforms = FrameUniforms::new(camera, self.fog, &self.sky);
        gpu.queue
            .write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));
        if self.targets.as_ref().is_none_or(|targets| targets.size != size) {
            self.targets = Some(Targets::new(gpu, size));
        }
        let targets = self.targets.as_ref().expect("just made");
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.color,
                    depth_slice: None,
                    resolve_target: Some(target),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &targets.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.frame, &[]);
            for each in &self.passes {
                each.draw(&mut pass);
            }
        }
        gpu.queue.submit([encoder.finish()]);
    }
}

impl Targets {
    fn new(gpu: &Gpu, size: (u32, u32)) -> Targets {
        let texture = |label, format| {
            gpu.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: size.0,
                        height: size.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: SAMPLES,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        Targets {
            size,
            color: texture("color", COLOR_FORMAT),
            depth: texture("depth", DEPTH_FORMAT),
        }
    }
}

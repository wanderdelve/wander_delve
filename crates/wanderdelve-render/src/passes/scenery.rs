//! The scenery round a dungeon (`scenery.wgsl`), drawn where the renderer has a backdrop.

use crate::passes::{Context, Pass, Prepare, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT};
use crate::scenery::Scenery;

/// The rings and parts round each the shader draws: two triangles a part.
const VERTICES: u32 = 64 * 128 * 6;

/// The scenery as the shader reads it.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    place: [f32; 4],
    kind: [u32; 4],
}

pub struct SceneryPass {
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

/// Which a scenery is, as the shader numbers them.
fn number(s: Scenery) -> u32 {
    Scenery::ALL.iter().position(|(k, _)| *k == s).unwrap_or(0) as u32
}

impl SceneryPass {
    pub fn new(context: &Context<'_>) -> SceneryPass {
        let device = context.device;
        let module = shader(context, "scenery", include_str!("scenery.wgsl"));
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scenery"),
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
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scenery"),
            size: std::mem::size_of::<Uniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scenery"),
            layout: &uniform_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scenery"),
            bind_group_layouts: &[Some(context.frame_layout), Some(&uniform_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("scenery"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(COLOR_FORMAT.into())],
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: context.samples,
                ..Default::default()
            },
            multiview_mask: None,
            cache: context.cache,
        });
        SceneryPass {
            pipeline,
            uniform,
            bind,
        }
    }
}

impl Pass for SceneryPass {
    fn name(&self) -> &'static str {
        "scenery"
    }

    fn prepare(&mut self, prepare: &mut Prepare<'_>) {
        let Some(b) = prepare.backdrop else {
            return;
        };
        let [x, z] = b.middle();
        let u = Uniform {
            place: [x, z, b.inner_ft(), b.foot_ft],
            kind: [number(b.scenery), 0, 0, 0],
        };
        prepare
            .gpu
            .queue
            .write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, &self.bind, &[]);
        pass.draw(0..VERTICES, 0..1);
    }
}

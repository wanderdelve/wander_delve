//! The open sea under the ground (`sea.wgsl`), left out over the cave networks near, whose rock
//! may lie under it.

use bytemuck::Zeroable;

use crate::ground::loader::Shared;
use crate::ground::tiles::CaveNetwork;
use crate::passes::caves::gap;
use crate::passes::{Context, Pass, Prepare, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT};

/// How many cave networks' boxes the sea's left out over, the nearest.
const HOLES: usize = 16;

/// The boxes the sea's left out over, as the shader reads them: how many, then each one's west,
/// north, east and south edges.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Holes {
    count: [u32; 4],
    boxes: [[f32; 4]; HOLES],
}

pub struct SeaPass {
    pipeline: wgpu::RenderPipeline,
    holes: wgpu::Buffer,
    bind: wgpu::BindGroup,
    /// The source the networks are of, and its networks.
    /// The caves of the ground drawn, and its version of them.
    networks: Option<(Shared, u64, Vec<CaveNetwork>)>,
}

impl SeaPass {
    pub fn new(context: &Context<'_>) -> SeaPass {
        let device = context.device;
        let module = shader(context, "sea", include_str!("sea.wgsl"));
        let holes_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sea holes"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let holes = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sea holes"),
            size: std::mem::size_of::<Holes>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sea holes"),
            layout: &holes_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: holes.as_entire_binding(),
            }],
        });
        let layout = context
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("sea"),
                bind_group_layouts: &[Some(context.frame_layout), Some(&holes_layout)],
                immediate_size: 0,
            });
        let pipeline = context
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("sea"),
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
                // Seen from under it too, in caves under the sea.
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
        SeaPass {
            pipeline,
            holes,
            bind,
            networks: None,
        }
    }
}

impl Pass for SeaPass {
    fn name(&self) -> &'static str {
        "sea"
    }

    fn prepare(&mut self, prepare: &mut Prepare<'_>) {
        let mut holes = Holes::zeroed();
        if let Some(source) = prepare.ground {
            let version = source.caves_version();
            if !self
                .networks
                .as_ref()
                .is_some_and(|(s, v, _)| std::sync::Arc::ptr_eq(s, source) && *v == version)
            {
                self.networks = Some((source.clone(), version, source.caves()));
            }
            let at = prepare.camera.at;
            let sight = prepare.settings.sight_ft;
            let mut near: Vec<(f32, &CaveNetwork)> = self
                .networks
                .iter()
                .flat_map(|(_, _, n)| n)
                .map(|n| (gap(n, at.x, at.z), n))
                .filter(|(g, _)| *g <= sight)
                .collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (k, (_, n)) in near.iter().take(HOLES).enumerate() {
                let b = n.bounds;
                holes.boxes[k] = [b[0], b[2], b[3], b[5]];
                holes.count[0] = k as u32 + 1;
            }
        } else {
            self.networks = None;
        }
        prepare
            .gpu
            .queue
            .write_buffer(&self.holes, 0, bytemuck::bytes_of(&holes));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, &self.bind, &[]);
        pass.draw(0..6, 0..1);
    }
}

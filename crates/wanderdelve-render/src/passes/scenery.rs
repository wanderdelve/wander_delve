//! The scenery round a dungeon (`scenery.wgsl`), drawn where the renderer has a backdrop.

use crate::passes::{Context, Pass, Prepare, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT};
use crate::scenery::Scenery;

/// The rings and parts round each the shader draws: two triangles a part.
const VERTICES: u32 = 96 * 256 * 6;
/// The trees the shader puts, and each one's corners: two triangles a side.
const TREES: u32 = 12000;
const TREE_VERTICES: u32 = 7 * 8 * 3;

/// The scenery as the shader reads it.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    place: [f32; 4],
    kind: [u32; 4],
}

pub struct SceneryPass {
    pipeline: wgpu::RenderPipeline,
    trees: wgpu::RenderPipeline,
    /// Whether the scenery has trees, and a sea round it.
    wooded: bool,
    sea: bool,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

/// The pipeline drawing with the shader's vertex and fragment `entries`.
fn make(
    device: &wgpu::Device,
    context: &Context<'_>,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    entries: (&str, &str),
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("scenery"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(entries.0),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(entries.1),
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
    })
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
        let pipeline = make(device, context, &layout, &module, ("vs", "fs"));
        let trees = make(device, context, &layout, &module, ("vs_trees", "fs_trees"));
        SceneryPass {
            pipeline,
            trees,
            wooded: false,
            sea: false,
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
            self.wooded = false;
            self.sea = false;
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
        self.wooded = matches!(b.scenery, Scenery::PineMountains | Scenery::DeepForest);
        self.sea = b.scenery == Scenery::TinyIsland;
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, &self.bind, &[]);
        // The island's sea is the grid again, flat, over the sand it sinks under.
        pass.draw(0..VERTICES, 0..if self.sea { 2 } else { 1 });
        if self.wooded {
            pass.set_pipeline(&self.trees);
            pass.draw(0..TREE_VERTICES, 0..TREES);
        }
    }
}

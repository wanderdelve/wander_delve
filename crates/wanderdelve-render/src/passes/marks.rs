//! The marks over NPCs' heads (`marks.wgsl`), drawn last, testing depth but not writing it, so
//! whatever stands nearer the camera hides them.

use bytemuck::{Pod, Zeroable};
use glam::{Vec3, Vec4};

use crate::passes::{Context, Pass, Prepare, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT};

/// The most marks drawn in a frame.
pub const CAPACITY: usize = 256;

/// Which mark it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    /// A !.
    Bang,
    /// A ?.
    Ask,
}

/// A mark to draw over a head.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    /// Where it stands, over the head: it's hidden by what's nearer the camera than this.
    pub at: Vec3,
    /// How far up the screen from `at` its foot is, as a share of the picture's height.
    pub lift: f32,
    /// How tall it is, as a share of the picture's height.
    pub height: f32,
    pub glyph: Glyph,
    /// Its colour, each channel from 0 to 1.
    pub color: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Instance {
    at: Vec4,
    look: Vec4,
    kind: Vec4,
}

impl Instance {
    fn of(mark: &Mark) -> Instance {
        let [r, g, b] = mark.color;
        Instance {
            at: mark.at.extend(mark.lift),
            look: Vec4::new(r, g, b, mark.height),
            kind: Vec4::new(f32::from(u8::from(mark.glyph == Glyph::Ask)), 0.0, 0.0, 0.0),
        }
    }
}

pub struct MarkPass {
    pipeline: wgpu::RenderPipeline,
    bind: wgpu::BindGroup,
    view: wgpu::Buffer,
    marks: wgpu::Buffer,
    /// The marks sent, to draw.
    count: u32,
}

impl MarkPass {
    pub fn new(context: &Context<'_>) -> MarkPass {
        let device = context.device;
        let module = shader(context, "marks", include_str!("marks.wgsl"));
        let view = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("marks' view"),
            size: std::mem::size_of::<Vec4>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let marks = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("marks"),
            size: (CAPACITY * std::mem::size_of::<Instance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("marks"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("marks"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: view.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("marks"),
            bind_group_layouts: &[Some(context.frame_layout), Some(&layout)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
        let blend = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("marks"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR_FORMAT,
                    blend: Some(wgpu::BlendState {
                        color: blend,
                        alpha: blend,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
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
        MarkPass {
            pipeline,
            bind,
            view,
            marks,
            count: 0,
        }
    }
}

impl Pass for MarkPass {
    fn name(&self) -> &'static str {
        "marks"
    }

    fn prepare(&mut self, prepare: &mut Prepare<'_>) {
        let marks: Vec<Instance> = prepare.marks.iter().take(CAPACITY).map(Instance::of).collect();
        self.count = marks.len() as u32;
        if marks.is_empty() {
            return;
        }
        let queue = &prepare.gpu.queue;
        queue.write_buffer(&self.marks, 0, bytemuck::cast_slice(&marks));
        let aspect = Vec4::new(prepare.camera.aspect, 0.0, 0.0, 0.0);
        queue.write_buffer(&self.view, 0, bytemuck::bytes_of(&aspect));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.count == 0 {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_vertex_buffer(0, self.marks.slice(..));
        pass.draw(0..6, 0..self.count);
    }
}

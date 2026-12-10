//! Characters (`characters/figures.rs`, `characters.wgsl`): each body's mesh put on the GPU the
//! first time a figure wears it and kept while figures do, and every figure's bones in one buffer,
//! written each frame, each figure drawn from its own.

use std::collections::{HashMap, HashSet};

use wgpu::util::DeviceExt;

use crate::characters::figures::FigureVertex;
use crate::passes::{Context, Pass, Prepare, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT, SAMPLES};

/// A mat4's bytes.
const MATRIX_BYTES: u64 = 64;

/// A mesh on the GPU, and how many corners.
struct Mesh {
    buffer: wgpu::Buffer,
    count: u32,
}

pub struct CharacterPass {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    /// Every figure's bones, as many as it holds, and the group binding it.
    bones: wgpu::Buffer,
    capacity: u64,
    bind: wgpu::BindGroup,
    /// Each figure's first bone, as an instance.
    firsts: wgpu::Buffer,
    meshes: HashMap<u64, Mesh>,
    /// This frame's draws: a mesh, and which first bone in `firsts`.
    draws: Vec<(u64, u32)>,
}

/// The bones buffer holding `capacity` matrices, and the group binding it.
fn bones_buffer(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    capacity: u64,
) -> (wgpu::Buffer, wgpu::BindGroup) {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("figures' bones"),
        size: capacity * MATRIX_BYTES,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("figures' bones"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    });
    (buffer, bind)
}

/// The most figures drawn at once.
const MOST_FIGURES: u64 = 1024;

impl CharacterPass {
    pub fn new(context: &Context<'_>) -> CharacterPass {
        let device = context.device;
        let module = shader(context, "characters", include_str!("characters.wgsl"));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("figures' bones"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("characters"),
            bind_group_layouts: &[Some(context.frame_layout), Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("characters"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[
                    Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<FigureVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x3, 1 => Float32x3, 2 => Uint16x4, 3 => Float32x4,
                            4 => Float32, 5 => Float32x3
                        ],
                    }),
                    Some(wgpu::VertexBufferLayout {
                        array_stride: 4,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![6 => Uint32],
                    }),
                ],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(COLOR_FORMAT.into())],
            }),
            // Seen from both sides, as the old client's flat-shaded bodies are.
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        });
        let capacity = 256;
        let (bones, bind) = bones_buffer(device, &layout, capacity);
        let firsts = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("figures' first bones"),
            size: MOST_FIGURES * 4,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        CharacterPass {
            pipeline,
            layout,
            bones,
            capacity,
            bind,
            firsts,
            meshes: HashMap::new(),
            draws: Vec::new(),
        }
    }
}

impl Pass for CharacterPass {
    fn name(&self) -> &'static str {
        "characters"
    }

    fn prepare(&mut self, prepare: &mut Prepare<'_>) {
        self.draws.clear();
        let Some(figures) = prepare.figures else {
            self.meshes.clear();
            return;
        };
        let figures = figures.lock().expect("the figures' lock");
        let device = &prepare.gpu.device;
        let mut matrices: Vec<[f32; 16]> = Vec::new();
        let mut firsts: Vec<u32> = Vec::new();
        let mut worn = HashSet::new();
        for figure in figures.iter().take(MOST_FIGURES as usize) {
            let mesh = &figure.mesh;
            if mesh.vertices.is_empty() || figure.matrices.len() < mesh.bones {
                continue;
            }
            worn.insert(mesh.id);
            self.meshes.entry(mesh.id).or_insert_with(|| Mesh {
                buffer: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("figure"),
                    contents: bytemuck::cast_slice(&mesh.vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
                count: mesh.vertices.len() as u32,
            });
            self.draws.push((mesh.id, firsts.len() as u32));
            firsts.push(matrices.len() as u32);
            matrices.extend(&figure.matrices);
        }
        self.meshes.retain(|id, _| worn.contains(id));
        if matrices.is_empty() {
            return;
        }
        if matrices.len() as u64 > self.capacity {
            self.capacity = (matrices.len() as u64).next_power_of_two();
            (self.bones, self.bind) = bones_buffer(device, &self.layout, self.capacity);
        }
        let queue = &prepare.gpu.queue;
        queue.write_buffer(&self.bones, 0, bytemuck::cast_slice(&matrices));
        queue.write_buffer(&self.firsts, 0, bytemuck::cast_slice(&firsts));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.draws.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_vertex_buffer(1, self.firsts.slice(..));
        for (id, k) in &self.draws {
            if let Some(mesh) = self.meshes.get(id) {
                pass.set_vertex_buffer(0, mesh.buffer.slice(..));
                pass.draw(0..mesh.count, *k..*k + 1);
            }
        }
    }
}

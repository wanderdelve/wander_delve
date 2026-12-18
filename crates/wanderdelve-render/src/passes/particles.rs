//! Ability effects' particles (`particles.rs`), drawn last, over everything, testing depth but
//! not writing it. The stock effects sheet's cells are the layers of a texture array, so a cell's
//! smaller copies never take in its neighbours'.

use std::sync::{Arc, Mutex};

use bytemuck::{Pod, Zeroable};
use glam::{Vec3, Vec4};
use wgpu::util::DeviceExt;

use crate::particles::{CAPACITY, Particle, Particles, STOCK_SHEET_PNG, stock_sheet};
use crate::passes::{Context, Pass, Prepare, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT};

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Look {
    right: Vec4,
    up: Vec4,
}

pub struct ParticlePass {
    pipeline: wgpu::RenderPipeline,
    bind: wgpu::BindGroup,
    look: wgpu::Buffer,
    ring: wgpu::Buffer,
    /// Which particles it last sent, and whether any are to be seen.
    sent: Option<(usize, u64)>,
    drawing: bool,
}

/// Each cell of the stock sheet, square, as its own picture, and its smaller copies: one channel,
/// layer by layer, each layer's levels together.
pub fn sheet_layers() -> (u32, u32, Vec<u8>) {
    let sheet = stock_sheet();
    let picture = image::load_from_memory(STOCK_SHEET_PNG)
        .expect("the stock sheet reads")
        .to_luma8();
    let side = picture.width() / sheet.columns;
    let mut levels = 0;
    let mut out = Vec::new();
    for cell in 0..sheet.columns * sheet.rows {
        let (cx, cy) = ((cell % sheet.columns) * side, (cell / sheet.columns) * side);
        let mut level: Vec<u8> = (0..side * side)
            .map(|i| picture.get_pixel(cx + i % side, cy + i / side).0[0])
            .collect();
        let mut at = side as usize;
        levels = 0;
        loop {
            out.extend_from_slice(&level);
            levels += 1;
            if at == 1 {
                break;
            }
            let half = at / 2;
            level = (0..half * half)
                .map(|i| {
                    let (x, y) = (2 * (i % half), 2 * (i / half));
                    let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .iter()
                        .map(|(dx, dy)| u32::from(level[(y + dy) * at + x + dx]))
                        .sum();
                    (sum / 4) as u8
                })
                .collect();
            at = half;
        }
    }
    (side, levels, out)
}

impl ParticlePass {
    pub fn new(context: &Context<'_>) -> ParticlePass {
        let device = context.device;
        let module = shader(context, "particles", include_str!("particles.wgsl"));
        let sheet = stock_sheet();
        let (side, levels, texels) = sheet_layers();
        let texture = device.create_texture_with_data(
            context.queue,
            &wgpu::TextureDescriptor {
                label: Some("effects sheet"),
                size: wgpu::Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: sheet.columns * sheet.rows,
                },
                mip_level_count: levels,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &texels,
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("effects sheet"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let look = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("particles' look"),
            size: std::mem::size_of::<Look>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ring = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("particles"),
            size: (CAPACITY * std::mem::size_of::<Particle>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("particles"),
            entries: &[
                entry(
                    0,
                    wgpu::ShaderStages::VERTEX,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    1,
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                ),
                entry(
                    2,
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
            ],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("particles"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: look.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("particles"),
            bind_group_layouts: &[Some(context.frame_layout), Some(&layout)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4,
            4 => Float32x4, 5 => Float32x4, 6 => Float32x4,
        ];
        // Premultiplied: a glowing one's alpha is 0, so it only adds.
        let blend = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("particles"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Particle>() as u64,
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
        ParticlePass {
            pipeline,
            bind,
            look,
            ring,
            sent: None,
            drawing: false,
        }
    }

    /// Sends the particles, if they've changed since they were last sent, and what they're seen
    /// by.
    fn send(&mut self, queue: &wgpu::Queue, camera: &crate::Camera, shared: &Arc<Mutex<Particles>>) {
        let Ok(particles) = shared.lock() else {
            return;
        };
        let key = (Arc::as_ptr(shared) as usize, particles.generation);
        if self.sent != Some(key) {
            let ring = particles.ring();
            let n = ring.len().min(CAPACITY);
            queue.write_buffer(&self.ring, 0, bytemuck::cast_slice(&ring[..n]));
            self.sent = Some(key);
        }
        let turn = camera.turn();
        let look = Look {
            right: (turn * Vec3::X).extend(particles.time),
            up: (turn * Vec3::Y).extend(0.0),
        };
        queue.write_buffer(&self.look, 0, bytemuck::bytes_of(&look));
        self.drawing = particles.any();
    }
}

impl Pass for ParticlePass {
    fn name(&self) -> &'static str {
        "particles"
    }

    fn prepare(&mut self, prepare: &mut Prepare<'_>) {
        match prepare.particles {
            Some(shared) => self.send(&prepare.gpu.queue, prepare.camera, shared),
            None => self.drawing = false,
        }
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if !self.drawing {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_vertex_buffer(0, self.ring.slice(..));
        pass.draw(0..6, 0..CAPACITY as u32);
    }
}

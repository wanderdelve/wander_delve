//! Ability effects' shapes (`shapes.rs`), drawn after the ground and before the particles,
//! testing depth but not writing it, both sides. Each mesh is made once and drawn once a frame
//! for every shape that uses it. The repeating textures are the layers of a texture array. Portals'
//! and Linkstones' light have shaders of their own, with no texture.

use std::collections::HashMap;

use wgpu::util::DeviceExt;

use crate::passes::{Context, Pass, Prepare, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT};
use crate::shapes::{REPEATING_PNGS, ShapeLook, ShapeVertex};

/// The shader portals' light is drawn with, less the frame's shared code.
pub const PORTALS: &str = concat!(include_str!("shapes.wgsl"), "\n", include_str!("portals.wgsl"));
/// The one Linkstones' is, which uses the portals' noise.
pub const LINKSTONES: &str = concat!(
    include_str!("shapes.wgsl"),
    "\n",
    include_str!("portals.wgsl"),
    "\n",
    include_str!("linkstones.wgsl")
);

/// A mesh on the GPU: its corners, its triangles and how many indices.
struct Mesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

pub struct ShapePass {
    pipeline: wgpu::RenderPipeline,
    portals: wgpu::RenderPipeline,
    linkstones: wgpu::RenderPipeline,
    bind: wgpu::BindGroup,
    meshes: HashMap<[u32; 4], Mesh>,
    looks: wgpu::Buffer,
    capacity: usize,
    /// This frame's draws: a mesh, what it's drawn as, and the range of looks drawn with it.
    draws: Vec<([u32; 4], As, std::ops::Range<u32>)>,
}

/// What a shape's drawn as (`ShapeLook::misc`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum As {
    Effect,
    Portal,
    Linkstone,
}

impl As {
    fn of(look: &ShapeLook) -> As {
        match look.misc[3] as u8 {
            0 => As::Effect,
            1 => As::Portal,
            _ => As::Linkstone,
        }
    }
}

/// The repeating textures, each with its smaller copies, one channel, layer by layer, and their
/// side and how many levels each has.
pub fn repeating_layers() -> (u32, u32, Vec<u8>) {
    let mut out = Vec::new();
    let (mut side, mut levels) = (0, 0);
    for (name, png) in REPEATING_PNGS {
        let picture = image::load_from_memory(png)
            .unwrap_or_else(|e| panic!("{name}: {e}"))
            .to_luma8();
        side = picture.width();
        let mut level = picture.into_raw();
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

impl ShapePass {
    pub fn new(context: &Context<'_>) -> ShapePass {
        let device = context.device;
        let module = shader(context, "shapes", include_str!("shapes.wgsl"));
        let portals = shader(context, "portals", PORTALS);
        let linkstones = shader(context, "linkstones", LINKSTONES);
        let (side, levels, texels) = repeating_layers();
        let texture = device.create_texture_with_data(
            context.queue,
            &wgpu::TextureDescriptor {
                label: Some("effects' repeating textures"),
                size: wgpu::Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: REPEATING_PNGS.len() as u32,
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
            label: Some("effects' repeating textures"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shapes"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shapes"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shapes"),
            bind_group_layouts: &[Some(context.frame_layout), Some(&layout)],
            immediate_size: 0,
        });
        let corner = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2];
        let look = wgpu::vertex_attr_array![
            3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4,
            7 => Float32x4, 8 => Float32x4, 9 => Float32x4, 10 => Float32x4, 11 => Float32x4,
        ];
        // Premultiplied, as the particles are.
        let blend = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = |module: &wgpu::ShaderModule, entry| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[
                        Some(wgpu::VertexBufferLayout {
                            array_stride: std::mem::size_of::<ShapeVertex>() as u64,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &corner,
                        }),
                        Some(wgpu::VertexBufferLayout {
                            array_stride: std::mem::size_of::<ShapeLook>() as u64,
                            step_mode: wgpu::VertexStepMode::Instance,
                            attributes: &look,
                        }),
                    ],
                },
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(entry),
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
            })
        };
        ShapePass {
            pipeline: pipeline(&module, "fs"),
            portals: pipeline(&portals, "fs_portal"),
            linkstones: pipeline(&linkstones, "fs_linkstone"),
            bind,
            meshes: HashMap::new(),
            looks: looks_buffer(device, 64),
            capacity: 64,
            draws: Vec::new(),
        }
    }
}

fn looks_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("shapes' looks"),
        size: (capacity * std::mem::size_of::<ShapeLook>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Pass for ShapePass {
    fn name(&self) -> &'static str {
        "shapes"
    }

    fn prepare(&mut self, prepare: &mut Prepare<'_>) {
        self.draws.clear();
        let Some(shared) = prepare.shapes else {
            self.meshes.retain(|key, _| key[0] != 5);
            return;
        };
        let Ok(shapes) = shared.lock() else {
            return;
        };
        if shapes.is_empty() {
            self.meshes.retain(|key, _| key[0] != 5);
            return;
        }
        let device = &prepare.gpu.device;
        let mut sorted: Vec<_> = shapes.iter().collect();
        // What hides what's behind it goes first, so light that only adds shows over it.
        sorted.sort_by_key(|s| (s.look.hot[3] == 0.0, As::of(&s.look), s.geometry.key()));
        let mut looks = Vec::with_capacity(sorted.len());
        for shape in sorted {
            let key = shape.geometry.key();
            self.meshes.entry(key).or_insert_with(|| {
                let (corners, triangles) = shape.geometry.mesh();
                Mesh {
                    vertices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("shape"),
                        contents: bytemuck::cast_slice(&corners),
                        usage: wgpu::BufferUsages::VERTEX,
                    }),
                    indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("shape"),
                        contents: bytemuck::cast_slice(&triangles),
                        usage: wgpu::BufferUsages::INDEX,
                    }),
                    count: triangles.len() as u32,
                }
            });
            let n = looks.len() as u32;
            match self.draws.last_mut() {
                Some((last, drawn, range)) if *last == key && *drawn == As::of(&shape.look) => {
                    range.end = n + 1
                }
                _ => self.draws.push((key, As::of(&shape.look), n..n + 1)),
            }
            looks.push(shape.look);
        }
        if looks.len() > self.capacity {
            self.capacity = looks.len().next_power_of_two();
            self.looks = looks_buffer(device, self.capacity);
        }
        prepare
            .gpu
            .queue
            .write_buffer(&self.looks, 0, bytemuck::cast_slice(&looks));
        // A mesh of a shape's own goes once it isn't drawn.
        let drawn: std::collections::HashSet<[u32; 4]> = self.draws.iter().map(|(key, ..)| *key).collect();
        self.meshes.retain(|key, _| key[0] != 5 || drawn.contains(key));
    }

    fn in_rock(&self) -> bool {
        true
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.draws.is_empty() {
            return;
        }
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_vertex_buffer(1, self.looks.slice(..));
        for (key, drawn, range) in &self.draws {
            pass.set_pipeline(match drawn {
                As::Effect => &self.pipeline,
                As::Portal => &self.portals,
                As::Linkstone => &self.linkstones,
            });
            let mesh = &self.meshes[key];
            pass.set_vertex_buffer(0, mesh.vertices.slice(..));
            pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..mesh.count, 0, range.clone());
        }
    }
}

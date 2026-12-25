//! Objects' moving pieces: their flowing surfaces (`objects/flowing.rs`, `flowing.wgsl`) and their
//! clouds (`objects/clouds.rs`, `clouds.wgsl`), drawn over the ground and its water, which show
//! through them. The object pass makes them with the
//! rest of each kind and says which copies there are (`Moving`); this one draws them. They move on
//! the GPU, on the water's clock, so nothing's made again as they do.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use bytemuck::{Pod, Zeroable};
use glam::DVec3;
use wgpu::util::DeviceExt;

use crate::ground::noise;
use crate::objects::clouds::{CloudLook, Path, cloud_sets};
use crate::objects::flowing::{FlowCorner, FlowLook, Noise, Surface, flowing_sets, lies_flat};
use crate::objects::recipe::Recipe;
use crate::passes::objects::{Batch, Copy};
use crate::passes::{Context, Pass, Prepare, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT};

/// The flowing surfaces' shader.
pub(crate) const FLOWING: &str = concat!(include_str!("placed.wgsl"), "\n", include_str!("flowing.wgsl"));

/// The clouds' shader.
pub(crate) const CLOUDS: &str = concat!(include_str!("placed.wgsl"), "\n", include_str!("clouds.wgsl"));

/// One corner of a flowing surface.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable, PartialEq)]
struct FlowVertex {
    at: [f32; 3],
    normal: [f32; 3],
    /// Where it is on its pattern, then how fast that slides.
    slide: [f32; 4],
    /// Its mask, then how far round it is.
    mask: [f32; 4],
    /// Which ribbon or tube it's on, and its look, counted in its part.
    own: [u32; 2],
    /// 1 where its piece lies flat, so it faces along the slope beneath its copy, else 0.
    lying: f32,
}

/// A puff, once for each corner of its square.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable, PartialEq)]
struct PuffVertex {
    from: [f32; 3],
    to: [f32; 3],
    /// Its swing's half-axes, and beside them when it starts and how many times round it goes.
    sway_a: [f32; 4],
    sway_b: [f32; 4],
    /// Its look, counted in its part.
    look: u32,
}

/// A cloud's look, as the shader reads it (`clouds.wgsl`'s Look).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable, PartialEq)]
struct GpuCloud {
    color: [f32; 4],
    puffs: [f32; 4],
    shape: [u32; 4],
}

/// A flowing piece's look, as the shader reads it (`flowing.wgsl`'s Look).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable, PartialEq)]
struct GpuFlow {
    color: [f32; 4],
    over_color: [f32; 4],
    ramp: [f32; 4],
    surface: [f32; 4],
    over_surface: [f32; 4],
    over_where: [f32; 4],
    over_by: [f32; 4],
    motion: [f32; 4],
    eaten: [f32; 4],
    blobs: [f32; 4],
}

fn four(v: [f64; 4]) -> [f32; 4] {
    v.map(|v| v as f32)
}

fn with(c: DVec3, w: f64) -> [f32; 4] {
    c.extend(w).as_vec4().to_array()
}

impl GpuFlow {
    fn new(look: &FlowLook) -> GpuFlow {
        let surface = |s: &Surface| four([s.grain, s.stretch, s.opacity, s.glow]);
        let blobs = |s: &Surface| f64::from(u8::from(s.noise == Noise::Blotches));
        let mut out = GpuFlow {
            color: with(look.color, look.surface.contrast),
            over_color: [0.0; 4],
            ramp: with(look.ramp, 0.0),
            surface: surface(&look.surface),
            // Its own again where there's no over, so the shader has a grain to divide by.
            over_surface: surface(&look.surface),
            over_where: [0.0; 4],
            over_by: [0.0; 4],
            motion: four([look.ripple, look.sway[0], look.sway[1], 0.0]),
            eaten: look
                .dissolve
                .map_or([0.0; 4], |d| four([d.end, d.edges, 1.0, 0.0])),
            blobs: four([blobs(&look.surface), 0.0, 0.0, 0.0]),
        };
        if let Some(over) = &look.over {
            let m = &over.mask;
            out.over_color = with(over.color, over.surface.contrast);
            out.over_surface = surface(&over.surface);
            out.over_where = four([m.cover, m.edges, m.start, m.end]);
            out.over_by = four([m.fast, m.slow, over.soft, 1.0]);
            out.blobs[1] = blobs(&over.surface) as f32;
        }
        out
    }
}

/// How a part is drawn, in the order they are.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Layer {
    /// A flowing surface nothing shows through, such as lava.
    Solid,
    /// One that's see-through.
    Flow,
    /// Clouds' puffs.
    Cloud,
}

/// One mesh of a kind's moving pieces, ready for the GPU: its corners, how many, and their looks.
#[derive(Debug, Clone, PartialEq)]
pub struct MovingPart {
    layer: Layer,
    corners: Vec<u8>,
    count: u32,
    looks: Vec<u8>,
}

/// A kind's moving parts, from its recipe, its colours with `params` in place of its palette's
/// parameters.
pub fn moving_parts(recipe: &Recipe, params: &[String]) -> Vec<MovingPart> {
    let sets = flowing_sets(recipe, params);
    [Layer::Solid, Layer::Flow]
        .into_iter()
        .filter_map(|layer| {
            let of = sets
                .iter()
                .filter(|(look, _)| look.solid() == (layer == Layer::Solid));
            flow_part(layer, of)
        })
        .chain(cloud_part(&cloud_sets(recipe, params)))
        .collect()
}

/// `sets` as one part, or None for none.
fn flow_part<'a>(
    layer: Layer,
    sets: impl Iterator<Item = &'a (FlowLook, Vec<FlowCorner>)>,
) -> Option<MovingPart> {
    let mut corners = Vec::new();
    let mut looks = Vec::new();
    for (look, set) in sets {
        let own = looks.len() as u32;
        looks.push(GpuFlow::new(look));
        let lying = f32::from(u8::from(lies_flat(set)));
        corners.extend(set.iter().map(|c| FlowVertex {
            at: c.at.as_vec3().to_array(),
            normal: c.normal.as_vec3().to_array(),
            slide: four([c.uv[0], c.uv[1], c.speed[0], c.speed[1]]),
            mask: four([c.mask[0], c.mask[1], c.mask[2], c.around]),
            own: [c.seed as u32, own],
            lying,
        }));
    }
    part(layer, &corners, &looks)
}

/// A kind's clouds as one part, or None for none.
fn cloud_part(sets: &[(CloudLook, Vec<Path>)]) -> Option<MovingPart> {
    let mut corners = Vec::new();
    let mut looks = Vec::new();
    for (look, paths) in sets {
        let own = looks.len() as u32;
        looks.push(GpuCloud {
            color: with(look.color, look.opacity),
            puffs: four([look.sizes[0], look.sizes[1], look.cycle, look.glow]),
            shape: [look.puff as u32, 0, 0, 0],
        });
        for p in paths {
            let puff = PuffVertex {
                from: p.from.as_vec3().to_array(),
                to: p.to.as_vec3().to_array(),
                sway_a: with(p.sway[0], p.start),
                sway_b: with(p.sway[1], p.turns),
                look: own,
            };
            corners.extend([puff; 6]);
        }
    }
    part(Layer::Cloud, &corners, &looks)
}

/// A part of `corners` and `looks`, or None for no corners.
fn part<C: Pod, L: Pod>(layer: Layer, corners: &[C], looks: &[L]) -> Option<MovingPart> {
    (!corners.is_empty()).then(|| MovingPart {
        layer,
        corners: bytemuck::cast_slice(corners).to_vec(),
        count: corners.len() as u32,
        looks: bytemuck::cast_slice(looks).to_vec(),
    })
}

/// What the object pass hands this one as it changes: the kinds made since, and the copies there
/// are of each.
#[derive(Default)]
pub struct Moving {
    /// Forget the kinds made before these.
    pub fresh: bool,
    pub made: Vec<(String, Vec<MovingPart>)>,
    pub batches: Vec<Batch>,
}

pub type SharedMoving = Arc<Mutex<Moving>>;

/// A part on the GPU: its corners, how many, and its looks bound.
type GpuPart = (Layer, wgpu::Buffer, u32, wgpu::BindGroup);

pub struct MovingPass {
    moving: SharedMoving,
    solid: wgpu::RenderPipeline,
    flow: wgpu::RenderPipeline,
    cloud: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    noise: wgpu::TextureView,
    sampler: wgpu::Sampler,
    kinds: HashMap<String, Vec<GpuPart>>,
    /// The copies of each kind that has moving parts.
    batches: Vec<Batch>,
}

/// Where the moving pieces' shaders read each copy's fields: those the objects' shaders read, and
/// the slope beneath it.
const COPY_ATTRIBUTES: [wgpu::VertexAttribute; 10] = {
    let mut out = [Copy::ATTRIBUTES[0]; 10];
    let mut i = 0;
    while i < 9 {
        out[i] = Copy::ATTRIBUTES[i];
        i += 1;
    }
    out[9] = wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32x2,
        offset: std::mem::offset_of!(Copy, slope) as u64,
        shader_location: 14,
    };
    out
};

/// A pipeline drawing corners of `stride` bytes and `attributes` with `module`, writing depth where
/// it's `solid` and see-through where it isn't.
fn pipeline(
    context: &Context<'_>,
    module: &wgpu::ShaderModule,
    layout: &wgpu::BindGroupLayout,
    (stride, attributes): (usize, &[wgpu::VertexAttribute]),
    solid: bool,
) -> wgpu::RenderPipeline {
    let device = context.device;
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("moving"),
        bind_group_layouts: &[Some(context.frame_layout), Some(layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("moving"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[
                Some(wgpu::VertexBufferLayout {
                    array_stride: stride as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes,
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Copy>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &COPY_ATTRIBUTES,
                }),
            ],
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: COLOR_FORMAT,
                blend: (!solid).then_some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        // Seen from both sides.
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(solid),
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

impl MovingPass {
    /// The pass drawing what the object pass puts in `moving`.
    pub fn new(context: &Context<'_>, moving: SharedMoving) -> MovingPass {
        let device = context.device;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("moving"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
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
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let levels = noise::mips(&noise::DETAIL, noise::SIZE);
        let texture = device.create_texture_with_data(
            context.queue,
            &wgpu::TextureDescriptor {
                label: Some("moving noise"),
                size: wgpu::Extent3d {
                    width: noise::SIZE as u32,
                    height: noise::SIZE as u32,
                    depth_or_array_layers: 1,
                },
                mip_level_count: levels.len() as u32,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::MipMajor,
            &levels.concat(),
        );
        let module = shader(context, "flowing", FLOWING);
        let flow = |solid| {
            let attributes = wgpu::vertex_attr_array![
                0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 8 => Float32x4, 9 => Uint32x2,
                10 => Float32
            ];
            let corner = (std::mem::size_of::<FlowVertex>(), &attributes[..]);
            pipeline(context, &module, &layout, corner, solid)
        };
        let clouds = shader(context, "clouds", CLOUDS);
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 8 => Float32x4, 9 => Uint32
        ];
        let puff = (std::mem::size_of::<PuffVertex>(), &attributes[..]);
        MovingPass {
            moving,
            cloud: pipeline(context, &clouds, &layout, puff, false),
            solid: flow(true),
            flow: flow(false),
            noise: texture.create_view(&Default::default()),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("moving noise"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp: 8,
                ..Default::default()
            }),
            layout,
            kinds: HashMap::new(),
            batches: Vec::new(),
        }
    }

    /// A part on the GPU.
    fn upload(&self, device: &wgpu::Device, part: &MovingPart) -> GpuPart {
        let buffer = |contents: &[u8], usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("moving"),
                contents,
                usage,
            })
        };
        let looks = buffer(&part.looks, wgpu::BufferUsages::STORAGE);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("moving"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&self.noise),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: looks.as_entire_binding(),
                },
            ],
        });
        let corners = buffer(&part.corners, wgpu::BufferUsages::VERTEX);
        (part.layer, corners, part.count, group)
    }
}

impl Pass for MovingPass {
    fn name(&self) -> &'static str {
        "moving"
    }

    fn prepare(&mut self, prepare: &mut Prepare<'_>) {
        let moving = self.moving.clone();
        let mut moving = moving.lock().expect("the moving pieces' lock");
        if std::mem::take(&mut moving.fresh) {
            self.kinds.clear();
        }
        for (kind, parts) in moving.made.drain(..) {
            let parts = parts
                .iter()
                .map(|p| self.upload(&prepare.gpu.device, p))
                .collect();
            self.kinds.insert(kind, parts);
        }
        self.batches.clear();
        self.batches.extend(
            moving
                .batches
                .iter()
                .filter(|(kind, _, _)| self.kinds.contains_key(kind))
                .cloned(),
        );
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let layers = [
            (Layer::Solid, &self.solid),
            (Layer::Flow, &self.flow),
            (Layer::Cloud, &self.cloud),
        ];
        for (layer, pipeline) in layers {
            pass.set_pipeline(pipeline);
            for (kind, copies, count) in &self.batches {
                for (own, corners, n, looks) in &self.kinds[kind] {
                    if *own != layer {
                        continue;
                    }
                    pass.set_bind_group(1, looks, &[]);
                    pass.set_vertex_buffer(0, corners.slice(..));
                    pass.set_vertex_buffer(1, copies.slice(..));
                    pass.draw(0..*n, 0..*count);
                }
            }
        }
    }
}

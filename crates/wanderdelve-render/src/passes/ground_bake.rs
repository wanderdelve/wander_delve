//! Baked ground: the near ground's colour in detail, its paint, grain, roads and worn ground, drawn
//! once from above into images round the camera, so a pixel of ground reads it and needn't work it
//! out each frame. These are clipmaps (Tanner, Migdal and Jones, "The Clipmap: A Virtual Mipmap",
//! 1998): each image is as many texels as the last and covers twice as far, and wraps round, so as
//! the camera moves on only the blocks that come into it are drawn. And the placed lights' light on
//! the ground, worked out each frame at each corner of their window (lighting/window.rs), into one
//! small image.
//!
//! The images are laid from above, so on steep ground their texels stretch.

use std::collections::HashSet;

use crate::Gpu;
use crate::lighting::window::WINDOW_TEXELS;

/// The images of the ground, finest first. Those here and the next four are as ground.wgsl has them.
pub const LEVELS: usize = 5;
/// The finest image's blocks' size, in feet. Every image's fit in a tile.
pub const BLOCK_FT: f32 = 16.0;
/// Blocks across an image.
pub const BLOCKS: i64 = 8;
/// A block's texels a side.
const BLOCK_PX: u32 = 128;
/// How far from the camera the images reach: the coarsest, less the half block the camera can be
/// off its middle.
pub const REACH_FT: f32 = BLOCK_FT * (BLOCKS as f32 / 2.0 - 0.5) * (1 << (LEVELS - 1)) as f32;
/// The most blocks drawn a frame in play: each is 16,384 texels, at the cost of as many pixels of
/// ground drawn in full.
const A_FRAME: usize = 2;
/// The same while the coarsest image, which shows till the others are drawn, isn't whole.
const AT_FIRST: usize = 8;

/// A block of an image: its level, and where it is in the world, in blocks of its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Block {
    pub level: usize,
    pub at: (i64, i64),
}

impl Block {
    /// Its size, in feet.
    pub fn ft(self) -> f32 {
        BLOCK_FT * (1 << self.level) as f32
    }

    /// The tile it's in.
    fn tile(self) -> (i64, i64) {
        let across = (wanderdelve_ground::TILE_FT as f32 / self.ft()) as i64;
        (self.at.0.div_euclid(across), self.at.1.div_euclid(across))
    }

    /// Its corner in its tile, in feet.
    fn local(self) -> [f32; 2] {
        let across = (wanderdelve_ground::TILE_FT as f32 / self.ft()) as i64;
        [self.at.0, self.at.1].map(|v| v.rem_euclid(across) as f32 * self.ft())
    }

    /// Its place in its image, in blocks.
    fn place(self) -> (i64, i64) {
        (self.at.0.rem_euclid(BLOCKS), self.at.1.rem_euclid(BLOCKS))
    }

    /// How far its nearest point is from (x, z).
    fn off(self, x: f32, z: f32) -> f32 {
        let near = |v: f32, at: i64| v.clamp(at as f32 * self.ft(), (at + 1) as f32 * self.ft()) - v;
        near(x, self.at.0).hypot(near(z, self.at.1))
    }
}

/// The blocks the images should hold with the camera at (x, z), those any of which is within
/// `near_ft`: the coarsest image's first, then each's nearest first.
pub fn wanted(x: f32, z: f32, near_ft: f32) -> Vec<Block> {
    let mut out = Vec::new();
    for level in (0..LEVELS).rev() {
        let ft = BLOCK_FT * (1 << level) as f32;
        let from = [x, z].map(|v| (v / ft).round() as i64 - BLOCKS / 2);
        let mut blocks: Vec<Block> = (0..BLOCKS * BLOCKS)
            .map(|n| Block {
                level,
                at: (from[0] + n % BLOCKS, from[1] + n / BLOCKS),
            })
            .filter(|block| block.off(x, z) < near_ft)
            .collect();
        blocks.sort_by(|a, b| a.off(x, z).total_cmp(&b.off(x, z)));
        out.extend(blocks);
    }
    out
}

/// Which blocks the images hold.
#[derive(Default)]
pub struct Held {
    blocks: HashSet<Block>,
}

impl Held {
    /// Lets go of the blocks `wanted` leaves out, whose places others take, and gives those still
    /// to draw that `ready` says can be, in order.
    pub fn keep(&mut self, wanted: &[Block], ready: impl Fn((i64, i64)) -> bool) -> Vec<Block> {
        let keep: HashSet<Block> = wanted.iter().copied().collect();
        self.blocks.retain(|block| keep.contains(block));
        wanted
            .iter()
            .filter(|block| !self.blocks.contains(block) && ready(block.tile()))
            .copied()
            .collect()
    }

    /// Forgets what's drawn of `tile`, to draw it again.
    pub fn forget(&mut self, tile: (i64, i64)) {
        self.blocks.retain(|block| block.tile() != tile);
    }

    /// Forgets everything.
    pub fn clear(&mut self) {
        self.blocks.clear();
    }

    /// Each image's blocks as ground.wgsl's `has_baked` reads them.
    fn bits(&self) -> [[u32; 4]; LEVELS] {
        let mut bits = [[0; 4]; LEVELS];
        for block in &self.blocks {
            let (x, z) = block.place();
            let n = (x + z * BLOCKS) as usize;
            bits[block.level][n / 32] |= 1 << (n % 32);
        }
        bits
    }
}

/// How many of the blocks in `todo` to draw this frame: all of them, `settling` for a picture.
fn how_many(todo: &[Block], settling: bool) -> usize {
    let most = match todo.first() {
        _ if settling => todo.len(),
        Some(block) if block.level == LEVELS - 1 => AT_FIRST,
        _ => A_FRAME,
    };
    todo.len().min(most)
}

/// A block drawn, as the shader reads it.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Instance {
    place: [f32; 3],
    origin: [f32; 2],
    local: [f32; 2],
    size: f32,
    layer: u32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    has: [[u32; 4]; LEVELS],
    on: [f32; 4],
}

/// What other passes read of the images: the images as one array, a level a layer, the sampler
/// that wraps round them, and which blocks each has, as `Uniforms`.
#[derive(Clone)]
pub struct BakeShare {
    pub images: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
    pub uniforms: wgpu::Buffer,
}

/// The images shared once the ground's pass has made them.
pub type SharedBake = std::sync::Arc<std::sync::Mutex<Option<BakeShare>>>;

/// What draws the images, and the ground from them.
pub struct Bake {
    /// What draws the ground from the images, and broken cliff faces.
    pub ground: wgpu::RenderPipeline,
    pub cliffs: wgpu::RenderPipeline,
    /// The images, as those read them, group 2.
    pub group: wgpu::BindGroup,
    block_pipeline: wgpu::RenderPipeline,
    light_pipeline: wgpu::RenderPipeline,
    images: Vec<wgpu::TextureView>,
    light: wgpu::TextureView,
    uniforms: wgpu::Buffer,
    held: Held,
    /// What paint it was drawn with.
    paint: Option<wgpu::BindGroup>,
    waiting: bool,
    /// Whether the placed light's baked this frame.
    lit: bool,
    /// What other passes read of it.
    pub share: BakeShare,
}

/// What it's made of the ground's: the layouts of the frame's group, and the ground's three.
pub struct Layouts<'a> {
    pub frame: &'a wgpu::BindGroupLayout,
    pub ground: &'a wgpu::BindGroupLayout,
    pub paint: &'a wgpu::BindGroupLayout,
    pub ways: &'a wgpu::BindGroupLayout,
}

/// What the images should show this frame.
pub struct Wanted<'a> {
    /// Whether the ground's colour is baked, and its placed light.
    pub color: bool,
    pub light: bool,
    pub camera: glam::Vec3,
    /// How far ground shows its detail, in feet.
    pub near_ft: f32,
    /// The ground's own groups, 1 to 3, the paint's once there is any.
    pub ground: &'a wgpu::BindGroup,
    pub paint: Option<&'a wgpu::BindGroup>,
    pub ways: &'a wgpu::BindGroup,
    /// Whether it's settling for a picture, when everything's drawn at once.
    pub settling: bool,
}

impl Bake {
    /// `make` makes the ground's pipeline and the cliffs' with a layout, as the ground's pass
    /// draws both, shading them with `fs_baked`.
    pub fn new(
        device: &wgpu::Device,
        cache: Option<&wgpu::PipelineCache>,
        module: &wgpu::ShaderModule,
        layouts: &Layouts<'_>,
        make: impl Fn(&wgpu::PipelineLayout) -> [wgpu::RenderPipeline; 2],
    ) -> Bake {
        let px = BLOCK_PX * BLOCKS as u32;
        let image = |label, px, layers, format| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: px,
                    height: px,
                    depth_or_array_layers: layers,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let color_format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let light_format = wgpu::TextureFormat::Rgba16Float;
        let array = image("baked ground", px, LEVELS as u32, color_format);
        let light = image("baked light", WINDOW_TEXELS as u32, 1, light_format);
        let light = light.create_view(&Default::default());
        let images = (0..LEVELS as u32)
            .map(|level| {
                array.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: level,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("baked ground"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("baked ground"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let texture = |view_dimension| wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension,
            multisampled: false,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("baked ground"),
            entries: &[
                entry(3, texture(wgpu::TextureViewDimension::D2Array)),
                entry(4, texture(wgpu::TextureViewDimension::D2)),
                entry(5, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
                entry(
                    6,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
            ],
        });
        let whole = array.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let bound = [
            wgpu::BindingResource::TextureView(&whole),
            wgpu::BindingResource::TextureView(&light),
            wgpu::BindingResource::Sampler(&sampler),
            uniforms.as_entire_binding(),
        ];
        let entries: Vec<_> = (3..)
            .zip(bound)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("baked ground"),
            layout: &layout,
            entries: &entries,
        });
        let lay = |groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("baked ground"),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let [ground, cliffs] = make(&lay(&[Some(layouts.frame), Some(layouts.ground), Some(&layout)]));
        let onto_image =
            |label, layout: &wgpu::PipelineLayout, [vs, fs]: [&str; 2], buffers: &[_], format| {
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(layout),
                    vertex: wgpu::VertexState {
                        module,
                        entry_point: Some(vs),
                        compilation_options: Default::default(),
                        buffers,
                    },
                    fragment: Some(wgpu::FragmentState {
                        module,
                        entry_point: Some(fs),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::TextureFormat::into(format))],
                    }),
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleStrip,
                        ..Default::default()
                    },
                    depth_stencil: None,
                    multisample: Default::default(),
                    multiview_mask: None,
                    cache,
                })
            };
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x2, 2 => Float32x2, 3 => Float32, 4 => Uint32
        ];
        let block_pipeline = onto_image(
            "baking the ground",
            &lay(&[
                None,
                Some(layouts.ground),
                Some(layouts.paint),
                Some(layouts.ways),
            ]),
            ["vs_block", "fs_block"],
            &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Instance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &attributes,
            })],
            color_format,
        );
        let light_pipeline = onto_image(
            "baking the ground's light",
            &lay(&[Some(layouts.frame)]),
            ["vs_light", "fs_light"],
            &[],
            light_format,
        );
        Bake {
            ground,
            cliffs,
            group,
            block_pipeline,
            light_pipeline,
            images,
            light,
            share: BakeShare {
                images: whole.clone(),
                sampler: sampler.clone(),
                uniforms: uniforms.clone(),
            },
            uniforms,
            held: Held::default(),
            paint: None,
            waiting: false,
            lit: false,
        }
    }

    /// Forgets what's drawn of `tile`, as its ground's uploaded again.
    pub fn forget(&mut self, tile: (i64, i64)) {
        self.held.forget(tile);
    }

    /// Forgets everything, as the ground's another's.
    pub fn clear(&mut self) {
        self.held.clear();
    }

    /// Whether blocks it could draw are still to be drawn.
    pub fn busy(&self) -> bool {
        self.waiting
    }

    /// Draws the blocks that have come into the images, some a frame in play; `slot` gives the
    /// layer of the ground's arrays a tile's in, once it's read. What the ground's arrays and
    /// uniforms are to hold has to be written already.
    pub fn prepare(&mut self, gpu: &Gpu, want: &Wanted<'_>, slot: impl Fn((i64, i64)) -> Option<u32>) {
        self.lit = want.light;
        self.waiting = false;
        if want.color
            && let Some(paint) = want.paint
        {
            if self.paint.as_ref() != Some(paint) {
                self.held.clear();
                self.paint = Some(paint.clone());
            }
            let blocks = wanted(want.camera.x, want.camera.z, want.near_ft);
            let mut todo = self.held.keep(&blocks, |tile| slot(tile).is_some());
            let now = how_many(&todo, want.settling);
            self.waiting = now < todo.len();
            todo.truncate(now);
            if !todo.is_empty() {
                self.draw_blocks(gpu, want, paint, &todo, &slot);
                self.held.blocks.extend(todo);
            }
        }
        let on = |v: bool| if v { 1.0 } else { 0.0 };
        let uniforms = Uniforms {
            has: self.held.bits(),
            on: [on(want.color), on(want.light), 0.0, 0.0],
        };
        gpu.queue
            .write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));
    }

    fn draw_blocks(
        &self,
        gpu: &Gpu,
        want: &Wanted<'_>,
        paint: &wgpu::BindGroup,
        blocks: &[Block],
        slot: &impl Fn((i64, i64)) -> Option<u32>,
    ) {
        use wgpu::util::DeviceExt;
        let _timed = crate::timing::part("baking the ground");
        let tile_ft = wanderdelve_ground::TILE_FT as f32;
        let instances: Vec<Instance> = blocks
            .iter()
            .map(|block| {
                let (x, z) = block.place();
                let tile = block.tile();
                Instance {
                    place: [x as f32, z as f32, 1.0].map(|v| v / BLOCKS as f32),
                    origin: [tile.0 as f32 * tile_ft, tile.1 as f32 * tile_ft],
                    local: block.local(),
                    size: block.ft(),
                    layer: slot(tile).expect("only blocks of tiles read are drawn"),
                }
            })
            .collect();
        let buffer = gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("baked blocks"),
            contents: bytemuck::cast_slice(&instances),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        for (level, image) in self.images.iter().enumerate() {
            // They come sorted by level.
            let Some(first) = blocks.iter().position(|block| block.level == level) else {
                continue;
            };
            let count = blocks.iter().filter(|block| block.level == level).count();
            let mut pass = onto(&mut encoder, "baking the ground", image);
            pass.set_pipeline(&self.block_pipeline);
            pass.set_bind_group(1, want.ground, &[]);
            pass.set_bind_group(2, paint, &[]);
            pass.set_bind_group(3, want.ways, &[]);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..4, first as u32..(first + count) as u32);
        }
        gpu.queue.submit([encoder.finish()]);
    }

    /// Works out the placed lights' light on the ground, if it's baked, with `frame` the frame's
    /// group.
    pub fn draw_light(&self, encoder: &mut wgpu::CommandEncoder, frame: &wgpu::BindGroup) {
        if !self.lit {
            return;
        }
        let mut pass = onto(encoder, "baking the ground's light", &self.light);
        pass.set_pipeline(&self.light_pipeline);
        pass.set_bind_group(0, frame, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// A pass drawing onto `image`, over what's there.
fn onto<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    label: &str,
    image: &wgpu::TextureView,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: image,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    })
}

#[cfg(test)]
#[path = "ground_bake_tests.rs"]
mod tests;

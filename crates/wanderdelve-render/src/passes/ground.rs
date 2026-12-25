//! Draws the ground within sight: each tile's CDLOD nodes from one shared grid, raised by its
//! heights.

use wanderdelve_ground::{TILE_CELLS, TILE_FT};
use wgpu::util::DeviceExt;

use crate::ground::cdlod::{self, Bounds, Frustum, Node, Ranges};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::budget::Part;
use crate::ground::cliffs::{CellReach, CliffVertex, NOT_BROKEN};
use crate::ground::holes::{self, HolesWorker};
use crate::ground::loader::{BORDERED, Loaded, Loader, Ready};
use crate::ground::noise;
use crate::ground::paint_maps::{CHUNKS, CHUNKS_WIDE, SPOTS_SIDE};
use crate::ground::tiles::{Slots, within};
use crate::ground::water::WaterVertex;
use crate::ground::ways::Binned;
use crate::looks::LOOKS;
use crate::passes::ground_bake::{self, Bake, Layouts, Wanted};
use crate::passes::{Context, Pass, Prepare, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT};
use crate::{Gpu, Settings};

/// How many tiles the GPU keeps at once: enough for the furthest sight on offer.
pub fn capacity() -> u32 {
    let most = Settings::SIGHTS.iter().copied().fold(0.0, f32::max);
    let side = 2 * ((most / TILE_FT as f32).ceil() as u32 + 1) + 1;
    side * side
}

/// A node drawn, as the shader reads it.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Instance {
    origin: [f32; 2],
    local: [f32; 2],
    morph: [f32; 2],
    level: u32,
    layer: u32,
}

/// What the ground shader's told each frame, as it reads it.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GroundUniforms {
    /// How far paint's drawn in detail, how far cliffs are drawn broken and how far short of that
    /// they ease away, in feet, then the dirt look's id, whose texture packed earth has.
    near: [f32; 4],
    /// The patch noise's value each share of it is over, 4 shares a vector.
    cuts: [[f32; 4]; 16],
    /// Where structures leave the ground out: the mask's north-west corner and how far across it
    /// is, 0 for none, then the shading it leaves out (`SHADING`).
    holes: [f32; 4],
}

/// The bit that draws the ground near as far ground is drawn.
pub const FLAT: u32 = 1;

/// Parts of the ground's shading that can be left out, for finding what each costs, and the bit
/// that leaves each out, as the shader reads them.
pub const SHADING: [(&str, u32); 6] = [
    ("close-up detail", FLAT),
    ("paint", 2),
    ("grain", 4),
    ("roads and worn ground", 8),
    ("cut-out pixels", 16),
    ("placed lights", 32),
];

/// The bit that draws broken cliff faces in full on baked ground, whose images stretch on them.
pub const FULL_CLIFFS: u32 = 64;

/// How far cliffs are drawn broken, in feet: a cell is while its farthest corner is short of
/// where the ground's corners start sliding onto the next level, so the broken faces meet the
/// ground exactly.
pub fn cliff_ft(ranges: &Ranges) -> f32 {
    ranges.morph[0].0 - 2.0
}

/// How far short of that the breaks start easing away, so they've gone by the time a cell beside
/// them is left to the ground.
pub const CLIFF_FADE_FT: f32 = 96.0;

/// The most nodes a frame draws: every tile kept, all at the finest level.
fn most_nodes(capacity: u32) -> u32 {
    let per_tile = (TILE_CELLS / wanderdelve_ground::CHUNK_CELLS).pow(2) as u32;
    capacity * per_tile
}

pub struct GroundPass {
    pipeline: wgpu::RenderPipeline,
    cliff_pipeline: wgpu::RenderPipeline,
    /// The ground drawn from images of it, and whether this frame's is, and its cliffs.
    bake: Bake,
    baked: bool,
    baked_cliffs: bool,
    /// Each slot's broken cliff faces, and how many corners they have.
    cliffs: Vec<Option<(wgpu::Buffer, u32)>>,
    /// The slots whose cliffs may be near enough to draw this frame.
    cliffs_drawn: Vec<u32>,
    water_pipeline: wgpu::RenderPipeline,
    /// Each slot's water's surface, and how many corners it has.
    water: Vec<Option<(wgpu::Buffer, u32)>>,
    cliff_cells: wgpu::Texture,
    heights: wgpu::Texture,
    colors: wgpu::Texture,
    chunks: wgpu::Texture,
    weights: wgpu::Texture,
    uniforms: wgpu::Buffer,
    group: wgpu::BindGroup,
    /// Paint's textures, group 2.
    paint: super::ground_paint::SharedPaint,
    paint_group: Option<wgpu::BindGroup>,
    /// The ground past it, drawn where there's no fog.
    far: super::far_ground::FarGround,
    /// Each slot's roads and worn ground, and those near, group 3.
    ways: Vec<Option<Arc<Binned>>>,
    near_ways: super::ground_ways::WayBuffers,
    indices: wgpu::Buffer,
    index_count: u32,
    instances: wgpu::Buffer,
    drawn: u32,
    slots: Slots,
    /// Each slot's tile's bounds, for choosing its nodes.
    bounds: Vec<Option<Bounds>>,
    nodes: Vec<Node>,
    loader: Option<Loader>,
    /// Makes the mask of where structures leave the ground out, and the mask's texture and place.
    holes: Option<HolesWorker>,
    holes_mask: wgpu::Texture,
    holes_at: [f32; 4],
    /// A tile read but not yet uploaded, for want of time.
    held: Option<Loaded>,
    /// The tiles changed, each with the generation from which a read of it is fresh.
    fresh_from: HashMap<(i64, i64), u64>,
    part: Option<Part>,
}

impl GroundPass {
    pub fn new(
        context: &Context<'_>,
        paint: super::ground_paint::SharedPaint,
        shared_bake: super::ground_bake::SharedBake,
    ) -> GroundPass {
        let device = context.device;
        let capacity = capacity();
        let array = |label, (width, height), format| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: capacity,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let heights = array(
            "ground heights",
            (BORDERED as u32, BORDERED as u32),
            wgpu::TextureFormat::R32Float,
        );
        let colors = array(
            "ground colors",
            (TILE_CELLS as u32, TILE_CELLS as u32),
            wgpu::TextureFormat::Rgba8Unorm,
        );
        let chunks = array(
            "ground paint chunks",
            (CHUNKS_WIDE as u32, CHUNKS as u32),
            wgpu::TextureFormat::Rgba8Unorm,
        );
        let cliff_cells = array(
            "ground cliff cells",
            (TILE_CELLS as u32, TILE_CELLS as u32),
            wgpu::TextureFormat::Rg32Float,
        );
        let weights = array(
            "ground paint weights",
            (SPOTS_SIDE as u32, SPOTS_SIDE as u32),
            wgpu::TextureFormat::Rgba8Unorm,
        );
        let levels = noise::mips(&noise::DETAIL, noise::SIZE);
        let noise_texture = context.device.create_texture_with_data(
            context.queue,
            &wgpu::TextureDescriptor {
                label: Some("ground noise"),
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
        let look_bytes: Vec<u8> = LOOKS.rgb.iter().flat_map(|&[r, g, b]| [r, g, b, 255]).collect();
        let looks_texture = context.device.create_texture_with_data(
            context.queue,
            &wgpu::TextureDescriptor {
                label: Some("ground looks"),
                size: wgpu::Extent3d {
                    width: LOOKS.rgb.len() as u32,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &look_bytes,
        );
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ground"),
            size: std::mem::size_of::<GroundUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let entry = |binding, filterable, dimension| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: dimension,
                multisampled: false,
            },
            count: None,
        };
        let sampler_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let array_d = wgpu::TextureViewDimension::D2Array;
        let flat_d = wgpu::TextureViewDimension::D2;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ground"),
            entries: &[
                entry(0, false, array_d),
                entry(1, true, array_d),
                entry(2, true, array_d),
                entry(3, true, array_d),
                entry(4, true, flat_d),
                entry(5, true, flat_d),
                sampler_entry(6),
                sampler_entry(7),
                entry(9, false, array_d),
                entry(10, false, flat_d),
                wgpu::BindGroupLayoutEntry {
                    binding: 8,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let view = |texture: &wgpu::Texture, dimension| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(dimension),
                ..Default::default()
            })
        };
        let clamped = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ground clamped"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let repeat = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ground repeat"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 16,
            ..Default::default()
        });
        let views = [
            view(&heights, array_d),
            view(&colors, array_d),
            view(&chunks, array_d),
            view(&weights, array_d),
            view(&noise_texture, flat_d),
            view(&looks_texture, flat_d),
        ];
        let mut entries: Vec<wgpu::BindGroupEntry<'_>> = views
            .iter()
            .enumerate()
            .map(|(n, v)| wgpu::BindGroupEntry {
                binding: n as u32,
                resource: wgpu::BindingResource::TextureView(v),
            })
            .collect();
        entries.push(wgpu::BindGroupEntry {
            binding: 6,
            resource: wgpu::BindingResource::Sampler(&clamped),
        });
        entries.push(wgpu::BindGroupEntry {
            binding: 7,
            resource: wgpu::BindingResource::Sampler(&repeat),
        });
        entries.push(wgpu::BindGroupEntry {
            binding: 8,
            resource: uniforms.as_entire_binding(),
        });
        let cliff_view = view(&cliff_cells, array_d);
        entries.push(wgpu::BindGroupEntry {
            binding: 9,
            resource: wgpu::BindingResource::TextureView(&cliff_view),
        });
        let side = holes::SIDE as u32;
        let holes_mask = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ground holes"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let holes_view = view(&holes_mask, flat_d);
        entries.push(wgpu::BindGroupEntry {
            binding: 10,
            resource: wgpu::BindingResource::TextureView(&holes_view),
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ground"),
            layout: &layout,
            entries: &entries,
        });
        let grid = cdlod::grid_indices();
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ground grid"),
            contents: bytemuck::cast_slice(&grid),
            usage: wgpu::BufferUsages::INDEX,
        });
        let instances = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ground tiles"),
            size: u64::from(most_nodes(capacity)) * std::mem::size_of::<Instance>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let near_ways = super::ground_ways::WayBuffers::new(device, capacity);
        let module = shader(context, "ground", include_str!("ground.wgsl"));
        let paint_layout = paint.lock().unwrap().layout.clone();
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ground"),
            bind_group_layouts: &[
                Some(context.frame_layout),
                Some(&layout),
                Some(&paint_layout),
                Some(&near_ways.layout),
            ],
            immediate_size: 0,
        });
        let make =
            |layout: &wgpu::PipelineLayout, [vs, fs]: [&str; 2], buffer: wgpu::VertexBufferLayout<'_>| {
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(vs),
                    layout: Some(layout),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some(vs),
                        compilation_options: Default::default(),
                        buffers: &[Some(buffer)],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some(fs),
                        compilation_options: Default::default(),
                        targets: &[Some(COLOR_FORMAT.into())],
                    }),
                    // Ground's seen from below in caves and under overhangs, as the old client draws it.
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
            };
        let both = |layout: &wgpu::PipelineLayout, fs| {
            let nodes = wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Instance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![
                    0 => Float32x2, 1 => Float32x2, 2 => Float32x2, 3 => Uint32, 4 => Uint32
                ],
            };
            let cliffs = wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<CliffVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![
                    0 => Float32x2, 1 => Float32, 2 => Float32x3, 3 => Float32x3, 4 => Float32x3,
                    5 => Float32x2, 6 => Uint32
                ],
            };
            [
                make(layout, ["vs", fs], nodes),
                make(layout, ["vs_cliff", fs], cliffs),
            ]
        };
        let [pipeline, cliff_pipeline] = both(&pipeline_layout, "fs");
        let layouts = Layouts {
            frame: context.frame_layout,
            ground: &layout,
            paint: &paint_layout,
            ways: &near_ways.layout,
        };
        let bake = Bake::new(device, context.cache, &module, &layouts, |layout| {
            both(layout, "fs_baked")
        });
        *shared_bake.lock().expect("the baked ground's lock") = Some(bake.share.clone());
        let water_module = shader(context, "water", include_str!("water.wgsl"));
        let water_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("water"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &water_module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<WaterVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3, 1 => Float32, 2 => Float32x2, 3 => Float32, 4 => Float32,
                        5 => Float32x4, 6 => Float32x4
                    ],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &water_module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR_FORMAT,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            // Seen from under it too, swimming.
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            // Over the ground, which hides it where it rises through, but see-through, so it
            // writes no depth.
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
        GroundPass {
            pipeline,
            cliff_pipeline,
            bake,
            baked: false,
            baked_cliffs: false,
            water_pipeline,
            water: (0..capacity).map(|_| None).collect(),
            cliffs: (0..capacity).map(|_| None).collect(),
            cliffs_drawn: Vec::new(),
            cliff_cells,
            heights,
            colors,
            chunks,
            weights,
            uniforms,
            group,
            paint,
            paint_group: None,
            far: super::far_ground::FarGround::new(context),
            ways: vec![None; capacity as usize],
            near_ways,
            holes: None,
            holes_mask,
            holes_at: [0.0; 4],
            index_count: grid.len() as u32,
            indices,
            instances,
            drawn: 0,
            slots: Slots::new(capacity),
            bounds: vec![None; capacity as usize],
            nodes: Vec::new(),
            loader: None,
            held: None,
            fresh_from: HashMap::new(),
            part: None,
        }
    }
}

/// The ground's arrays, each a layer a tile.
struct Arrays<'a> {
    heights: &'a wgpu::Texture,
    colors: &'a wgpu::Texture,
    chunks: &'a wgpu::Texture,
    weights: &'a wgpu::Texture,
    cliff_cells: &'a wgpu::Texture,
}

/// Puts a tile's heights, colours and paint in `slot` of the ground's arrays.
fn upload(gpu: &Gpu, arrays: &Arrays<'_>, slot: u32, ready: &Ready) {
    let write = |texture: &wgpu::Texture, (width, height): (u32, u32), bytes: &[u8]| {
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x: 0, y: 0, z: slot },
                aspect: wgpu::TextureAspect::All,
            },
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    };
    let corners = BORDERED as u32;
    write(
        arrays.heights,
        (corners, corners),
        bytemuck::cast_slice(&ready.heights),
    );
    let cells = TILE_CELLS as u32;
    write(arrays.colors, (cells, cells), &ready.rgba);
    write(
        arrays.chunks,
        (CHUNKS_WIDE as u32, CHUNKS as u32),
        &ready.maps.chunks,
    );
    let spots = SPOTS_SIDE as u32;
    write(arrays.weights, (spots, spots), &ready.maps.weights);
    let reach: Vec<CellReach> = match &ready.cliffs {
        Some(faces) => faces.reach.clone(),
        None => vec![NOT_BROKEN; TILE_CELLS * TILE_CELLS],
    };
    gpu.queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: arrays.cliff_cells,
            mip_level: 0,
            origin: wgpu::Origin3d { x: 0, y: 0, z: slot },
            aspect: wgpu::TextureAspect::All,
        },
        bytemuck::cast_slice(&reach),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(cells * 8),
            rows_per_image: Some(cells),
        },
        wgpu::Extent3d {
            width: cells,
            height: cells,
            depth_or_array_layers: 1,
        },
    );
}

impl Pass for GroundPass {
    fn name(&self) -> &'static str {
        "ground"
    }

    fn prepare(&mut self, prepare: &mut Prepare<'_>) {
        let Some(source) = prepare.ground else {
            self.loader = None;
            self.holes = None;
            self.drawn = 0;
            self.far.clear();
            return;
        };
        if !self.holes.as_ref().is_some_and(|h| h.reads(source)) {
            self.holes = Some(HolesWorker::new(source.clone()));
            self.holes_at = [0.0; 4];
        }
        if !self.loader.as_ref().is_some_and(|loader| loader.reads(source)) {
            let capacity = self.slots.capacity();
            self.loader = Some(Loader::new(source.clone(), Some(prepare.gpu.device.clone())));
            self.slots = Slots::new(capacity);
            self.bounds = vec![None; capacity as usize];
            self.ways = vec![None; capacity as usize];
            self.held = None;
            self.fresh_from.clear();
            self.bake.clear();
        }
        let mut paint = self.paint.lock().unwrap();
        self.paint_group = paint.take(prepare.gpu, source.ground_textures(), prepare.behind);
        drop(paint);
        let loader = self.loader.as_ref().expect("just made");
        let changed = source.changed();
        if !changed.is_empty() {
            let generation = loader.forget(&changed);
            let around: HashSet<_> = changed
                .iter()
                .flat_map(|&(tx, tz)| (-1..=1).flat_map(move |dz| (-1..=1).map(move |dx| (tx + dx, tz + dz))))
                .collect();
            let around: Vec<_> = around.into_iter().collect();
            self.slots.changed(&around);
            for tile in around {
                self.fresh_from.insert(tile, generation);
            }
        }
        let at = prepare.camera.at;
        let wanted = within(at.x, at.z, prepare.settings.sight_ft);
        self.slots.update(&wanted);
        let near: HashSet<_> = wanted.iter().copied().collect();
        let part = *self
            .part
            .get_or_insert_with(|| prepare.budget.share("ground", 1.0));
        let mut turn = prepare.budget.turn(part);
        while let Some(loaded) = self.held.take().or_else(|| loader.next()) {
            if !near.contains(&loaded.tile) {
                continue;
            }
            if let Some(&fresh) = self.fresh_from.get(&loaded.tile) {
                if loaded.generation < fresh {
                    continue;
                }
                self.fresh_from.remove(&loaded.tile);
            }
            if !turn.more() {
                self.held = Some(loaded);
                break;
            }
            match loaded.ready {
                None => self.slots.missing(loaded.tile),
                Some(ready) => {
                    if let Some(slot) = self.slots.place(loaded.tile) {
                        let arrays = Arrays {
                            heights: &self.heights,
                            colors: &self.colors,
                            chunks: &self.chunks,
                            weights: &self.weights,
                            cliff_cells: &self.cliff_cells,
                        };
                        let _timed = crate::timing::part("uploading ground tiles");
                        upload(prepare.gpu, &arrays, slot, &ready);
                        self.bake.forget(loaded.tile);
                        self.cliffs[slot as usize] = loaded.cliffs;
                        self.water[slot as usize] = loaded.water;
                        self.ways[slot as usize] = ready.ways;
                        self.bounds[slot as usize] = Some(ready.bounds);
                    }
                }
            }
        }
        drop(turn);
        // After what's come is taken, so none of it's read again, but for what was out of date.
        let mut wanted = self.slots.update(&wanted);
        wanted.retain(|&tile| self.held.as_ref().is_none_or(|held| held.tile != tile));
        loader.want(&wanted);
        let worker = self.holes.as_mut().expect("just made");
        worker.follow(f64::from(at.x), f64::from(at.z));
        if let Some(mask) = worker.take() {
            self.holes_at = [0.0; 4];
            if !mask.data.is_empty() {
                let side = holes::SIDE as u32;
                prepare.gpu.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &self.holes_mask,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    &mask.data,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(side),
                        rows_per_image: Some(side),
                    },
                    wgpu::Extent3d {
                        width: side,
                        height: side,
                        depth_or_array_layers: 1,
                    },
                );
                self.holes_at = [
                    mask.corner[0] as f32,
                    mask.corner[1] as f32,
                    holes::HOLES_FT as f32,
                    0.0,
                ];
            }
        }
        let ranges = Ranges::new(prepare.settings.detail);
        let bits = prepare.ground_left_out;
        let flat = bits & FLAT != 0;
        // The ground's colour is always baked where it has detail, for objects' ground pieces to
        // read, and drawn from the images where the settings say.
        let color = !flat;
        let drawn_baked = prepare.settings.baked_ground && color;
        let light = prepare.settings.baked_light && prepare.settings.placed_lights && (drawn_baked || flat);
        self.baked = drawn_baked || light;
        self.baked_cliffs = self.baked && bits & FULL_CLIFFS == 0;
        let baked_ft = ranges.range[1].min(ground_bake::REACH_FT);
        let near_ft = if drawn_baked { baked_ft } else { ranges.range[1] };
        let cuts = &*noise::CUTS;
        let dirt = LOOKS.id("dirt").expect("the stock looks have dirt");
        let uniforms = GroundUniforms {
            near: [near_ft, cliff_ft(&ranges), CLIFF_FADE_FT, f32::from(dirt)],
            cuts: std::array::from_fn(|n| std::array::from_fn(|c| cuts[n * 4 + c])),
            holes: {
                let mut holes = self.holes_at;
                holes[3] = bits as f32;
                holes
            },
        };
        prepare
            .gpu
            .queue
            .write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));
        let frustum = Frustum::of(prepare.camera.view_projection());
        let tile_ft = TILE_FT as f32;
        let off = |(tx, tz): (i64, i64)| {
            let near_x = at.x.clamp(tx as f32 * tile_ft, (tx + 1) as f32 * tile_ft);
            let near_z = at.z.clamp(tz as f32 * tile_ft, (tz + 1) as f32 * tile_ft);
            (near_x - at.x).hypot(near_z - at.z)
        };
        let mut near_ways: Vec<(u32, Arc<Binned>)> = self
            .slots
            .kept()
            .filter(|&(tile, _)| off(tile) < near_ft)
            .filter_map(|(_, slot)| Some((slot, self.ways[slot as usize].clone()?)))
            .collect();
        near_ways.sort_unstable_by_key(|(slot, _)| *slot);
        self.near_ways.hold(prepare.gpu, near_ways);
        let slots: HashMap<(i64, i64), u32> = self
            .slots
            .kept()
            .filter(|&(_, slot)| self.bounds[slot as usize].is_some())
            .collect();
        let wanted = Wanted {
            color,
            light,
            camera: at,
            near_ft: baked_ft,
            ground: &self.group,
            paint: self.paint_group.as_ref(),
            ways: &self.near_ways.group,
            settling: prepare.seconds.is_none() || !prepare.behind,
        };
        self.bake
            .prepare(prepare.gpu, &wanted, |tile| slots.get(&tile).copied());
        self.cliffs_drawn = self
            .slots
            .kept()
            .filter(|&(tile, slot)| self.cliffs[slot as usize].is_some() && off(tile) < cliff_ft(&ranges))
            .map(|(_, slot)| slot)
            .collect();
        if prepare.fogged || prepare.within != crate::Within::Air {
            self.far.hide();
        } else {
            let full = self
                .slots
                .kept()
                .filter(|&(_, slot)| self.bounds[slot as usize].is_some());
            let full: HashSet<_> = full.map(|(tile, _)| tile).collect();
            self.far.prepare(prepare.gpu, source, at, &frustum, &full);
        }
        self.nodes.clear();
        for (tile, slot) in self.slots.kept() {
            if let Some(bounds) = &self.bounds[slot as usize] {
                cdlod::select(tile, slot, bounds, at, Some(&frustum), &ranges, &mut self.nodes);
            }
        }
        let instances: Vec<Instance> = self
            .nodes
            .iter()
            .map(|node| {
                let (morph_from, morph_to) = ranges.morph[node.level as usize];
                Instance {
                    origin: [node.origin[0] - node.local[0], node.origin[1] - node.local[1]],
                    local: node.local,
                    morph: [morph_from, morph_to],
                    level: node.level,
                    layer: node.layer,
                }
            })
            .collect();
        prepare
            .gpu
            .queue
            .write_buffer(&self.instances, 0, bytemuck::cast_slice(&instances));
        self.drawn = instances.len() as u32;
    }

    fn busy(&self) -> bool {
        self.held.is_some()
            || (self.loader.is_some() && self.paint_group.is_none())
            || self.far.busy()
            || self.bake.busy()
            || self.loader.as_ref().is_some_and(Loader::busy)
            || self.holes.as_ref().is_some_and(HolesWorker::busy)
    }

    fn reading(&self) -> bool {
        self.far.busy()
            || self.loader.as_ref().is_some_and(Loader::busy)
            || self.holes.as_ref().is_some_and(HolesWorker::busy)
    }

    fn draw_ahead(&self, encoder: &mut wgpu::CommandEncoder, frame: &wgpu::BindGroup) {
        self.bake.draw_light(encoder, frame);
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.far.draw(pass);
        if self.drawn == 0 || self.paint_group.is_none() {
            return;
        }
        let in_full = |pass: &mut wgpu::RenderPass<'_>| {
            pass.set_bind_group(2, self.paint_group.as_ref(), &[]);
            pass.set_bind_group(3, &self.near_ways.group, &[]);
        };
        pass.set_bind_group(1, &self.group, &[]);
        if self.baked {
            pass.set_pipeline(&self.bake.ground);
            pass.set_bind_group(2, &self.bake.group, &[]);
        } else {
            pass.set_pipeline(&self.pipeline);
            in_full(pass);
        }
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.set_vertex_buffer(0, self.instances.slice(..));
        pass.draw_indexed(0..self.index_count, 0, 0..self.drawn);
        if self.baked_cliffs {
            pass.set_pipeline(&self.bake.cliffs);
        } else {
            pass.set_pipeline(&self.cliff_pipeline);
            in_full(pass);
        }
        for &slot in &self.cliffs_drawn {
            if let Some((buffer, count)) = &self.cliffs[slot as usize] {
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..*count, slot..slot + 1);
            }
        }
        // After all the ground, since it's see-through.
        in_full(pass);
        pass.set_pipeline(&self.water_pipeline);
        for (_, slot) in self.slots.kept() {
            if let Some((buffer, count)) = &self.water[slot as usize] {
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..*count, 0..1);
            }
        }
    }
}

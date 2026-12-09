//! Draws the ground within sight: each tile's CDLOD nodes from one shared grid, raised by its
//! heights.

use wanderdelve_ground::{CELL_CORNERS, TILE_CELLS, TILE_FT};
use wgpu::util::DeviceExt;

use crate::ground::cdlod::{self, Bounds, Frustum, Node, Ranges};
use std::collections::HashSet;

use crate::budget::Part;
use crate::ground::loader::{Loaded, Loader, Ready};
use crate::ground::tiles::{Slots, within};
use crate::passes::{Context, Pass, Prepare, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT, SAMPLES};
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

/// The most nodes a frame draws: every tile kept, all at the finest level.
fn most_nodes(capacity: u32) -> u32 {
    let per_tile = (TILE_CELLS / wanderdelve_ground::CHUNK_CELLS).pow(2) as u32;
    capacity * per_tile
}

pub struct GroundPass {
    pipeline: wgpu::RenderPipeline,
    heights: wgpu::Texture,
    colors: wgpu::Texture,
    group: wgpu::BindGroup,
    indices: wgpu::Buffer,
    index_count: u32,
    instances: wgpu::Buffer,
    drawn: u32,
    slots: Slots,
    /// Each slot's tile's bounds, for choosing its nodes.
    bounds: Vec<Option<Bounds>>,
    nodes: Vec<Node>,
    loader: Option<Loader>,
    /// A tile read but not yet uploaded, for want of time.
    held: Option<Loaded>,
    part: Option<Part>,
}

impl GroundPass {
    pub fn new(context: &Context<'_>) -> GroundPass {
        let device = context.device;
        let capacity = capacity();
        let array = |label, size, format| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: size,
                    height: size,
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
            CELL_CORNERS as u32,
            wgpu::TextureFormat::R32Float,
        );
        let colors = array(
            "ground colors",
            TILE_CELLS as u32,
            wgpu::TextureFormat::Rgba8Unorm,
        );
        let entry = |binding, filterable| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ground"),
            entries: &[entry(0, false), entry(1, true)],
        });
        let view = |texture: &wgpu::Texture| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            })
        };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ground"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view(&heights)),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view(&colors)),
                },
            ],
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
        let module = shader(context, "ground", include_str!("ground.wgsl"));
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ground"),
            bind_group_layouts: &[Some(context.frame_layout), Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ground"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x2, 1 => Float32x2, 2 => Float32x2, 3 => Uint32, 4 => Uint32
                    ],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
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
                count: SAMPLES,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        });
        GroundPass {
            pipeline,
            heights,
            colors,
            group,
            index_count: grid.len() as u32,
            indices,
            instances,
            drawn: 0,
            slots: Slots::new(capacity),
            bounds: vec![None; capacity as usize],
            nodes: Vec::new(),
            loader: None,
            held: None,
            part: None,
        }
    }
}

/// Puts a tile's heights and colours in `slot` of the ground's arrays.
fn upload(gpu: &Gpu, heights: &wgpu::Texture, colors: &wgpu::Texture, slot: u32, ready: &Ready) {
    let write = |texture: &wgpu::Texture, side: u32, bytes: &[u8]| {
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
                bytes_per_row: Some(side * 4),
                rows_per_image: Some(side),
            },
            wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
        );
    };
    write(heights, CELL_CORNERS as u32, bytemuck::cast_slice(&ready.heights));
    write(colors, TILE_CELLS as u32, &ready.rgba);
}

impl Pass for GroundPass {
    fn name(&self) -> &'static str {
        "ground"
    }

    fn prepare(&mut self, prepare: &mut Prepare<'_>) {
        let Some(source) = prepare.ground else {
            self.loader = None;
            self.drawn = 0;
            return;
        };
        if !self.loader.as_ref().is_some_and(|loader| loader.reads(source)) {
            let capacity = self.slots.capacity();
            self.loader = Some(Loader::new(source.clone()));
            self.slots = Slots::new(capacity);
            self.bounds = vec![None; capacity as usize];
            self.held = None;
        }
        let loader = self.loader.as_ref().expect("just made");
        let at = prepare.camera.at;
        let wanted = within(at.x, at.z, prepare.settings.sight_ft);
        loader.want(&self.slots.update(&wanted));
        let wanted: HashSet<_> = wanted.into_iter().collect();
        let part = *self
            .part
            .get_or_insert_with(|| prepare.budget.share("ground", 1.0));
        let mut turn = prepare.budget.turn(part);
        while let Some(loaded) = self.held.take().or_else(|| loader.next()) {
            if !wanted.contains(&loaded.tile) {
                continue;
            }
            if !turn.more() {
                self.held = Some(loaded);
                break;
            }
            match loaded.ready {
                None => self.slots.missing(loaded.tile),
                Some(ready) => {
                    if let Some(slot) = self.slots.take(loaded.tile) {
                        upload(prepare.gpu, &self.heights, &self.colors, slot, &ready);
                        self.bounds[slot as usize] = Some(ready.bounds);
                    }
                }
            }
        }
        drop(turn);
        let ranges = Ranges::new(prepare.settings.detail);
        let frustum = Frustum::of(prepare.camera.view_projection());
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
        self.held.is_some() || self.loader.as_ref().is_some_and(Loader::busy)
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.drawn == 0 {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, &self.group, &[]);
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.set_vertex_buffer(0, self.instances.slice(..));
        pass.draw_indexed(0..self.index_count, 0, 0..self.drawn);
    }
}

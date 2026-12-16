//! Draws the ground past what's read in full, where there's no fog to hide it: tiles from afar
//! (`ground/far.rs`) out to `TILES_FT`, and plates past that.

use std::collections::{HashMap, HashSet};

use glam::Vec3;
use wanderdelve_ground::{PLATE_FT, PLATE_TILES, TILE_FT};

use crate::Gpu;
use crate::ground::cdlod::Frustum;
use crate::ground::far::{Far, FarWorker, Place, SIDE, plate_of};
use crate::ground::loader::Shared;
use crate::passes::{Context, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT, SAMPLES};

/// How far off plates are drawn a tile at a time.
const TILES_FT: f32 = 16384.0;
/// A tile's or plate's corners: 6 a part, and a skirt's 6 for each part along its 4 edges.
const VERTICES: u32 = ((SIDE * SIDE + 4 * SIDE) * 6) as u32;
/// The fewest there's room for.
const LEAST: usize = 64;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Instance {
    pub origin: [f32; 2],
    pub part_ft: f32,
    pub index: u32,
}

/// What's kept of a tile or plate here: its place in the buffer, and its lowest and highest.
#[derive(Clone, Copy)]
struct Kept {
    index: u32,
    low: f32,
    high: f32,
}

pub struct FarGround {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    worker: Option<FarWorker>,
    /// Where each tile and plate goes in the buffer, and those worked out so far.
    places: HashMap<Place, u32>,
    kept: HashMap<Place, Kept>,
    fars: Option<(wgpu::Buffer, wgpu::Buffer, wgpu::BindGroup)>,
    drawn: u32,
}

/// What to draw from `at`: each plate in sight whole, or its tiles where it's near or `full` has
/// one of them, which is drawn in full.
fn chosen(
    kept: &HashMap<Place, Kept>,
    full: &HashSet<(i64, i64)>,
    at: Vec3,
    frustum: &Frustum,
) -> Vec<Instance> {
    let full_plates: HashSet<(i64, i64)> = full.iter().map(|&t| plate_of(t)).collect();
    let mut out = Vec::new();
    for (place, plate) in kept {
        let &Place::Plate(px, pz) = place else {
            continue;
        };
        let side = PLATE_FT as f32;
        // Room for its skirts, and for its tiles' heights between its corners.
        let low = Vec3::new(px as f32 * side, plate.low - side / SIDE as f32, pz as f32 * side);
        let high = Vec3::new(low.x + side, plate.high, low.z + side);
        let near = (at.clamp(low, high) - at).length() < TILES_FT || full_plates.contains(&(px, pz));
        if !near {
            if frustum.sees(low, high) {
                out.push(Instance {
                    origin: [low.x, low.z],
                    part_ft: side / SIDE as f32,
                    index: plate.index,
                });
            }
            continue;
        }
        let side = TILE_FT as f32;
        for k in 0..PLATE_TILES * PLATE_TILES {
            let (tx, tz) = (
                px * PLATE_TILES + k % PLATE_TILES,
                pz * PLATE_TILES + k / PLATE_TILES,
            );
            if full.contains(&(tx, tz)) {
                continue;
            }
            let Some(tile) = kept.get(&Place::Tile(tx, tz)) else {
                continue;
            };
            let low = Vec3::new(tx as f32 * side, tile.low - side / SIDE as f32, tz as f32 * side);
            if frustum.sees(low, Vec3::new(low.x + side, tile.high, low.z + side)) {
                out.push(Instance {
                    origin: [low.x, low.z],
                    part_ft: side / SIDE as f32,
                    index: tile.index,
                });
            }
        }
    }
    out
}

impl FarGround {
    pub fn new(context: &Context<'_>) -> FarGround {
        let device = context.device;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("far ground"),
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
        let module = shader(context, "far ground", include_str!("far.wgsl"));
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("far ground"),
            bind_group_layouts: &[Some(context.frame_layout), Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("far ground"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32, 2 => Uint32],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(COLOR_FORMAT.into())],
            }),
            primitive: Default::default(),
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
        FarGround {
            pipeline,
            layout,
            worker: None,
            places: HashMap::new(),
            kept: HashMap::new(),
            fars: None,
            drawn: 0,
        }
    }

    /// Lets go of all it has, for a source that's gone.
    pub fn clear(&mut self) {
        self.worker = None;
        self.places.clear();
        self.kept.clear();
        self.fars = None;
        self.drawn = 0;
    }

    /// Draws nothing till it's prepared again.
    pub fn hide(&mut self) {
        self.drawn = 0;
    }

    /// Starts on all of `source`'s ground, making room for it.
    fn start(&mut self, gpu: &Gpu, source: &Shared, from: (i64, i64)) {
        self.clear();
        // Changes till now are in what's read from now on.
        source.far_changed();
        let tiles = source.far_tiles();
        let plates: HashSet<(i64, i64)> = tiles.iter().map(|&t| plate_of(t)).collect();
        let mut nearest = tiles.clone();
        nearest.sort_unstable_by_key(|&(x, z)| ((x - from.0).pow(2) + (z - from.1).pow(2), x, z));
        let places = plates.into_iter().map(|(x, z)| Place::Plate(x, z));
        let places = places.chain(nearest.into_iter().map(|(x, z)| Place::Tile(x, z)));
        // A Land too big for the GPU's buffers, some 46 miles square, goes without its furthest.
        let limit = gpu.device.limits().max_storage_buffer_binding_size as usize / std::mem::size_of::<Far>();
        self.places = places.take(limit).zip(0..).collect();
        let room = self.places.len().max(LEAST) as u64;
        let buffer = |label, size: usize, usage| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: room * size as u64,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let fars = buffer(
            "far ground",
            std::mem::size_of::<Far>(),
            wgpu::BufferUsages::STORAGE,
        );
        let instances = buffer(
            "far ground drawn",
            std::mem::size_of::<Instance>(),
            wgpu::BufferUsages::VERTEX,
        );
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("far ground"),
            layout: &self.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: fars.as_entire_binding(),
            }],
        });
        self.fars = Some((fars, instances, group));
        self.worker = Some(FarWorker::new(source.clone(), &tiles, from));
    }

    /// Makes ready what `at` sees of `source`'s ground but the tiles in `full`.
    pub fn prepare(
        &mut self,
        gpu: &Gpu,
        source: &Shared,
        at: Vec3,
        frustum: &Frustum,
        full: &HashSet<(i64, i64)>,
    ) {
        let tile = |v: f32| (f64::from(v) / TILE_FT).floor() as i64;
        let from = (tile(at.x), tile(at.z));
        if !self.worker.as_ref().is_some_and(|w| w.reads(source)) {
            self.start(gpu, source, from);
        } else {
            let changed = source.far_changed();
            let new = |&tile: &(i64, i64)| {
                let (px, pz) = plate_of(tile);
                !self.places.contains_key(&Place::Plate(px, pz))
            };
            let new: Vec<_> = changed.iter().filter(|tile| new(tile)).collect();
            // An edge's changes are the tiles' past it too, where there's no ground.
            let there = |new: &[&(i64, i64)]| {
                let tiles: HashSet<_> = source.far_tiles().into_iter().collect();
                new.iter().any(|tile| tiles.contains(tile))
            };
            if !new.is_empty() && there(&new) {
                // Ground where there was none.
                self.start(gpu, source, from);
            } else if !changed.is_empty() {
                let worker = self.worker.as_ref().expect("checked");
                worker.want(&changed, from);
            }
        }
        let worker = self.worker.as_ref().expect("just started");
        let (fars, instances, _) = self.fars.as_ref().expect("just started");
        for (place, far) in worker.done() {
            let Some(&index) = self.places.get(&place) else {
                continue;
            };
            match far {
                Some(far) => {
                    let at = u64::from(index) * std::mem::size_of::<Far>() as u64;
                    gpu.queue.write_buffer(fars, at, bytemuck::bytes_of(&*far));
                    let (low, high) = (far.low, far.high);
                    self.kept.insert(place, Kept { index, low, high });
                }
                None => {
                    self.kept.remove(&place);
                }
            }
        }
        let drawn = chosen(&self.kept, full, at, frustum);
        gpu.queue.write_buffer(instances, 0, bytemuck::cast_slice(&drawn));
        self.drawn = drawn.len() as u32;
    }

    pub fn busy(&self) -> bool {
        self.worker.as_ref().is_some_and(FarWorker::busy)
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some((_, instances, group)) = &self.fars else {
            return;
        };
        if self.drawn == 0 {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, group, &[]);
        pass.set_vertex_buffer(0, instances.slice(..));
        pass.draw(0..VERTICES, 0..self.drawn);
    }
}

#[cfg(test)]
#[path = "far_ground_tests.rs"]
mod tests;

//! Draws the ground past what's read in full, where there's no fog to hide it: tiles from afar
//! (`ground/far.rs`) out to `TILES_FT`, and plates past that.

use std::collections::{BTreeSet, HashMap, HashSet};

use glam::Vec3;
use wanderdelve_ground::{PLATE_FT, PLATE_TILES, TILE_FT};

use crate::Gpu;
use crate::ground::cdlod::Frustum;
use crate::ground::far::{Far, FarWorker, Place, SIDE, plate_of};
use crate::ground::loader::Shared;
use crate::passes::{Context, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT};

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

/// Gives each of `tiles` with no place in `places`, and its plate, the next there is, the plates
/// first and then the tiles nearest tile `from`, up to `limit` in all. Gives the tiles that had none.
fn give_places(
    places: &mut HashMap<Place, u32>,
    tiles: Vec<(i64, i64)>,
    from: (i64, i64),
    limit: usize,
) -> Vec<(i64, i64)> {
    let mut new = tiles;
    new.retain(|&(x, z)| !places.contains_key(&Place::Tile(x, z)));
    new.sort_unstable_by_key(|&(x, z)| ((x - from.0).pow(2) + (z - from.1).pow(2), x, z));
    let plates: BTreeSet<(i64, i64)> = new.iter().map(|&t| plate_of(t)).collect();
    let plates = plates.into_iter().map(|(x, z)| Place::Plate(x, z));
    for place in plates.chain(new.iter().map(|&(x, z)| Place::Tile(x, z))) {
        let next = places.len();
        if next < limit {
            places.entry(place).or_insert(next as u32);
        }
    }
    new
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
                count: context.samples,
                ..Default::default()
            },
            multiview_mask: None,
            cache: context.cache,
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
        let tiles = self.make_room(gpu, source.far_tiles(), from);
        self.worker = Some(FarWorker::new(source.clone(), &tiles, from));
    }

    /// Gives those of `tiles`, and their plates, that have no place one, keeping what's drawn.
    /// Gives the tiles that were new.
    fn make_room(&mut self, gpu: &Gpu, tiles: Vec<(i64, i64)>, from: (i64, i64)) -> Vec<(i64, i64)> {
        // A Land too big for the GPU's buffers, some 46 miles square, goes without its furthest.
        let limit = gpu.device.limits().max_storage_buffer_binding_size as usize / std::mem::size_of::<Far>();
        let new = give_places(&mut self.places, tiles, from, limit);
        let had =
            self.fars.as_ref().map_or(0, |(fars, ..)| fars.size() as usize) / std::mem::size_of::<Far>();
        // What has no ground at all, as a thumbnail, still needs buffers.
        if self.fars.is_some() && self.places.len() <= had {
            return new;
        }
        // Half as many again, so that adding ground a little at a time seldom makes new buffers.
        let room = self
            .places
            .len()
            .max(had + had / 2)
            .clamp(LEAST, limit.max(LEAST)) as u64;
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
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        );
        let instances = buffer(
            "far ground drawn",
            std::mem::size_of::<Instance>(),
            wgpu::BufferUsages::VERTEX,
        );
        if let Some((before, ..)) = &self.fars {
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            encoder.copy_buffer_to_buffer(before, 0, &fars, 0, before.size());
            gpu.queue.submit([encoder.finish()]);
        }
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("far ground"),
            layout: &self.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: fars.as_entire_binding(),
            }],
        });
        self.fars = Some((fars, instances, group));
        new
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
            let mut changed = source.far_changed();
            let placed = |&tile: &(i64, i64)| {
                let (px, pz) = plate_of(tile);
                self.places.contains_key(&Place::Plate(px, pz))
            };
            // Ground where there was none, or past an edge, where there's none still.
            if !changed.iter().all(placed) {
                changed.extend(self.make_room(gpu, source.far_tiles(), from));
            }
            if !changed.is_empty() {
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

//! Placed objects (`objects/`, `objects.wgsl`): the tiles within reach read on a thread of their
//! own, each kind's mesh built the first time a tile has one, and drawn once for each of its copies
//! in every tile drawn, gathered into one list a kind as tiles come and go. Small objects are drawn to SMALL_FT from the camera and those 10 ft or taller, as
//! placed, to LARGE_FT, as the old client draws them (`render/sight.js`). A large one marked lofi
//! is drawn whole to LOFI_FT and as its lo-fi rendition past it: the rendition grows in over the
//! FADE_FT before it and the whole one shrinks away over the FADE_FT after, so one or the other is
//! always whole.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use crate::ground::loader::Shared;
use crate::ground::tiles::within;
use crate::objects::build::{ObjectMesh, copy_tint, object_mesh};
use crate::objects::lofi::lofi_recipe;
use crate::passes::{Context, Pass, Prepare, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT, SAMPLES};

/// How far from the camera small objects are drawn, and large ones.
pub const SMALL_FT: f32 = 500.0;
pub const LARGE_FT: f32 = 1600.0;
/// Where lo-fi renditions take over.
pub const LOFI_FT: f32 = 500.0;
/// How far a copy takes to shrink away or grow in, as the shader has it.
pub const FADE_FT: f32 = 40.0;
/// What's added to a kind for its lo-fi rendition's mesh.
const LOFI: &str = "#lofi";
/// An object this tall or taller, as placed, is large.
pub const LARGE_HEIGHT_FT: f64 = 10.0;
/// How much further than they're drawn tiles' objects are kept once made.
const KEEP_FT: f32 = 400.0;

/// One corner of a kind's mesh.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable, PartialEq)]
pub struct ObjectVertex {
    pub at: [f32; 3],
    pub color: [f32; 3],
    pub normal: [f32; 3],
    pub edge_dist: [f32; 4],
    pub edge_on: f32,
}

/// One placed copy of a kind.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable, PartialEq)]
pub struct Copy {
    pub foot: [f32; 3],
    pub yaw: f32,
    pub tint: [f32; 3],
    pub scale: f32,
    /// How far from the camera it's drawn: it grows in over the FADE_FT before `from`, where
    /// that's more than 0, and shrinks away from `out_from` to `out_to`.
    pub from: f32,
    pub out_from: f32,
    pub out_to: f32,
}

/// A tile's objects, made: the meshes of the kinds first met in it, and its copies by kind.
pub struct Made {
    pub tile: (i64, i64),
    pub meshes: Vec<(String, Vec<ObjectVertex>)>,
    pub copies: Vec<(String, Vec<Copy>)>,
}

/// A mesh's corners, as the pass draws them.
fn corners(mesh: &ObjectMesh) -> Vec<ObjectVertex> {
    (0..mesh.positions.len())
        .map(|i| ObjectVertex {
            at: mesh.positions[i],
            color: mesh.colors[i],
            normal: mesh.normals[i],
            edge_dist: mesh.edge_dist[i],
            edge_on: mesh.edge_on[i],
        })
        .collect()
}

/// What a tile's objects are: its copies of each kind there's a mesh for, and the meshes of those
/// not in `built`, which it adds them to. A kind's lo-fi rendition is a kind of its own, the kind
/// with LOFI after it.
pub fn make(source: &Shared, tile: (i64, i64), built: &mut HashMap<String, bool>) -> Made {
    let mut made = Made {
        tile,
        meshes: Vec::new(),
        copies: Vec::new(),
    };
    let mut by_kind: HashMap<String, Vec<Copy>> = HashMap::new();
    for placed in source.placed_objects(tile.0, tile.1) {
        let Some(recipe) = source.object_recipe(&placed.kind) else {
            continue;
        };
        let mut drawn = |kind: String, mesh: &dyn Fn() -> Option<ObjectMesh>| {
            *built.entry(kind.clone()).or_insert_with(|| match mesh() {
                Some(mesh) => {
                    made.meshes.push((kind, corners(&mesh)));
                    true
                }
                None => false,
            })
        };
        if !drawn(placed.kind.clone(), &|| object_mesh(&recipe, &[])) {
            continue;
        }
        let large = placed.height * placed.scale >= LARGE_HEIGHT_FT;
        let lofi = large
            && recipe.lofi
            && drawn(format!("{}{LOFI}", placed.kind), &|| {
                lofi_recipe(&recipe).and_then(|r| object_mesh(&r, &[]))
            });
        let [x, y, z] = placed.at;
        let copy = Copy {
            foot: [x as f32, y as f32, z as f32],
            yaw: placed.yaw as f32,
            tint: copy_tint(x, z, recipe.color_vary).as_vec3().to_array(),
            scale: placed.scale as f32,
            ..Default::default()
        };
        let reach = if large { LARGE_FT } else { SMALL_FT };
        if lofi {
            by_kind
                .entry(format!("{}{LOFI}", placed.kind))
                .or_default()
                .push(Copy {
                    from: LOFI_FT,
                    out_from: LARGE_FT - FADE_FT,
                    out_to: LARGE_FT,
                    ..copy
                });
        }
        let (out_from, out_to) = if lofi {
            (LOFI_FT, LOFI_FT + FADE_FT)
        } else {
            (reach - FADE_FT, reach)
        };
        by_kind.entry(placed.kind).or_default().push(Copy {
            out_from,
            out_to,
            ..copy
        });
    }
    made.copies = by_kind.into_iter().collect();
    made.copies.sort_by(|a, b| a.0.cmp(&b.0));
    made
}

/// The thread making tiles' objects, for one source.
struct Worker {
    source: Shared,
    ask: Sender<(i64, i64)>,
    done: Receiver<Made>,
}

impl Worker {
    fn new(source: Shared) -> Worker {
        let (ask, asked) = channel::<(i64, i64)>();
        let (send, done) = channel();
        let theirs = source.clone();
        std::thread::Builder::new()
            .name("objects".into())
            .spawn(move || {
                let mut built = HashMap::new();
                for tile in asked {
                    if send.send(make(&theirs, tile, &mut built)).is_err() {
                        return;
                    }
                }
            })
            .expect("the objects' thread starts");
        Worker { source, ask, done }
    }
}

/// A tile's copies of one kind.
type KindCopies = (String, Vec<Copy>);

/// A kind's copies in every tile drawn: the kind, their buffer, and how many.
type Batch = (String, wgpu::Buffer, u32);

pub struct ObjectPass {
    pipeline: wgpu::RenderPipeline,
    worker: Option<Worker>,
    /// Each kind's mesh and how many corners it has.
    kinds: HashMap<String, (wgpu::Buffer, u32)>,
    asked: HashSet<(i64, i64)>,
    /// Each tile made: its copies of each kind.
    tiles: HashMap<(i64, i64), Vec<KindCopies>>,
    drawn: Vec<(i64, i64)>,
    batches: Vec<Batch>,
}

impl ObjectPass {
    pub fn new(context: &Context<'_>) -> ObjectPass {
        let device = context.device;
        let module = shader(context, "objects", include_str!("objects.wgsl"));
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("objects"),
            bind_group_layouts: &[Some(context.frame_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("objects"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[
                    Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<ObjectVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 8 => Float32x4, 9 => Float32
                        ],
                    }),
                    Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<Copy>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![
                            3 => Float32x3, 4 => Float32, 5 => Float32x3, 6 => Float32, 7 => Float32x3
                        ],
                    }),
                ],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            // Seen from both sides, as the old client draws them.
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
        ObjectPass {
            pipeline,
            worker: None,
            kinds: HashMap::new(),
            asked: HashSet::new(),
            tiles: HashMap::new(),
            drawn: Vec::new(),
            batches: Vec::new(),
        }
    }
}

impl ObjectPass {
    /// Each kind's copies in every tile drawn, on the GPU.
    fn batch(&mut self, device: &wgpu::Device) {
        let mut all: std::collections::BTreeMap<&str, Vec<Copy>> = Default::default();
        for tile in &self.drawn {
            for (kind, copies) in self.tiles.get(tile).into_iter().flatten() {
                all.entry(kind).or_default().extend(copies);
            }
        }
        self.batches = all
            .into_iter()
            .map(|(kind, copies)| {
                let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("object copies"),
                    contents: bytemuck::cast_slice(&copies),
                    usage: wgpu::BufferUsages::VERTEX,
                });
                (kind.to_string(), buffer, copies.len() as u32)
            })
            .collect();
    }
}

/// How far (x, z) is from tile `tile`'s nearest edge, 0 inside it.
fn gap(tile: (i64, i64), x: f32, z: f32) -> f32 {
    let size = wanderdelve_ground::TILE_FT as f32;
    let (x0, z0) = (tile.0 as f32 * size, tile.1 as f32 * size);
    let near_x = x.clamp(x0, x0 + size);
    let near_z = z.clamp(z0, z0 + size);
    (near_x - x).hypot(near_z - z)
}

impl Pass for ObjectPass {
    fn name(&self) -> &'static str {
        "objects"
    }

    fn prepare(&mut self, prepare: &mut Prepare<'_>) {
        let Some(source) = prepare.ground else {
            self.worker = None;
            self.drawn.clear();
            self.batches.clear();
            return;
        };
        if !self
            .worker
            .as_ref()
            .is_some_and(|w| std::sync::Arc::ptr_eq(&w.source, source))
        {
            self.worker = Some(Worker::new(source.clone()));
            self.kinds.clear();
            self.asked.clear();
            self.tiles.clear();
            self.batches.clear();
        }
        let worker = self.worker.as_ref().expect("just made");
        let device = &prepare.gpu.device;
        let mut changed = false;
        for made in worker.done.try_iter() {
            for (kind, corners) in made.meshes {
                let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("object"),
                    contents: bytemuck::cast_slice(&corners),
                    usage: wgpu::BufferUsages::VERTEX,
                });
                self.kinds.insert(kind, (buffer, corners.len() as u32));
            }
            changed |= self.drawn.contains(&made.tile);
            self.tiles.insert(made.tile, made.copies);
        }
        let at = prepare.camera.at;
        self.tiles
            .retain(|&t, _| gap(t, at.x, at.z) <= LARGE_FT + KEEP_FT);
        self.asked.retain(|&t| gap(t, at.x, at.z) <= LARGE_FT + KEEP_FT);
        let drawn = within(at.x, at.z, LARGE_FT);
        changed |= drawn != self.drawn;
        self.drawn = drawn;
        for &tile in &self.drawn {
            if self.asked.insert(tile) {
                let _ = worker.ask.send(tile);
            }
        }
        if changed {
            self.batch(device);
        }
    }

    fn busy(&self) -> bool {
        self.drawn.iter().any(|t| !self.tiles.contains_key(t))
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        for (kind, buffer, count) in &self.batches {
            let Some((mesh, corners)) = self.kinds.get(kind) else {
                continue;
            };
            pass.set_vertex_buffer(0, mesh.slice(..));
            pass.set_vertex_buffer(1, buffer.slice(..));
            pass.draw(0..*corners, 0..*count);
        }
    }
}

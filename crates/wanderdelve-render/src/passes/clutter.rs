//! Ground clutter (`clutter/`, `clutter.wgsl`), drawn round the camera to RADIUS_FT as the old
//! client's `render/clutterMeshes.js` draws it: each tile's clutter worked out on a thread of its
//! own, each shape's pieces from every tile near gathered into one list as the camera moves
//! GATHER_FT, leaving out those gone in the fade, and each drawn at once. From FADE_FROM of the
//! radius out it gets sparser, each piece going at its own distance, and those left fainter and
//! smaller; fainter is fewer of a piece's pixels drawn, dithered, so nothing needs sorting.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};

use bytemuck::{Pod, Zeroable};
use glam::{DQuat, DVec3};
use wgpu::util::DeviceExt;

use crate::clutter::KINDS;
use crate::clutter::cells::{cell, near_water};
use crate::clutter::place::{Clutter, tile_clutter};
use crate::clutter::shapes::{FROND_H, FROND_W, frond_picture, variants};
use crate::ground::loader::Shared;
use crate::ground::tiles::within;
use crate::passes::{Context, Pass, Prepare, halved, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT, SAMPLES};
use wanderdelve_ground::{CELL_FT, PLATE_FT, SLAB_REACH_FT, TILE_CELLS, TILE_FT, biome_tags};

use crate::clutter::covers::{covered_cells, covers_over};
use crate::clutter::mouths::{Faces, Mouths, mouth_clutter};
use crate::clutter::place::STEEP_DEG;

/// How far from the camera clutter's drawn.
pub const RADIUS_FT: f32 = 240.0;
/// The share of the radius past which it gets sparser.
pub const FADE_FROM: f32 = 0.55;
/// What's drawn is gathered again when the camera's moved this far.
const GATHER_FT: f32 = 40.0;

/// One corner of a shape.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable, PartialEq)]
pub struct ClutterVertex {
    pub at: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

/// One piece: where it stands, its size, its turn (a quaternion, x, y, z, w), its colour,
/// linear, its own number, 0 to 1, which picks where it goes in the fade, and when its tile was
/// first drawn, in seconds on the frame's clock, from which it fades in.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable, PartialEq)]
pub struct Piece {
    pub at: [f32; 3],
    pub scale: f32,
    pub turn: [f32; 4],
    pub color: [f32; 3],
    pub own: f32,
    pub born: f32,
}

/// A shape's variant, as pieces are sorted into them: the shape and which variant.
pub type Slot = (&'static str, usize);

/// Pieces by the shape variant each is drawn with.
pub type Slots = BTreeMap<Slot, Vec<Piece>>;

/// A piece's own number, 0 to 1, from where it stands, as the old client's `ownNumber`.
pub fn own_number(x: f64, z: f64) -> f32 {
    // Math.round, which rounds halves up.
    let q = |v: f64| (v * 16.0 + 0.5).floor() as i64 as i32;
    let mut h = q(x).wrapping_mul(73_856_093) ^ q(z).wrapping_mul(19_349_663);
    h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(0x5bd1_e995_u32 as i32);
    h ^= ((h as u32) >> 15) as i32;
    (f64::from(h as u32) / 4_294_967_296.0) as f32
}

/// An sRGB channel, linear.
fn linear(c: f64) -> f32 {
    (if c < 0.04045 {
        c * 0.0773993808
    } else {
        (c * 0.9478672986 + 0.0521327014).powf(2.4)
    }) as f32
}

/// The pieces of `instances`, by the shape variant each is drawn with.
pub fn pieces(instances: &[Clutter]) -> BTreeMap<Slot, Vec<Piece>> {
    let mut out: BTreeMap<Slot, Vec<Piece>> = BTreeMap::new();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for item in instances {
        let Some(kind) = KINDS.get(item.kind) else {
            continue;
        };
        let up = DVec3::from_array(item.normal);
        let turn = DQuat::from_rotation_arc(DVec3::Y, up) * DQuat::from_rotation_y(item.yaw);
        for (p, part) in kind.parts.iter().enumerate() {
            let Some(rgb) = item.colors[p] else {
                continue;
            };
            let shape: &'static str = part.shape.as_str();
            let many = *counts.entry(shape).or_insert_with(|| variants(shape).len());
            if many == 0 {
                continue;
            }
            // Each takes a variant from its turn, which is already random.
            let v = (item.yaw * 1000.0).floor() as usize % many;
            out.entry((shape, v)).or_default().push(Piece {
                at: [item.x as f32, item.y as f32, item.z as f32],
                scale: item.scale as f32,
                turn: turn.as_quat().to_array(),
                color: rgb.map(linear),
                own: own_number(item.x, item.z),
                born: 0.0,
            });
        }
    }
    out
}

/// The slabs that may lie over tile `tile`: those of the plates it's in or near.
fn slabs_near(source: &Shared, tile: (i64, i64)) -> Vec<wanderdelve_ground::Slab> {
    let (x0, z0) = (tile.0 as f64 * TILE_FT, tile.1 as f64 * TILE_FT);
    let plate = |v: f64| (v / PLATE_FT).floor() as i64;
    let (px0, px1) = (plate(x0 - SLAB_REACH_FT), plate(x0 + TILE_FT + SLAB_REACH_FT));
    let (pz0, pz1) = (plate(z0 - SLAB_REACH_FT), plate(z0 + TILE_FT + SLAB_REACH_FT));
    (pz0..=pz1)
        .flat_map(|pz| (px0..=px1).map(move |px| (px, pz)))
        .flat_map(|(px, pz)| source.plate_slabs(px, pz))
        .collect()
}

/// Tile `tile`'s clutter, from `source`, less what grows on roads, under level slabs, where
/// structures stand or where cave mouths reach, and what grows round the mouths.
pub fn make(source: &Shared, tile: (i64, i64)) -> Vec<Clutter> {
    let Some(own) = source.tile(tile.0, tile.1) else {
        return Vec::new();
    };
    let n = TILE_CELLS as i64;
    let mut near_tiles: HashMap<(i64, i64), Option<wanderdelve_ground::DrawnTile>> = HashMap::new();
    let near = near_water(&own, |i, j| {
        let (tx, tz) = (tile.0 + i.div_euclid(n), tile.1 + j.div_euclid(n));
        let k = (j.rem_euclid(n) * n + i.rem_euclid(n)) as usize;
        let level_of = |t: &wanderdelve_ground::DrawnTile| {
            let level = t.level.as_ref()?[k];
            (!level.is_nan()).then(|| (level, t.kind.get(k).copied().unwrap_or(0)))
        };
        if (tx, tz) == tile {
            return level_of(&own);
        }
        // Off the tiles is the sea.
        match near_tiles.entry((tx, tz)).or_insert_with(|| source.tile(tx, tz)) {
            Some(t) => level_of(t),
            None => Some((0.0, 0)),
        }
    });
    let mouths: HashSet<usize> = own
        .mouth
        .as_ref()
        .map(|m| m.cells.iter().copied().collect())
        .unwrap_or_default();
    let all = tile_clutter(
        tile.0,
        tile.1,
        |i, j| cell(&own, &near, i, j),
        |x, z| source.ground_height(x, z).unwrap_or(0.0),
    );
    let covered = covered_cells(
        &covers_over(&slabs_near(source, tile), tile.0, tile.1),
        tile.0,
        tile.1,
    );
    let standing = crate::ground::holes::mask_over_tile(source, tile);
    let road = |k: usize| {
        own.road
            .as_ref()
            .is_some_and(|r| r.get(k).is_some_and(|&v| v != 0))
    };
    let (x0, z0) = (tile.0 as f64 * TILE_FT, tile.1 as f64 * TILE_FT);
    let round_mouths = own
        .mouth
        .as_ref()
        .and_then(|pieces| Some((pieces, source.mouth_rock(tile.0, tile.1)?)))
        .map(|(pieces, rock)| {
            let cell_of = |x: f64, z: f64| {
                let i = (((x - x0) / CELL_FT).floor().max(0.0) as usize).min(TILE_CELLS - 1);
                let j = (((z - z0) / CELL_FT).floor().max(0.0) as usize).min(TILE_CELLS - 1);
                cell(&own, &near, i, j)
            };
            let tags_at = |x: f64, z: f64| -> Vec<&'static str> {
                biome_tags(cell_of(x, z).biome as u8)
                    .iter()
                    .map(String::as_str)
                    .collect()
            };
            // Bare rock: ground too steep to stand on, which the ground draws as rock.
            let rock_at = |x: f64, z: f64| cell_of(x, z).slope >= STEEP_DEG;
            let ground: Vec<f64> = pieces.corners.iter().flatten().map(|&v| f64::from(v)).collect();
            let rock_local: Vec<f64> = rock
                .rock
                .iter()
                .flat_map(|p| [p[0] - x0, p[1], p[2] - z0])
                .collect();
            let indices = |n: usize| (0..n as u32).collect::<Vec<u32>>();
            let (ground_indices, rock_indices) = (indices(pieces.corners.len()), indices(rock.rock.len()));
            let entrances = source.cave_entrances();
            mouth_clutter(
                tile.0,
                tile.1,
                &Mouths {
                    ground: Some(Faces {
                        positions: &ground,
                        indices: &ground_indices,
                    }),
                    rock: Faces {
                        positions: &rock_local,
                        indices: &rock_indices,
                    },
                    lips: &rock.lips,
                    entrances: &entrances,
                    tags_at: &tags_at,
                    rock_at: &rock_at,
                },
            )
        })
        .unwrap_or_default();
    all.into_iter()
        .filter(|c| {
            let i = (((c.x - x0) / CELL_FT).floor() as usize).min(TILE_CELLS - 1);
            let j = (((c.z - z0) / CELL_FT).floor() as usize).min(TILE_CELLS - 1);
            let k = j * TILE_CELLS + i;
            !mouths.contains(&k) && !covered.contains(&k) && !road(k) && !standing.at(c.x, c.z)
        })
        // A tuft round a crag's foot can reach past the tile's edge, where it's left out rather
        // than drawn over the next tile's.
        .chain(
            round_mouths
                .into_iter()
                .filter(|c| (x0..x0 + TILE_FT).contains(&c.x) && (z0..z0 + TILE_FT).contains(&c.z)),
        )
        .collect()
}

#[cfg(test)]
#[path = "clutter_tests.rs"]
mod tests;

/// The thread working out tiles' clutter, for one source.
struct Worker {
    source: Shared,
    ask: Sender<(i64, i64)>,
    done: Receiver<((i64, i64), Slots)>,
}

impl Worker {
    fn new(source: Shared) -> Worker {
        let (ask, asked) = channel::<(i64, i64)>();
        let (send, done) = channel();
        let theirs = source.clone();
        std::thread::Builder::new()
            .name("clutter".into())
            .spawn(move || {
                for tile in asked {
                    if send.send((tile, pieces(&make(&theirs, tile)))).is_err() {
                        return;
                    }
                }
            })
            .expect("the clutter's thread starts");
        Worker { source, ask, done }
    }
}

/// Stamps a tile's pieces with when the tile was first drawn: `seconds`, now, or long ago while
/// settling for a picture, so they show at once; or, for a tile drawn already, `was`, when it was
/// first drawn, so it doesn't fade in again.
pub fn stamp(was: Option<&Slots>, pieces: &mut Slots, seconds: Option<f32>) {
    let kept = was.and_then(|t| t.values().flatten().next()).map(|p| p.born);
    let born = kept.unwrap_or(seconds.unwrap_or(LONG_AGO));
    for piece in pieces.values_mut().flatten() {
        piece.born = born;
    }
}

/// When pieces drawn as if they'd been there all along were first drawn, seconds on the frame's
/// clock.
const LONG_AGO: f32 = -1e9;

/// Whether a piece with its own number `own` still shows `d` from the camera: everything nearer
/// than FADE_FROM of the radius, and past it each until its own distance across the fade.
pub fn shows(own: f32, d: f32) -> bool {
    let from = RADIUS_FT * FADE_FROM;
    d < from + own * (RADIUS_FT - from)
}

pub struct ClutterPass {
    pipeline: wgpu::RenderPipeline,
    frond: wgpu::BindGroup,
    worker: Option<Worker>,
    /// Each shape variant's corners, and how many.
    shapes: HashMap<Slot, (wgpu::Buffer, u32)>,
    asked: HashSet<(i64, i64)>,
    tiles: HashMap<(i64, i64), Slots>,
    /// Where it was gathered from, and each shape's pieces gathered, and how many.
    gathered: Option<(f32, f32)>,
    drawn: Vec<(Slot, wgpu::Buffer, u32)>,
    near: Vec<(i64, i64)>,
}

impl ClutterPass {
    pub fn new(context: &Context<'_>) -> ClutterPass {
        let device = context.device;
        let module = shader(context, "clutter", include_str!("clutter.wgsl"));
        let levels = halved(&frond_picture(), FROND_W as usize, FROND_H as usize);
        let texture = device.create_texture_with_data(
            context.queue,
            &wgpu::TextureDescriptor {
                label: Some("frond"),
                size: wgpu::Extent3d {
                    width: FROND_W,
                    height: FROND_H,
                    depth_or_array_layers: 1,
                },
                mip_level_count: levels.len() as u32,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::MipMajor,
            &levels.concat(),
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("frond"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let frond_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frond"),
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
            ],
        });
        let frond = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frond"),
            layout: &frond_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&texture.create_view(&Default::default())),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("clutter"),
            bind_group_layouts: &[Some(context.frame_layout), Some(&frond_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("clutter"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[
                    Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<ClutterVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2],
                    }),
                    Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<Piece>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![
                            3 => Float32x3, 4 => Float32, 5 => Float32x4, 6 => Float32x3, 7 => Float32,
                            8 => Float32
                        ],
                    }),
                ],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(COLOR_FORMAT.into())],
            }),
            // Seen from both sides.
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
        ClutterPass {
            pipeline,
            frond,
            worker: None,
            shapes: HashMap::new(),
            asked: HashSet::new(),
            tiles: HashMap::new(),
            gathered: None,
            drawn: Vec::new(),
            near: Vec::new(),
        }
    }

    /// Each shape's pieces from every tile near that can show from (x, z), on the GPU.
    fn gather(&mut self, device: &wgpu::Device, x: f32, z: f32) {
        let mut all: BTreeMap<Slot, Vec<Piece>> = BTreeMap::new();
        let reach = RADIUS_FT + GATHER_FT;
        for tile in &self.near {
            for (slot, pieces) in self.tiles.get(tile).into_iter().flatten() {
                let kept = pieces.iter().filter(|p| {
                    let d = (p.at[0] - x).hypot(p.at[2] - z);
                    d <= reach && shows(p.own, d - GATHER_FT)
                });
                all.entry(*slot).or_default().extend(kept);
            }
        }
        for slot in all.keys() {
            self.shapes.entry(*slot).or_insert_with(|| {
                let shape = &variants(slot.0)[slot.1];
                let corners: Vec<ClutterVertex> = (0..shape.positions.len())
                    .map(|i| ClutterVertex {
                        at: shape.positions[i],
                        normal: shape.normals[i],
                        uv: shape.uvs[i],
                    })
                    .collect();
                let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("clutter shape"),
                    contents: bytemuck::cast_slice(&corners),
                    usage: wgpu::BufferUsages::VERTEX,
                });
                (buffer, corners.len() as u32)
            });
        }
        self.drawn = all
            .into_iter()
            .filter(|(_, pieces)| !pieces.is_empty())
            .map(|(slot, pieces)| {
                let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("clutter pieces"),
                    contents: bytemuck::cast_slice(&pieces),
                    usage: wgpu::BufferUsages::VERTEX,
                });
                (slot, buffer, pieces.len() as u32)
            })
            .collect();
        self.gathered = Some((x, z));
    }
}

impl Pass for ClutterPass {
    fn name(&self) -> &'static str {
        "clutter"
    }

    fn prepare(&mut self, prepare: &mut Prepare<'_>) {
        let Some(source) = prepare.ground else {
            self.worker = None;
            self.drawn.clear();
            self.near.clear();
            return;
        };
        if !self
            .worker
            .as_ref()
            .is_some_and(|w| std::sync::Arc::ptr_eq(&w.source, source))
        {
            self.worker = Some(Worker::new(source.clone()));
            self.asked.clear();
            self.tiles.clear();
            self.gathered = None;
        }
        let worker = self.worker.as_ref().expect("just made");
        let mut changed = false;
        for (tile, mut pieces) in worker.done.try_iter() {
            stamp(self.tiles.get(&tile), &mut pieces, prepare.seconds);
            self.tiles.insert(tile, pieces);
            changed = true;
        }
        let at = prepare.camera.at;
        let near = within(at.x, at.z, RADIUS_FT + GATHER_FT);
        self.tiles.retain(|t, _| near.contains(t));
        self.asked.retain(|t| near.contains(t));
        for &tile in &near {
            if self.asked.insert(tile) {
                let _ = worker.ask.send(tile);
            }
        }
        changed |= near != self.near;
        self.near = near;
        let moved = self
            .gathered
            .is_none_or(|(x, z)| (x - at.x).hypot(z - at.z) > GATHER_FT);
        if changed || moved {
            self.gather(&prepare.gpu.device, at.x, at.z);
        }
    }

    fn busy(&self) -> bool {
        self.near.iter().any(|t| !self.tiles.contains_key(t))
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, &self.frond, &[]);
        for (slot, pieces, count) in &self.drawn {
            let Some((shape, corners)) = self.shapes.get(slot) else {
                continue;
            };
            pass.set_vertex_buffer(0, shape.slice(..));
            pass.set_vertex_buffer(1, pieces.slice(..));
            pass.draw(0..*corners, 0..*count);
        }
    }
}

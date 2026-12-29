//! Ground clutter (`clutter/`, `clutter.wgsl`), drawn round the camera to RADIUS_FT as the old
//! client's `render/clutterMeshes.js` draws it: each tile's clutter worked out on a thread of its
//! own, each shape's pieces from every tile near gathered into one list as the camera moves
//! GATHER_FT, leaving out those gone in the fade, and each drawn at once. From FADE_FROM of the
//! radius out it gets sparser, each piece fading at its own distance, and those left
//! smaller; fading is fewer of a pixel's samples drawn (`fades.wgsl`), so nothing needs sorting. Its
//! kinds are objects from the packages (`TileSource::object_recipe`), each built once as the
//! objects pass builds it, a mesh for its plain pieces and one for each picture it wears.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use bytemuck::{Pod, Zeroable};
use glam::{DQuat, DVec3};
use wgpu::util::DeviceExt;

use crate::clutter::cells::{cell, near_water};
use crate::clutter::place::{Clutter, Look, cave_clutter, tile_clutter};
use crate::ground::loader::Shared;
use crate::ground::tiles::within;
use crate::passes::objects::{GpuRange, Wears, decode, parts};
use crate::passes::{Context, Pass, Prepare, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT};
use wanderdelve_ground::{CELL_FT, PLATE_FT, SLAB_REACH_FT, TILE_CELLS, TILE_FT};

use crate::clutter::covers::{covered_cells, covers_over};

/// The clutter's shader.
pub(crate) const SHADER: &str = concat!(include_str!("fades.wgsl"), "\n", include_str!("clutter.wgsl"));

/// How far from the camera clutter's drawn.
pub const RADIUS_FT: f32 = 240.0;
/// The share of the radius past which it gets sparser.
pub const FADE_FROM: f32 = 0.55;
/// What's drawn is gathered again when the camera's moved this far.
const GATHER_FT: f32 = 40.0;

/// One corner of a kind's mesh: where it is, which way it faces, where it is on its picture (below
/// 0 for a mesh that wears none), its colour, and for a colour each piece picks from a range, its
/// palette colour and where its ranges are in the pass's table and how many (0 for none).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable, PartialEq)]
pub struct ClutterVertex {
    pub at: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 3],
    pub swatch: [u32; 3],
}

/// One piece: where it stands, its size, its turn (a quaternion, x, y, z, w), its own number, 0
/// to 1, which picks where it goes in the fade, when its tile was first drawn, in seconds on the
/// frame's clock, from which it fades in, and the number it picks its colours by.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable, PartialEq)]
pub struct Piece {
    pub at: [f32; 3],
    pub scale: f32,
    pub turn: [f32; 4],
    pub own: f32,
    pub born: f32,
    pub pick: u32,
}

/// Pieces by the kind of object each is.
pub type Slots = BTreeMap<Arc<str>, Vec<Piece>>;

/// What a piece picks its colours by, as a placed object's own number is salted.
const PICK_SALT: u32 = 0x1f83_d9ab;

/// A piece's own number, 0 to 1, from where it stands, as the old client's `ownNumber`.
pub fn own_number(x: f64, z: f64) -> f32 {
    // Math.round, which rounds halves up.
    let q = |v: f64| (v * 16.0 + 0.5).floor() as i64 as i32;
    let mut h = q(x).wrapping_mul(73_856_093) ^ q(z).wrapping_mul(19_349_663);
    h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(0x5bd1_e995_u32 as i32);
    h ^= ((h as u32) >> 15) as i32;
    (f64::from(h as u32) / 4_294_967_296.0) as f32
}

/// The pieces of `instances`, by the kind each is.
pub fn pieces(instances: &[Clutter]) -> Slots {
    let mut out = Slots::new();
    for item in instances {
        let up = DVec3::from_array(item.normal);
        let turn = DQuat::from_rotation_arc(DVec3::Y, up) * DQuat::from_rotation_y(item.yaw);
        let pick = wanderdelve_ground::own::own_roll(item.x, item.z, PICK_SALT);
        out.entry(item.kind.clone()).or_default().push(Piece {
            at: [item.x as f32, item.y as f32, item.z as f32],
            scale: item.scale as f32,
            turn: turn.as_quat().to_array(),
            own: own_number(item.x, item.z),
            born: 0.0,
            pick: (pick * 4294967296.0) as u32,
        });
    }
    out
}

/// What each kind a rule names grows as, from `source`'s objects: a variant set's kinds or the
/// kind itself, with the first's size range and whether it lies along the ground.
fn look_of(source: &Shared, kind: &str) -> Option<Arc<Look>> {
    let mut variants: Vec<Arc<str>> = source.object_set(kind).into_iter().map(Arc::from).collect();
    if variants.is_empty() && source.object_recipe(kind).is_some() {
        variants.push(Arc::from(kind));
    }
    let first = source.object_recipe(variants.first()?)?;
    Some(Arc::new(Look {
        variants,
        size: first.size.unwrap_or([1.0, 1.0]),
        lie: first.lie,
    }))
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
/// structures stand or where cave mouths reach, and what grows on the floors of the caves under it.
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
    let known: std::cell::RefCell<HashMap<String, Option<Arc<Look>>>> = Default::default();
    let looks = |kind: &str| {
        let mut known = known.borrow_mut();
        known
            .entry(kind.to_string())
            .or_insert_with(|| look_of(source, kind))
            .clone()
    };
    let all = tile_clutter(
        tile.0,
        tile.1,
        &own.biomes,
        &looks,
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
    let mut out: Vec<Clutter> = all
        .into_iter()
        .filter(|c| {
            let i = (((c.x - x0) / CELL_FT).floor() as usize).min(TILE_CELLS - 1);
            let j = (((c.z - z0) / CELL_FT).floor() as usize).min(TILE_CELLS - 1);
            let k = j * TILE_CELLS + i;
            !mouths.contains(&k) && !covered.contains(&k) && !road(k) && !standing.at(c.x, c.z)
        })
        .collect();
    source.cave_floors(tile, &mut |theme, bake| {
        out.extend(cave_clutter(tile.0, tile.1, &theme.clutter, bake, &looks));
    });
    out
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

/// A kind's mesh on the GPU: its corners and how many, and the picture it wears, if any.
struct Mesh {
    corners: wgpu::Buffer,
    count: u32,
    picture: Option<String>,
}

pub struct ClutterPass {
    pipeline: wgpu::RenderPipeline,
    picture_layout: wgpu::BindGroupLayout,
    ranges_layout: wgpu::BindGroupLayout,
    /// What a mesh that wears no picture is given: a white pixel.
    plain: wgpu::BindGroup,
    worker: Option<Worker>,
    /// Each kind's meshes, none for a kind there's nothing to draw of.
    kinds: HashMap<Arc<str>, Vec<Mesh>>,
    /// The pictures they wear, by key, None for one that won't decode.
    pictures: HashMap<String, Option<wgpu::BindGroup>>,
    /// Every kind's colour ranges, and on the GPU.
    ranges: Vec<GpuRange>,
    ranges_group: wgpu::BindGroup,
    /// The tiles asked for, those of them yet to come, and those changed since they were asked for.
    asked: HashSet<(i64, i64)>,
    coming: HashSet<(i64, i64)>,
    changed: HashSet<(i64, i64)>,
    tiles: HashMap<(i64, i64), Slots>,
    /// Where it was gathered from, and each kind's pieces gathered, and how many.
    gathered: Option<(f32, f32)>,
    drawn: Vec<(Arc<str>, wgpu::Buffer, u32)>,
    near: Vec<(i64, i64)>,
}

/// A picture on the GPU, its levels from `levels`, `size` across, and a bind group for it.
fn picture_group(
    context: (&wgpu::Device, &wgpu::Queue),
    layout: &wgpu::BindGroupLayout,
    size: [u32; 2],
    levels: &[Vec<u8>],
) -> wgpu::BindGroup {
    let (device, queue) = context;
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("clutter picture"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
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
        label: Some("clutter picture"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("clutter picture"),
        layout,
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
    })
}

/// The colour ranges' table on the GPU; never empty, as a binding can't be.
fn ranges_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    ranges: &[GpuRange],
) -> wgpu::BindGroup {
    let one = [GpuRange::default()];
    let table = if ranges.is_empty() { &one[..] } else { ranges };
    let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("clutter ranges"),
        contents: bytemuck::cast_slice(table),
        usage: wgpu::BufferUsages::STORAGE,
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("clutter ranges"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    })
}

impl ClutterPass {
    pub fn new(context: &Context<'_>) -> ClutterPass {
        let device = context.device;
        let module = shader(context, "clutter", SHADER);
        let picture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("clutter picture"),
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
        let ranges_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("clutter ranges"),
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
        let plain = picture_group((device, context.queue), &picture_layout, [1, 1], &[vec![255; 4]]);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("clutter"),
            bind_group_layouts: &[
                Some(context.frame_layout),
                Some(&picture_layout),
                Some(&ranges_layout),
            ],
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
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 9 => Float32x3, 10 => Uint32x3
                        ],
                    }),
                    Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<Piece>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![
                            3 => Float32x3, 4 => Float32, 5 => Float32x4, 7 => Float32, 8 => Float32, 6 => Uint32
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
                count: context.samples,
                ..Default::default()
            },
            multiview_mask: None,
            cache: context.cache,
        });
        let ranges_group = ranges_group(device, &ranges_layout, &[]);
        ClutterPass {
            pipeline,
            picture_layout,
            ranges_layout,
            plain,
            worker: None,
            kinds: HashMap::new(),
            pictures: HashMap::new(),
            ranges: Vec::new(),
            ranges_group,
            asked: HashSet::new(),
            coming: HashSet::new(),
            changed: HashSet::new(),
            tiles: HashMap::new(),
            gathered: None,
            drawn: Vec::new(),
            near: Vec::new(),
        }
    }

    /// Kind `kind`'s meshes from `source`, its pictures put on the GPU and its colour ranges added
    /// to the table; whether it added any ranges.
    fn build(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), source: &Shared, kind: &str) -> bool {
        let Some(recipe) = source.object_recipe(kind) else {
            self.kinds.insert(Arc::from(kind), Vec::new());
            return false;
        };
        let (parts, _) = parts(source, kind, &recipe, None);
        let mut meshes = Vec::new();
        let mut added = false;
        for part in parts {
            let picture = match part.wears {
                Wears::Plain => None,
                Wears::Picture(key) => Some(key),
                Wears::Overlay(_)
                | Wears::Ground
                | Wears::Marks
                | Wears::Blended
                | Wears::BlendedOverlay(_) => continue,
            };
            if let Some(key) = &picture
                && !self.pictures.contains_key(key)
            {
                let group = source
                    .object_picture(key)
                    .and_then(|p| decode(key, &p))
                    .map(|d| picture_group(gpu, &self.picture_layout, d.size, &d.levels));
                self.pictures.insert(key.clone(), group);
            }
            let base = self.ranges.len() as u32;
            added |= !part.ranges.is_empty();
            self.ranges.extend(part.ranges);
            let corners: Vec<ClutterVertex> = part
                .corners
                .iter()
                .map(|c| ClutterVertex {
                    at: c.at,
                    normal: c.normal,
                    uv: if picture.is_some() { c.uv } else { [-1.0; 2] },
                    // Clutter's lit as it stands, without the shade objects take toward the ground.
                    color: if c.swatch[2] > 0 { [1.0; 3] } else { c.color },
                    swatch: if c.swatch[2] > 0 {
                        [c.swatch[0], c.swatch[1] + base, c.swatch[2]]
                    } else {
                        [0; 3]
                    },
                })
                .collect();
            if corners.is_empty() {
                continue;
            }
            meshes.push(Mesh {
                corners: gpu.0.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("clutter kind"),
                    contents: bytemuck::cast_slice(&corners),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
                count: corners.len() as u32,
                picture,
            });
        }
        self.kinds.insert(Arc::from(kind), meshes);
        added
    }

    /// Each kind's pieces from every tile near that can show from (x, z), on the GPU.
    fn gather(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), x: f32, z: f32) {
        let mut all: BTreeMap<Arc<str>, Vec<Piece>> = BTreeMap::new();
        let reach = RADIUS_FT + GATHER_FT;
        for tile in &self.near {
            for (kind, pieces) in self.tiles.get(tile).into_iter().flatten() {
                let kept = pieces.iter().filter(|p| {
                    let d = (p.at[0] - x).hypot(p.at[2] - z);
                    d <= reach && shows(p.own, d - GATHER_FT)
                });
                all.entry(kind.clone()).or_default().extend(kept);
            }
        }
        if let Some(source) = self.worker.as_ref().map(|w| w.source.clone()) {
            let mut added = false;
            for kind in all.keys() {
                if !self.kinds.contains_key(kind) {
                    added |= self.build(gpu, &source, kind);
                }
            }
            if added {
                self.ranges_group = ranges_group(gpu.0, &self.ranges_layout, &self.ranges);
            }
        }
        self.drawn = all
            .into_iter()
            .filter(|(_, pieces)| !pieces.is_empty())
            .map(|(kind, pieces)| {
                let buffer = gpu.0.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("clutter pieces"),
                    contents: bytemuck::cast_slice(&pieces),
                    usage: wgpu::BufferUsages::VERTEX,
                });
                (kind, buffer, pieces.len() as u32)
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
        // Left out by the settings, none's worked out either.
        let Some(source) = prepare.ground.filter(|_| prepare.settings.clutter) else {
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
            self.coming.clear();
            self.changed.clear();
            self.tiles.clear();
            self.kinds.clear();
            self.pictures.clear();
            self.ranges.clear();
            self.gathered = None;
        }
        let worker = self.worker.as_ref().expect("just made");
        let mut changed = false;
        for (tile, mut pieces) in worker.done.try_iter() {
            self.coming.remove(&tile);
            stamp(self.tiles.get(&tile), &mut pieces, prepare.seconds);
            self.tiles.insert(tile, pieces);
            changed = true;
        }
        let at = prepare.camera.at;
        let near = within(at.x, at.z, RADIUS_FT + GATHER_FT);
        self.tiles.retain(|t, _| near.contains(t));
        self.asked.retain(|t| near.contains(t));
        // What grows by a tile's edges goes by its neighbours too.
        for (tx, tz) in source.clutter_changed() {
            let round = (-1..=1).flat_map(|dz| (-1..=1).map(move |dx| (tx + dx, tz + dz)));
            self.changed.extend(round);
        }
        self.changed.retain(|t| near.contains(t));
        for &tile in &near {
            // One changed while it's coming is asked for again once it's come. The old one's drawn
            // till then.
            if !self.coming.contains(&tile) && (self.changed.remove(&tile) | self.asked.insert(tile)) {
                self.coming.insert(tile);
                let _ = worker.ask.send(tile);
            }
        }
        changed |= near != self.near;
        self.near = near;
        let moved = self
            .gathered
            .is_none_or(|(x, z)| (x - at.x).hypot(z - at.z) > GATHER_FT);
        if changed || moved {
            self.gather((&prepare.gpu.device, &prepare.gpu.queue), at.x, at.z);
        }
    }

    fn busy(&self) -> bool {
        self.near
            .iter()
            .any(|t| !self.tiles.contains_key(t) || self.coming.contains(t))
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(2, &self.ranges_group, &[]);
        for (kind, pieces, count) in &self.drawn {
            for mesh in self.kinds.get(kind).into_iter().flatten() {
                let picture = match &mesh.picture {
                    None => &self.plain,
                    Some(key) => match self.pictures.get(key) {
                        Some(Some(group)) => group,
                        _ => continue,
                    },
                };
                pass.set_bind_group(1, picture, &[]);
                pass.set_vertex_buffer(0, mesh.corners.slice(..));
                pass.set_vertex_buffer(1, pieces.slice(..));
                pass.draw(0..mesh.count, 0..*count);
            }
        }
    }
}

//! Slabs and structures (`slabs/`, `structures/`, `slabs.wgsl`): each plate's within sight, its mesh
//! made on a thread of its own, stairs as their steps, and each surface's picture painted there the
//! first time one wears it, kept in a layer of one texture array. After them, their lids
//! (`slabs/lids.rs`) into depth only, hiding the sea and water inside boats. Between them, the marks
//! structures' themes scatter (`structures/marks.rs`), see-through over what they're on, their
//! looks painted once into a texture array of their own.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use wanderdelve_ground::{PLATE_FT, SLAB_REACH_FT};
use wgpu::util::DeviceExt;

use crate::ground::loader::Shared;
use crate::ground::noise::mips;
use crate::ground::tiles::GhostStructure;
use crate::lighting::atlas::face_key;
use crate::passes::{Context, Pass, Prepare, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT};
use crate::slabs::lids::ship_lid;
use crate::slabs::mesh::{SlabVertex, edge_planes, slab_mesh};
use crate::slabs::pictures::Picture;
use crate::slabs::stairs::stairs_mesh;
use crate::slabs::surfaces::{SIDE, Surface};
use crate::structures::mark_pixels::Pixels;
use crate::structures::marks::{look_pixels, mark_key, mark_keys, own_pixels, pane_shine, surface_glow};
use crate::structures::{self, faces::Faces};

/// What a glowing mark's corners carry in `edge_on`, their glow's colour and share in `edge`
/// (passes/slabs.wgsl's fs_marks). Marks have no edges of their own to draw.
const GLOWS: f32 = -1.0;
/// How many surfaces' pictures are kept; slabs wearing any past these wear the first.
const LAYERS: u32 = 48;
/// How many pixels on a side each mark's look is stretched to.
const MARK_SIDE: usize = 128;
/// How many marks can have a look of their own.
const OWN_LOOKS: usize = 128;
/// How much further than sight a plate's slabs are kept once made.
const KEEP_SHARE: f32 = 1.5;
/// Where the ghost structures are made, as though a plate of their own, drawn wherever they stand.
const GHOSTS: (i64, i64) = (i64::MIN, i64::MIN);

/// A plate's slabs, made: their triangles, each corner's layer the index of its surface in `keys`,
/// and the pictures of the surfaces first painted for them.
struct Made {
    plate: (i64, i64),
    corners: Vec<SlabVertex>,
    keys: Vec<String>,
    pictures: Vec<(String, Picture)>,
    lids: Vec<[f32; 3]>,
    /// Its marks, each corner's layer its look's.
    marks: Vec<SlabVertex>,
    /// Its translucent panes, made as marks are, each corner's normal the light the pane shines.
    panes: Vec<SlabVertex>,
    /// The looks of marks with one of their own not met before, by layer.
    looks: Vec<(u32, Vec<u8>)>,
    /// Ghost structures that clash with what's placed, drawn red.
    clash: Vec<SlabVertex>,
}

/// The thread making plates' slabs, for one source.
struct Worker {
    source: Shared,
    ask: Option<Sender<(i64, i64)>>,
    done: Receiver<Made>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    fn new(source: Shared) -> Worker {
        let (ask, asked) = channel::<(i64, i64)>();
        let (send, done) = channel();
        let thread = {
            let source = source.clone();
            std::thread::Builder::new()
                .name("slabs".into())
                .spawn(move || {
                    let mut painted = HashSet::new();
                    let mut built = HashMap::new();
                    let mut own = HashMap::new();
                    for plate in asked {
                        let made = make(&source, plate, &mut painted, &mut built, &mut own);
                        if send.send(made).is_err() {
                            return;
                        }
                    }
                })
                .expect("the slabs' thread starts")
        };
        Worker {
            source,
            ask: Some(ask),
            done,
            thread: Some(thread),
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.ask = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Plate `plate`'s slabs and structures as triangles, or for GHOSTS the ghost structures, painting
/// the pictures of surfaces not in `painted`, each structure built once into `built`, by id, and
/// marks' own looks given layers once into `own`.
fn make(
    source: &Shared,
    plate: (i64, i64),
    painted: &mut HashSet<String>,
    built: &mut HashMap<String, Faces>,
    own: &mut HashMap<String, u32>,
) -> Made {
    let mut made = Made {
        plate,
        corners: Vec::new(),
        keys: Vec::new(),
        pictures: Vec::new(),
        lids: Vec::new(),
        marks: Vec::new(),
        panes: Vec::new(),
        looks: Vec::new(),
        clash: Vec::new(),
    };
    let ghosts = plate == GHOSTS;
    let water_at = |x: f64, z: f64| source.water_level(x, z);
    let mark_layers = mark_keys();
    // A surface's layer, as an index into the plate's keys, and the feet its picture spans.
    let mut wearing = |surface: &Surface, made: &mut Made| -> (u32, f64) {
        let key = surface.key();
        let picture = surface.picture(&|id| source.object_image(id));
        let feet = picture.feet;
        let local = made.keys.iter().position(|k| *k == key).unwrap_or_else(|| {
            made.keys.push(key.clone());
            made.keys.len() - 1
        });
        if painted.insert(key.clone()) {
            made.pictures.push((key, picture));
        }
        (local as u32, feet)
    };
    let slabs: Vec<(wanderdelve_ground::Slab, bool)> = match ghosts {
        true => source
            .ghost_slabs()
            .into_iter()
            .map(|g| (g.slab, g.wrong))
            .collect(),
        false => source
            .plate_slabs(plate.0, plate.1)
            .into_iter()
            .map(|s| (s, false))
            .collect(),
    };
    for (index, (slab, wrong)) in slabs.into_iter().enumerate() {
        // A ghost takes no placed light, and one that's wrong is drawn red.
        let lit = (!ghosts).then_some((plate, index));
        if wrong {
            if slab.kind.as_deref() == Some("stairs") {
                stairs_mesh(&slab, (0, 1.0), Some((0, 1.0)), &mut made.clash);
            } else {
                slab_mesh(&slab, 0, 1.0, None, &mut made.clash);
            }
            continue;
        }
        let surface = Surface::read(&slab.surface);
        let treads = wearing(&surface, &mut made);
        let first = made.corners.len();
        if slab.kind.as_deref() == Some("stairs") {
            let risers = match &slab.risers {
                None => Some(treads),
                Some(serde_json::Value::Null) => None,
                Some(risers) => Some(wearing(&Surface::read(risers), &mut made)),
            };
            let start = made.corners.len();
            stairs_mesh(&slab, treads, risers, &mut made.corners);
            // A flight takes its one spot's light.
            if !ghosts {
                let key = face_key(plate, index, -1);
                for corner in &mut made.corners[start..] {
                    corner.light = key;
                }
            }
        } else {
            slab_mesh(&slab, treads.0, treads.1, lit, &mut made.corners);
        }
        edge_planes(&mut made.corners[first..]);
    }
    let structures: Vec<GhostStructure> = match ghosts {
        true => source.ghost_structures(),
        false => source
            .plate_structures(plate.0, plate.1)
            .into_iter()
            .map(|(placement, plan)| GhostStructure {
                placement,
                plan,
                clash: false,
            })
            .collect(),
    };
    for GhostStructure {
        placement,
        plan,
        clash,
    } in structures
    {
        if !clash {
            ship_lid(&placement, &plan, &water_at, &mut made.lids);
        }
        let faces = built
            .entry(placement.structure.clone())
            .or_insert_with(|| structures::build(&plan, &|kind| source.object_recipe(kind)));
        let ground = |x: f64, z: f64| source.ground_height(x, z);
        let footings = structures::footings(&plan, placement.at, placement.turn, &ground);
        // The structure's faces take placed lights' light, keyed by its placement; its footings'
        // don't yet, nor do a ghost's.
        let key = (!ghosts).then_some(placement.id.as_str());
        let lit = faces
            .parts
            .iter()
            .map(|p| (p, key))
            .chain(footings.parts.iter().map(|p| (p, None)));
        for (part, lit) in lit {
            if clash {
                if mark_key(&part.surface).is_none() {
                    structures::place(part, placement.at, placement.turn, 0, 1.0, None, &mut made.clash);
                }
                continue;
            }
            if let Some(key) = mark_key(&part.surface) {
                let shared = mark_layers.iter().position(|k| k == key).unwrap_or(0) as u32;
                let layer = if part.surface.get("own").is_some() {
                    let of = part.surface.to_string();
                    match own.get(&of) {
                        Some(&layer) => layer,
                        // Past the most there's room for, they share their kind's.
                        None if own.len() >= OWN_LOOKS => shared,
                        None => {
                            let layer = (mark_layers.len() + own.len()) as u32;
                            own.insert(of, layer);
                            if let Some(p) = own_pixels(&part.surface, &|id| source.object_image(id)) {
                                made.looks.push((layer, squared(&p)));
                            }
                            layer
                        }
                    }
                } else {
                    shared
                };
                if let Some(shine) = pane_shine(&part.surface) {
                    let start = made.panes.len();
                    structures::place(
                        part,
                        placement.at,
                        placement.turn,
                        layer,
                        1.0,
                        lit,
                        &mut made.panes,
                    );
                    for corner in &mut made.panes[start..] {
                        corner.normal = shine;
                    }
                    continue;
                }
                let start = made.marks.len();
                structures::place(
                    part,
                    placement.at,
                    placement.turn,
                    layer,
                    1.0,
                    lit,
                    &mut made.marks,
                );
                if let Some(glow) = surface_glow(&part.surface) {
                    for corner in &mut made.marks[start..] {
                        (corner.edge, corner.edge_on) = (glow, GLOWS);
                    }
                }
                continue;
            }
            let (layer, feet) = wearing(&Surface::read(&part.surface), &mut made);
            structures::place(
                part,
                placement.at,
                placement.turn,
                layer,
                feet,
                lit,
                &mut made.corners,
            );
        }
    }
    made
}

pub struct SlabPass {
    pipeline: wgpu::RenderPipeline,
    lid_pipeline: wgpu::RenderPipeline,
    mark_pipeline: wgpu::RenderPipeline,
    pane_pipeline: wgpu::RenderPipeline,
    mark_looks: wgpu::Texture,
    marks_bind: wgpu::BindGroup,
    pictures: wgpu::Texture,
    bind: wgpu::BindGroup,
    worker: Option<Worker>,
    /// Each surface's layer, by its key.
    layers: HashMap<String, u32>,
    /// The plates asked for, those of them yet to come, and those changed since they were asked for.
    asked: HashSet<(i64, i64)>,
    coming: HashSet<(i64, i64)>,
    changed: HashSet<(i64, i64)>,
    /// Those made: their slabs and how many corners they have.
    meshes: HashMap<(i64, i64), Option<(wgpu::Buffer, u32)>>,
    lids: HashMap<(i64, i64), (wgpu::Buffer, u32)>,
    marks: HashMap<(i64, i64), (wgpu::Buffer, u32)>,
    panes: HashMap<(i64, i64), (wgpu::Buffer, u32)>,
    /// The ghost structures that clash, drawn red over the rest.
    clash: Option<(wgpu::Buffer, u32)>,
    clash_pipeline: wgpu::RenderPipeline,
    drawn: Vec<(i64, i64)>,
}

impl SlabPass {
    /// Asks for `plate` where it hasn't been, or has changed since. One changed while it's coming
    /// is asked for again once it's come.
    fn ask_for(&mut self, plate: (i64, i64)) {
        if self.coming.contains(&plate) || !(self.changed.remove(&plate) | self.asked.insert(plate)) {
            return;
        }
        if let Some(ask) = self.worker.as_ref().and_then(|w| w.ask.as_ref()) {
            self.coming.insert(plate);
            let _ = ask.send(plate);
        }
    }

    pub fn new(context: &Context<'_>) -> SlabPass {
        let device = context.device;
        let module = shader(context, "slabs", include_str!("slabs.wgsl"));
        let levels = SIDE.ilog2() + 1;
        let pictures = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("slab pictures"),
            size: wgpu::Extent3d {
                width: SIDE as u32,
                height: SIDE as u32,
                depth_or_array_layers: LAYERS,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = pictures.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let repeat = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("slab pictures"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 16,
            ..Default::default()
        });
        let pictures_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("slab pictures"),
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
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("slab pictures"),
            layout: &pictures_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&repeat),
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("slabs"),
            bind_group_layouts: &[Some(context.frame_layout), Some(&pictures_layout)],
            immediate_size: 0,
        });
        let pipeline_of = |label: &str,
                           fs: &str,
                           target: wgpu::ColorTargetState,
                           cull: Option<wgpu::Face>,
                           depth_write: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<SlabVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x3, 1 => Uint32, 2 => Float32x3, 3 => Float32x2,
                            4 => Uint32, 5 => Float32x2, 6 => Float32x2, 7 => Float32x4, 8 => Float32
                        ],
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(target)],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: cull,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(depth_write),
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
        let target =
            |blend: Option<wgpu::BlendState>, write_mask: wgpu::ColorWrites| wgpu::ColorTargetState {
                format: COLOR_FORMAT,
                blend,
                write_mask,
            };
        let back = Some(wgpu::Face::Back);
        let pipeline = pipeline_of("slabs", "fs", target(None, wgpu::ColorWrites::ALL), back, true);
        // Seen from above and below, colouring nothing.
        let lid_pipeline = pipeline_of("lids", "fs", target(None, wgpu::ColorWrites::empty()), None, true);
        // Over what they're on, leaving the depth as it is.
        let blended = target(Some(wgpu::BlendState::ALPHA_BLENDING), wgpu::ColorWrites::ALL);
        let mark_pipeline = pipeline_of("marks", "fs_marks", blended.clone(), back, false);
        // Solid to the eye, so kept in the depth.
        let solid = target(None, wgpu::ColorWrites::ALL);
        let pane_pipeline = pipeline_of("panes", "fs_panes", solid, back, true);
        // See-through, but keeping its depth, so the ground drawn after doesn't cover it.
        let clash_pipeline = pipeline_of("clash", "fs_clash", blended, back, true);
        let (mark_looks, marks_bind) = mark_looks(context, &pictures_layout);
        SlabPass {
            pipeline,
            lid_pipeline,
            mark_pipeline,
            pane_pipeline,
            mark_looks,
            marks_bind,
            pictures,
            bind,
            worker: None,
            layers: HashMap::new(),
            asked: HashSet::new(),
            coming: HashSet::new(),
            changed: HashSet::new(),
            meshes: HashMap::new(),
            lids: HashMap::new(),
            marks: HashMap::new(),
            panes: HashMap::new(),
            clash: None,
            clash_pipeline,
            drawn: Vec::new(),
        }
    }

    /// Puts a surface's picture in the next free layer, and gives its layer: the first, where
    /// they're all taken.
    fn layer_for(&mut self, queue: &wgpu::Queue, key: &str, picture: Option<&Picture>) -> u32 {
        if let Some(&layer) = self.layers.get(key) {
            return layer;
        }
        let Some(picture) = picture else { return 0 };
        let layer = self.layers.len() as u32;
        if layer >= LAYERS {
            return 0;
        }
        for (level, bytes) in mips(&picture.rgba, SIDE).iter().enumerate() {
            let side = (SIDE >> level) as u32;
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.pictures,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d { x: 0, y: 0, z: layer },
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
        }
        self.layers.insert(key.to_string(), layer);
        layer
    }
}

/// The looks with keys `keys`, each stretched to MARK_SIDE square, one after another.
fn painted_looks(keys: &[String]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(keys.len() * MARK_SIDE * MARK_SIDE * 4);
    for key in keys {
        let Some(p) = look_pixels(key) else {
            bytes.resize(bytes.len() + MARK_SIDE * MARK_SIDE * 4, 0);
            continue;
        };
        bytes.extend(squared(&p));
    }
    bytes
}

/// A look stretched to MARK_SIDE square.
fn squared(p: &Pixels) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(MARK_SIDE * MARK_SIDE * 4);
    for y in 0..MARK_SIDE {
        for x in 0..MARK_SIDE {
            let (sx, sy) = (x * p.w / MARK_SIDE, y * p.h / MARK_SIDE);
            let i = (sy * p.w + sx) * 4;
            bytes.extend_from_slice(&p.rgba[i..i + 4]);
        }
    }
    bytes
}

/// Puts looks, one after another, in the layers of `texture` from `layer` on.
fn write_looks(queue: &wgpu::Queue, texture: &wgpu::Texture, layer: u32, bytes: &[u8]) {
    let side = MARK_SIDE as u32;
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d { x: 0, y: 0, z: layer },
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
            depth_or_array_layers: (bytes.len() / (MARK_SIDE * MARK_SIDE * 4)) as u32,
        },
    );
}

/// Every mark's look, each stretched to MARK_SIDE square in a layer of one texture array, in the
/// order `mark_keys` gives them, with room after for OWN_LOOKS marks' own, bound as the slabs'
/// pictures are.
fn mark_looks(context: &Context<'_>, layout: &wgpu::BindGroupLayout) -> (wgpu::Texture, wgpu::BindGroup) {
    let keys = mark_keys();
    // Painted once, however many renderers there are.
    static BYTES: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    let bytes = BYTES.get_or_init(|| painted_looks(&keys));
    let size = wgpu::Extent3d {
        width: MARK_SIDE as u32,
        height: MARK_SIDE as u32,
        depth_or_array_layers: (keys.len() + OWN_LOOKS) as u32,
    };
    let texture = context.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("mark looks"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    write_looks(context.queue, &texture, 0, bytes);
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    // Repeating, for glass.
    let repeat = context.device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("mark looks"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let bind = context.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("mark looks"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&repeat),
            },
        ],
    });
    (texture, bind)
}

/// How far (x, z) is from what plate (px, pz)'s slabs can reach, across the ground.
fn gap(plate: (i64, i64), x: f32, z: f32) -> f32 {
    let (size, reach) = (PLATE_FT as f32, SLAB_REACH_FT as f32);
    let (x0, z0) = (plate.0 as f32 * size - reach, plate.1 as f32 * size - reach);
    let (x1, z1) = (x0 + size + 2.0 * reach, z0 + size + 2.0 * reach);
    let dx = (x0 - x).max(x - x1).max(0.0);
    let dz = (z0 - z).max(z - z1).max(0.0);
    dx.hypot(dz)
}

impl Pass for SlabPass {
    fn name(&self) -> &'static str {
        "slabs"
    }

    fn prepare(&mut self, prepare: &mut Prepare<'_>) {
        let Some(source) = prepare.ground else {
            self.worker = None;
            self.drawn.clear();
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
            self.meshes.clear();
            self.lids.clear();
            self.marks.clear();
            self.panes.clear();
            self.clash = None;
            self.layers.clear();
        }
        if source.ghost_structures_changed() | source.ghost_slabs_changed() {
            self.changed.insert(GHOSTS);
        }
        // Plates whose structures changed are made again; their old meshes draw till then.
        self.changed.extend(source.plates_changed());
        let made: Vec<Made> = self.worker.as_ref().expect("just made").done.try_iter().collect();
        for mut made in made {
            let pictures: HashMap<String, Picture> = std::mem::take(&mut made.pictures).into_iter().collect();
            let layers: Vec<u32> = made
                .keys
                .iter()
                .map(|key| self.layer_for(&prepare.gpu.queue, key, pictures.get(key)))
                .collect();
            for corner in &mut made.corners {
                corner.layer = layers[corner.layer as usize];
            }
            let mesh = (!made.corners.is_empty()).then(|| {
                let buffer = prepare
                    .gpu
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("slabs"),
                        contents: bytemuck::cast_slice(&made.corners),
                        usage: wgpu::BufferUsages::VERTEX,
                    });
                (buffer, made.corners.len() as u32)
            });
            self.coming.remove(&made.plate);
            self.meshes.insert(made.plate, mesh);
            self.lids.remove(&made.plate);
            self.marks.remove(&made.plate);
            self.panes.remove(&made.plate);
            if made.plate == GHOSTS {
                self.clash = (!made.clash.is_empty()).then(|| {
                    let buffer = prepare
                        .gpu
                        .device
                        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("clashing ghosts"),
                            contents: bytemuck::cast_slice(&made.clash),
                            usage: wgpu::BufferUsages::VERTEX,
                        });
                    (buffer, made.clash.len() as u32)
                });
            }
            for (layer, bytes) in &made.looks {
                write_looks(&prepare.gpu.queue, &self.mark_looks, *layer, bytes);
            }
            for (label, corners, kept) in [
                ("marks", &made.marks, &mut self.marks),
                ("panes", &made.panes, &mut self.panes),
            ] {
                if corners.is_empty() {
                    continue;
                }
                let buffer = prepare
                    .gpu
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some(label),
                        contents: bytemuck::cast_slice(corners),
                        usage: wgpu::BufferUsages::VERTEX,
                    });
                kept.insert(made.plate, (buffer, corners.len() as u32));
            }
            if !made.lids.is_empty() {
                let corners: Vec<SlabVertex> = made
                    .lids
                    .iter()
                    .map(|&at| SlabVertex {
                        at,
                        ..Default::default()
                    })
                    .collect();
                let buffer = prepare
                    .gpu
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("lids"),
                        contents: bytemuck::cast_slice(&corners),
                        usage: wgpu::BufferUsages::VERTEX,
                    });
                self.lids.insert(made.plate, (buffer, corners.len() as u32));
            }
        }
        let at = prepare.camera.at;
        let sight = prepare.settings.sight_ft;
        let size = PLATE_FT as f32;
        let reach = sight * KEEP_SHARE + SLAB_REACH_FT as f32;
        let (x0, x1) = (
            ((at.x - reach) / size).floor() as i64,
            ((at.x + reach) / size).floor() as i64,
        );
        let (z0, z1) = (
            ((at.z - reach) / size).floor() as i64,
            ((at.z + reach) / size).floor() as i64,
        );
        let kept = |plate: (i64, i64)| plate == GHOSTS || gap(plate, at.x, at.z) <= sight * KEEP_SHARE;
        self.meshes.retain(|&plate, _| kept(plate));
        self.lids.retain(|&plate, _| kept(plate));
        self.marks.retain(|&plate, _| kept(plate));
        self.panes.retain(|&plate, _| kept(plate));
        self.asked.retain(|&plate| kept(plate));
        self.changed.retain(|plate| self.asked.contains(plate));
        self.drawn.clear();
        self.ask_for(GHOSTS);
        self.drawn.push(GHOSTS);
        for pz in z0..=z1 {
            for px in x0..=x1 {
                let plate = (px, pz);
                if gap(plate, at.x, at.z) > sight {
                    continue;
                }
                self.ask_for(plate);
                self.drawn.push(plate);
            }
        }
    }

    fn busy(&self) -> bool {
        self.drawn
            .iter()
            .any(|plate| !self.meshes.contains_key(plate) || self.coming.contains(plate))
    }

    /// Whether the slabs and structures of each plate in sight one standing at (x, z) could be
    /// among are made.
    fn ready_around(&self, x: f64, z: f64) -> bool {
        if self.worker.is_none() {
            return true; // there's no ground to draw
        }
        let plate = |v: f64| (v / PLATE_FT).floor() as i64;
        let (xs, zs) = (
            plate(x - SLAB_REACH_FT)..=plate(x + SLAB_REACH_FT),
            plate(z - SLAB_REACH_FT)..=plate(z + SLAB_REACH_FT),
        );
        // Those it draws: one out of sight isn't waited for.
        xs.flat_map(|px| zs.clone().map(move |pz| (px, pz)))
            .filter(|p| self.drawn.contains(p))
            .all(|p| self.meshes.contains_key(&p) && !self.coming.contains(&p))
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, &self.bind, &[]);
        for plate in &self.drawn {
            if let Some(Some((buffer, count))) = self.meshes.get(plate) {
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..*count, 0..1);
            }
        }
        pass.set_bind_group(1, &self.marks_bind, &[]);
        for (pipeline, buffers) in [
            (&self.pane_pipeline, &self.panes),
            (&self.mark_pipeline, &self.marks),
        ] {
            pass.set_pipeline(pipeline);
            for plate in &self.drawn {
                if let Some((buffer, count)) = buffers.get(plate) {
                    pass.set_vertex_buffer(0, buffer.slice(..));
                    pass.draw(0..*count, 0..1);
                }
            }
        }
        if let Some((buffer, count)) = &self.clash {
            pass.set_pipeline(&self.clash_pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..*count, 0..1);
        }
        pass.set_pipeline(&self.lid_pipeline);
        for plate in &self.drawn {
            if let Some((buffer, count)) = self.lids.get(plate) {
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..*count, 0..1);
            }
        }
    }
}

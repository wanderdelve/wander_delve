//! Caves' rock (`ground/caves.rs`, `caves.wgsl`): each network within sight, its mesh made on a
//! thread of its own from its bake and kept on the GPU while it stays near, and lit there by the
//! light through the caves' air (lighting/caves.rs) as it changes.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use wgpu::util::DeviceExt;

use crate::ground::cave_decals::{DECAL_LOOKS, DECAL_PX, DecalCorner, clip_decals, decal_pictures};
use crate::ground::cave_veins::{VEIN_PX, vein_mask};
use crate::ground::caves::{CaveVertex, VARIATIONS_MAX, VariationRow, variations};
use crate::ground::loader::Shared;
use crate::ground::tiles::CaveNetwork;
use crate::lighting::caves::rock_light;
use crate::lighting::channels::CHANNELS;
use crate::lighting::window::CaveShine;
use crate::passes::ground_paint::SharedPaint;
use crate::passes::{Context, Pass, Prepare, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT};

/// How much further than sight a network's kept once made.
const KEEP_SHARE: f32 = 1.5;

/// Where each corner of a network's rock is and the way it faces.
type Points = Arc<Vec<([f32; 3], [f32; 3])>>;

/// A network's decals' corners, what else they have, and their corners' light.
type Decals = (Vec<CaveVertex>, Vec<DecalCorner>, Vec<[f32; CHANNELS]>);

/// A network's rock's corners, where they are, their light, and its decals.
type MadeMesh = (Vec<CaveVertex>, Points, Vec<[f32; CHANNELS]>, Decals);

/// What the thread's asked for: a network's mesh, lit by the light through the caves' air with its
/// key, or only its corners' light from that.
enum Job {
    Mesh(String, u64, Arc<Vec<CaveShine>>),
    Light(String, u64, Points, Arc<Vec<CaveShine>>),
}

/// What it's made.
enum Made {
    Mesh(
        String,
        u64,
        Option<MadeMesh>,
    ),
    Light(String, u64, Vec<[f32; CHANNELS]>),
}

/// The thread making networks' meshes and lighting them, for one source.
struct Worker {
    source: Shared,
    networks: Vec<CaveNetwork>,
    /// The source's version of them.
    version: u64,
    ask: Option<Sender<Job>>,
    done: Receiver<Made>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    fn new(source: Shared) -> Worker {
        let version = source.caves_version();
        let networks = source.caves();
        let (ask, asked) = channel::<Job>();
        let (send, done) = channel();
        let thread = {
            let source = source.clone();
            std::thread::Builder::new()
                .name("caves".into())
                .spawn(move || {
                    for job in asked {
                        let made = match job {
                            Job::Mesh(slug, key, shine) => {
                                let mesh = source.cave_mesh(&slug).filter(|m| !m.is_empty());
                                let lit = mesh.map(|corners| {
                                    let points: Points =
                                        Arc::new(corners.iter().map(|c| (c.at, c.normal)).collect());
                                    let light = rock_light(&points, &shine);
                                    let (on, extra) = clip_decals(&corners, &source.cave_decals(&slug));
                                    let on_points: Vec<_> = on.iter().map(|c| (c.at, c.normal)).collect();
                                    let decal_light = rock_light(&on_points, &shine);
                                    (corners, points, light, (on, extra, decal_light))
                                });
                                Made::Mesh(slug, key, lit)
                            }
                            Job::Light(slug, key, points, shine) => {
                                Made::Light(slug, key, rock_light(&points, &shine))
                            }
                        };
                        if send.send(made).is_err() {
                            return;
                        }
                    }
                })
                .expect("the caves' thread starts")
        };
        Worker {
            source,
            networks,
            version,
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

pub struct CavePass {
    pipeline: wgpu::RenderPipeline,
    decals: wgpu::RenderPipeline,
    /// For its shape from in the rock round it, and whether the camera's there.
    outline: wgpu::RenderPipeline,
    in_rock: bool,
    /// The textures its rock's are among.
    paint: SharedPaint,
    paint_group: Option<wgpu::BindGroup>,
    /// Its themes' rock variations, a row each.
    variations: Variations,
    worker: Option<Worker>,
    /// The networks asked for, each at the version it was then; those being made; and those made.
    asked: HashMap<String, u64>,
    making: HashSet<String>,
    meshes: HashMap<String, Option<Network>>,
    drawn: Vec<String>,
    /// The key of the light through the caves now.
    key: u64,
}

/// The rock variations of the themes networks are drawn in (`ground::caves::variations`), a row
/// each, on the GPU, and how many of them are there; and the mask their veins are drawn from.
struct Variations {
    layout: wgpu::BindGroupLayout,
    texture: wgpu::Texture,
    group: wgpu::BindGroup,
    sent: usize,
}

impl Variations {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Variations {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cave variations"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // The decals' pictures (ground/cave_decals.rs), a layer each.
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("cave variations"),
            size: wgpu::Extent3d {
                width: std::mem::size_of::<VariationRow>() as u32 / 16,
                height: VARIATIONS_MAX as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let px = VEIN_PX as u32;
        let veins = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("cave veins"),
                size: wgpu::Extent3d {
                    width: px,
                    height: px,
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
            &vein_mask(),
        );
        let veins_view = veins.create_view(&Default::default());
        let pictures = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("cave decals"),
                size: wgpu::Extent3d {
                    width: DECAL_PX,
                    height: DECAL_PX,
                    depth_or_array_layers: DECAL_LOOKS.len() as u32,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &decal_pictures(),
        );
        let pictures_view = pictures.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("cave veins"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cave variations"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&veins_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&pictures_view),
                },
            ],
        });
        Variations {
            layout,
            texture,
            group,
            sent: 0,
        }
    }

    /// Sends the rows added since last time.
    fn send(&mut self, queue: &wgpu::Queue) {
        let rows = variations();
        if rows.len() == self.sent {
            return;
        }
        let width = std::mem::size_of::<VariationRow>() as u32;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(&rows),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width),
                rows_per_image: Some(rows.len() as u32),
            },
            wgpu::Extent3d {
                width: width / 16,
                height: rows.len() as u32,
                depth_or_array_layers: 1,
            },
        );
        self.sent = rows.len();
    }
}

/// A network's rock on the GPU: its corners and how many, its corners' light, where they are for
/// lighting them, and the key of the light they hold and of the light last asked for.
struct Network {
    buffer: wgpu::Buffer,
    count: u32,
    /// Its decals' corners, what else they have and their light, and how many, if it has any. They're
    /// lit as the light was when the mesh was made.
    decals: Option<(wgpu::Buffer, wgpu::Buffer, wgpu::Buffer, u32)>,
    light: wgpu::Buffer,
    points: Points,
    lit: u64,
    asked: Option<u64>,
}

/// How far (x, z) is from a network's box, across the ground.
pub(crate) fn gap(network: &CaveNetwork, x: f32, z: f32) -> f32 {
    let b = network.bounds;
    let dx = (b[0] - x).max(x - b[3]).max(0.0);
    let dz = (b[2] - z).max(z - b[5]).max(0.0);
    dx.hypot(dz)
}

impl CavePass {
    pub fn new(context: &Context<'_>, paint: SharedPaint) -> CavePass {
        let device = context.device;
        let module = shader(context, "caves", include_str!("caves.wgsl"));
        let table = Variations::new(device, context.queue);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("caves"),
            bind_group_layouts: &[
                Some(context.frame_layout),
                Some(&paint.lock().unwrap().layout),
                Some(&table.layout),
            ],
            immediate_size: 0,
        });
        // Its faces face the air, so its rock is seen only from inside. Its outline, seen from in the
        // rock round it, shows all of them, through one another and the ground overhead.
        // Decals are laid over the rock, blended, after it.
        let pipeline = |outline: bool, decal: bool| {
            let decal_corners = wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<DecalCorner>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![11 => Float32x4, 12 => Float32x4],
            };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("caves"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(match (outline, decal) {
                        (true, _) => "vs_outline",
                        (_, true) => "vs_decal",
                        _ => "vs",
                    }),
                    compilation_options: Default::default(),
                    buffers: &[
                        Some(wgpu::VertexBufferLayout {
                            array_stride: std::mem::size_of::<CaveVertex>() as u64,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &wgpu::vertex_attr_array![
                                0 => Float32x3, 1 => Float32, 2 => Float32x3, 3 => Float32,
                                4 => Float32x3, 5 => Float32, 6 => Float32x3, 9 => Float32x2,
                                10 => Float32
                            ],
                        }),
                        Some(wgpu::VertexBufferLayout {
                            array_stride: std::mem::size_of::<[f32; CHANNELS]>() as u64,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &wgpu::vertex_attr_array![7 => Float32x4, 8 => Float32x4],
                        }),
                        decal.then_some(decal_corners),
                    ],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(match (outline, decal) {
                        (true, _) => "fs_outline",
                        (_, true) => "fs_decal",
                        _ => "fs",
                    }),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COLOR_FORMAT,
                        blend: (outline || decal).then_some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: (!outline).then_some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(!outline && !decal),
                    depth_compare: Some(match outline {
                        true => wgpu::CompareFunction::Always,
                        false => wgpu::CompareFunction::GreaterEqual,
                    }),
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
        CavePass {
            pipeline: pipeline(false, false),
            outline: pipeline(true, false),
            decals: pipeline(false, true),
            in_rock: false,
            paint,
            paint_group: None,
            variations: table,
            worker: None,
            asked: HashMap::new(),
            making: HashSet::new(),
            meshes: HashMap::new(),
            drawn: Vec::new(),
            key: 0,
        }
    }
}

impl Pass for CavePass {
    fn name(&self) -> &'static str {
        "caves"
    }

    fn prepare(&mut self, prepare: &mut Prepare<'_>) {
        self.in_rock = prepare.within == crate::Within::Rock;
        let Some(source) = prepare.ground else {
            self.worker = None;
            self.drawn.clear();
            return;
        };
        let mut paint = self.paint.lock().unwrap();
        self.paint_group = paint.take(prepare.gpu, source.ground_textures(), prepare.behind);
        drop(paint);
        if !self
            .worker
            .as_ref()
            .is_some_and(|w| std::sync::Arc::ptr_eq(&w.source, source))
        {
            self.worker = Some(Worker::new(source.clone()));
            self.asked.clear();
            self.making.clear();
            self.meshes.clear();
        }
        let worker = self.worker.as_mut().expect("just made");
        let version = source.caves_version();
        if worker.version != version {
            worker.version = version;
            let _timed = crate::timing::part("listing the caves");
            worker.networks = source.caves();
            let there: HashSet<&String> = worker.networks.iter().map(|n| &n.slug).collect();
            self.asked.retain(|slug, _| there.contains(slug));
            self.meshes.retain(|slug, _| there.contains(slug));
        }
        let worker = &*worker;
        let device = &prepare.gpu.device;
        while let Ok(made) = worker.done.try_recv() {
            match made {
                Made::Mesh(slug, key, mesh) => {
                    self.making.remove(&slug);
                    // One that's gone since isn't kept.
                    if !self.asked.contains_key(&slug) {
                        continue;
                    }
                    let made = mesh.map(|(corners, points, light, (on, extra, decal_light))| Network {
                        decals: (!on.is_empty()).then(|| {
                            let buffer = |label, contents: &[u8]| {
                                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                                    label: Some(label),
                                    contents,
                                    usage: wgpu::BufferUsages::VERTEX,
                                })
                            };
                            (
                                buffer("cave decals", bytemuck::cast_slice(&on)),
                                buffer("cave decals' pictures", bytemuck::cast_slice(&extra)),
                                buffer("cave decals' light", bytemuck::cast_slice(&decal_light)),
                                on.len() as u32,
                            )
                        }),
                        buffer: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("cave"),
                            contents: bytemuck::cast_slice(&corners),
                            usage: wgpu::BufferUsages::VERTEX,
                        }),
                        count: corners.len() as u32,
                        light: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("cave light"),
                            contents: bytemuck::cast_slice(&light),
                            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        }),
                        points,
                        lit: key,
                        asked: None,
                    });
                    self.meshes.insert(slug, made);
                }
                Made::Light(slug, key, values) => {
                    // Light for its rock as it was before it was made again is let go.
                    if let Some(Some(network)) = self.meshes.get_mut(&slug)
                        && network.points.len() == values.len()
                        && network.asked == Some(key)
                    {
                        prepare
                            .gpu
                            .queue
                            .write_buffer(&network.light, 0, bytemuck::cast_slice(&values));
                        network.lit = key;
                    }
                }
            }
        }
        // The meshes just made may have brought new themes.
        self.variations.send(&prepare.gpu.queue);
        // Each network made is lit again as the light through the caves changes.
        let (shine, key) = prepare.caves_light;
        self.key = key;
        for (slug, network) in self.meshes.iter_mut() {
            let Some(network) = network else { continue };
            if network.lit != key
                && network.asked != Some(key)
                && let Some(ask) = &worker.ask
            {
                network.asked = Some(key);
                let _ = ask.send(Job::Light(
                    slug.clone(),
                    key,
                    network.points.clone(),
                    shine.clone(),
                ));
            }
        }
        let at = prepare.camera.at;
        let sight = prepare.settings.sight_ft;
        self.drawn.clear();
        for network in &worker.networks {
            let gap = gap(network, at.x, at.z);
            if gap > sight * KEEP_SHARE {
                if self.asked.remove(&network.slug).is_some() {
                    self.meshes.remove(&network.slug);
                }
                continue;
            }
            if gap > sight {
                continue;
            }
            // One changed while it's being made is made again after, drawn as it was till then.
            if self.asked.get(&network.slug) != Some(&network.version)
                && !self.making.contains(&network.slug)
                && let Some(ask) = &worker.ask
            {
                self.asked.insert(network.slug.clone(), network.version);
                self.making.insert(network.slug.clone());
                let _ = ask.send(Job::Mesh(network.slug.clone(), key, shine.clone()));
            }
            self.drawn.push(network.slug.clone());
        }
    }

    fn busy(&self) -> bool {
        self.drawn.iter().any(|slug| {
            self.making.contains(slug)
                || match self.meshes.get(slug) {
                    None => true,
                    Some(network) => network.as_ref().is_some_and(|n| n.lit != self.key),
                }
        })
    }

    fn in_rock(&self) -> bool {
        true
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.paint_group.is_none() {
            return;
        }
        pass.set_pipeline(if self.in_rock {
            &self.outline
        } else {
            &self.pipeline
        });
        pass.set_bind_group(1, self.paint_group.as_ref(), &[]);
        pass.set_bind_group(2, &self.variations.group, &[]);
        for slug in &self.drawn {
            if let Some(Some(network)) = self.meshes.get(slug) {
                pass.set_vertex_buffer(0, network.buffer.slice(..));
                pass.set_vertex_buffer(1, network.light.slice(..));
                pass.draw(0..network.count, 0..1);
            }
        }
        if self.in_rock {
            return;
        }
        pass.set_pipeline(&self.decals);
        for slug in &self.drawn {
            if let Some(Some(Network {
                decals: Some((corners, pictures, light, count)),
                ..
            })) = self.meshes.get(slug)
            {
                pass.set_vertex_buffer(0, corners.slice(..));
                pass.set_vertex_buffer(1, light.slice(..));
                pass.set_vertex_buffer(2, pictures.slice(..));
                pass.draw(0..*count, 0..1);
            }
        }
    }
}

//! Characters (`characters/figures.rs`, `characters.wgsl`): each body's mesh put on the GPU the
//! first time a figure wears it and kept while figures do, and every figure's bones in one buffer,
//! written each frame, each figure drawn from its own. Each is lit as a whole, as the old client's
//! `lighting/characters.js` lights it: by the placed lights' light at its middle and the way it
//! comes from, or in a cave the light through the cave's air, and with only as much of the sun and
//! sky as the day reaching it inside a structure lets in.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, mpsc};

use bytemuck::{Pod, Zeroable};
use wanderdelve_ground::{PLATE_FT, PreparedStructure, place, prepare as plan};
use wgpu::util::DeviceExt;

use crate::characters::figures::{Figure, FigureMesh, FigureVertex};
use crate::ground::loader::Shared;
use crate::lighting::caves::{CaveAir, CaveLit};
use crate::lighting::window::CaveShine;
use crate::passes::{Context, Pass, Prepare, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT};
use crate::structures::daylight::Daylight;

/// A mat4's bytes.
const MATRIX_BYTES: u64 = 64;

/// A mesh on the GPU, and how many corners.
struct Mesh {
    buffer: wgpu::Buffer,
    count: u32,
}

/// A figure as an instance: its first bone, the day reaching it, where it's lit from and where it
/// stands, and in a cave the light through the air at its middle by channel, and the way it comes
/// from with w 1 (0 out of caves).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable, PartialEq)]
struct Instance {
    first: u32,
    day: f32,
    middle: [f32; 3],
    foot: [f32; 3],
    cave: CaveLit,
}

/// How far a figure moves before the light reaching it is looked again, in feet.
const MOVE_FT: f32 = 1.0;

/// A figure's light as last worked out: where, with which light through the caves, and what.
struct Probe {
    at: [f32; 3],
    caves_key: u64,
    lit: Instance,
    /// Whether every structure near was worked out, or it's looked again till they are.
    whole: bool,
}

/// What a structure's day is worked out from, made once: its plan as walked, and its day.
type Plan = (Arc<PreparedStructure>, Option<Arc<Daylight>>);

/// Each structure's plan by name, as made so far.
type Plans = Arc<Mutex<HashMap<String, Plan>>>;

/// How many plates out from the camera's the structures' days are worked out ahead.
const AHEAD_PLATES: i64 = 2;

/// Work done on a thread of its own, so no frame waits on it: figures' meshes copied to the GPU,
/// and the day inside each kind of structure near the camera, worked out before it's needed.
struct Behind {
    asks: mpsc::Sender<Ask>,
    meshes: mpsc::Receiver<(u64, Mesh)>,
}

enum Ask {
    Mesh(Arc<FigureMesh>),
    /// The camera's plate.
    Around(i64, i64),
}

impl Behind {
    fn start(device: wgpu::Device, source: Option<Shared>, plans: Plans) -> Behind {
        let (asks, asked) = mpsc::channel();
        let (tell, meshes) = mpsc::channel();
        std::thread::Builder::new()
            .name("figures".into())
            .spawn(move || {
                let upload = |mesh: &FigureMesh| {
                    let made = upload(&device, mesh);
                    tell.send((mesh.id, made)).is_ok()
                };
                let mut around = None;
                loop {
                    let first = match around {
                        Some(_) => asked.try_recv().ok(),
                        None => match asked.recv() {
                            Ok(ask) => Some(ask),
                            Err(_) => return,
                        },
                    };
                    for ask in first.into_iter().chain(asked.try_iter()) {
                        match ask {
                            Ask::Mesh(mesh) if !upload(&mesh) => return,
                            Ask::Mesh(_) => {}
                            Ask::Around(x, z) => around = Some((x, z)),
                        }
                    }
                    let (Some((px, pz)), Some(source)) = (around.take(), &source) else {
                        continue;
                    };
                    // Nearest plates first; a mesh asked for meanwhile goes first, and the camera
                    // gone on to another plate starts again from there.
                    let mut plates: Vec<(i64, i64)> = (-AHEAD_PLATES..=AHEAD_PLATES)
                        .flat_map(|dz| (-AHEAD_PLATES..=AHEAD_PLATES).map(move |dx| (px + dx, pz + dz)))
                        .collect();
                    plates.sort_by_key(|&(x, z)| (x - px).abs().max((z - pz).abs()));
                    'plates: for (x, z) in plates {
                        for (placement, structure) in source.plate_structures(x, z) {
                            for ask in asked.try_iter() {
                                match ask {
                                    Ask::Mesh(mesh) if !upload(&mesh) => return,
                                    Ask::Mesh(_) => {}
                                    Ask::Around(x, z) => around = Some((x, z)),
                                }
                            }
                            if around.is_some() {
                                break 'plates;
                            }
                            let known = plans
                                .lock()
                                .expect("the plans' lock")
                                .contains_key(&placement.structure);
                            if !known {
                                let made = plan_of(&structure);
                                plans
                                    .lock()
                                    .expect("the plans' lock")
                                    .insert(placement.structure.clone(), made);
                            }
                        }
                    }
                }
            })
            .expect("the figures' thread");
        Behind { asks, meshes }
    }
}

/// `structure`'s plan as walked, and the day inside it.
fn plan_of(structure: &wanderdelve_ground::Structure) -> Plan {
    let prepared = Arc::new(plan(structure));
    let daylight = Daylight::of(&prepared).map(Arc::new);
    (prepared, daylight)
}

/// `mesh` copied to the GPU.
fn upload(device: &wgpu::Device, mesh: &FigureMesh) -> Mesh {
    Mesh {
        buffer: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("figure"),
            contents: bytemuck::cast_slice(&mesh.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        }),
        count: mesh.vertices.len() as u32,
    }
}

pub struct CharacterPass {
    pipeline: wgpu::RenderPipeline,
    /// The same, but see-through, for those stealthed.
    see_through: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    /// Every figure's bones, as many as it holds, and the group binding it.
    bones: wgpu::Buffer,
    capacity: u64,
    bind: wgpu::BindGroup,
    /// Each figure's first bone, as an instance.
    firsts: wgpu::Buffer,
    meshes: HashMap<u64, Mesh>,
    /// This frame's draws: a mesh, which first bone in `firsts`, and whether it's stealthed.
    draws: Vec<(u64, u32, bool)>,
    /// The ground the light was worked out on, the caves' air there, each structure's plan by name,
    /// and each figure's light by its mesh.
    source: Option<Shared>,
    caves: CaveAir,
    plans: Plans,
    probes: HashMap<u64, Probe>,
    /// Where the work's done behind, if it is, the meshes asked of it, and the camera's plate
    /// it was last told.
    behind: Option<Behind>,
    asked: HashSet<u64>,
    told: Option<(i64, i64)>,
}

/// How much of the day reaches `p`: the least any structure placed near it lets in. Each
/// structure's plan is made here where `make`, else only those made so far count. Whether every
/// structure near counted.
fn day_at(source: &Shared, plans: &mut HashMap<String, Plan>, make: bool, p: [f64; 3]) -> (f32, bool) {
    let plate = |v: f64| (v / PLATE_FT).floor() as i64;
    let (px, pz) = (plate(p[0]), plate(p[2]));
    let mut seen = HashSet::new();
    let mut day = 1.0f64;
    let mut whole = true;
    for z in pz - 1..=pz + 1 {
        for x in px - 1..=px + 1 {
            for (placement, structure) in source.plate_structures(x, z) {
                if !seen.insert(placement.id.clone()) {
                    continue;
                }
                if !make && !plans.contains_key(&placement.structure) {
                    whole = false;
                    continue;
                }
                let (prepared, daylight) = plans
                    .entry(placement.structure.clone())
                    .or_insert_with(|| plan_of(&structure))
                    .clone();
                let Some(daylight) = daylight else {
                    continue;
                };
                let local = place(prepared, placement.at, placement.turn).local3(p);
                day = day.min(daylight.at(local, [0.0; 3]));
            }
        }
    }
    (day as f32, whole)
}

/// `figure`'s light, with its first bone `first`, looked again only when it's moved or the caves'
/// light has changed.
fn lit(
    probes: &mut HashMap<u64, Probe>,
    work: &mut Option<(&Shared, &mut CaveAir, &mut HashMap<String, Plan>, bool)>,
    caves: (&[CaveShine], u64),
    figure: &Figure,
    first: u32,
) -> Instance {
    let moved = |p: &Probe| {
        let d = [0, 1, 2].map(|k| p.at[k] - figure.middle[k]);
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() > MOVE_FT || p.caves_key != caves.1 || !p.whole
    };
    let id = figure.mesh.id;
    if probes.get(&id).is_none_or(moved) {
        let mut lit = Instance::default();
        let mut whole = true;
        if let Some((source, air, plans, make)) = work.as_mut() {
            let middle = figure.middle.map(f64::from);
            (lit.day, whole) = day_at(source, plans, *make, middle);
            if air.in_cave(source.as_ref(), middle) {
                lit.cave = CaveLit::at(middle, caves.0, 1.0);
            }
        } else {
            lit.day = 1.0;
        }
        probes.insert(
            id,
            Probe {
                at: figure.middle,
                caves_key: caves.1,
                lit,
                whole,
            },
        );
    }
    Instance {
        first,
        middle: figure.middle,
        foot: figure.foot,
        ..probes[&id].lit
    }
}

/// The bones buffer holding `capacity` matrices, and the group binding it.
fn bones_buffer(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    capacity: u64,
) -> (wgpu::Buffer, wgpu::BindGroup) {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("figures' bones"),
        size: capacity * MATRIX_BYTES,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("figures' bones"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    });
    (buffer, bind)
}

/// The most figures drawn at once.
const MOST_FIGURES: u64 = 1024;

impl CharacterPass {
    pub fn new(context: &Context<'_>) -> CharacterPass {
        let device = context.device;
        let module = shader(context, "characters", include_str!("characters.wgsl"));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("figures' bones"),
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
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("characters"),
            bind_group_layouts: &[Some(context.frame_layout), Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |label: &str, entry: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[
                        Some(wgpu::VertexBufferLayout {
                            array_stride: std::mem::size_of::<FigureVertex>() as u64,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &wgpu::vertex_attr_array![
                                0 => Float32x3, 1 => Float32x3, 2 => Uint32x4, 3 => Float32x4,
                                4 => Float32, 5 => Float32x3, 13 => Float32
                            ],
                        }),
                        Some(wgpu::VertexBufferLayout {
                            array_stride: std::mem::size_of::<Instance>() as u64,
                            step_mode: wgpu::VertexStepMode::Instance,
                            attributes: &wgpu::vertex_attr_array![
                                6 => Uint32, 7 => Float32, 8 => Float32x3, 9 => Float32x3,
                                10 => Float32x4, 11 => Float32x4, 12 => Float32x4
                            ],
                        }),
                    ],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(COLOR_FORMAT.into())],
                }),
                // Seen from both sides, as the old client's flat-shaded bodies are.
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
            })
        };
        let see_through = if context.samples == 1 {
            pipeline("stealthed characters", "fs_stealthed_single")
        } else {
            pipeline("stealthed characters", "fs_stealthed")
        };
        let pipeline = pipeline("characters", "fs");
        let capacity = 256;
        let (bones, bind) = bones_buffer(device, &layout, capacity);
        let firsts = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("figures' first bones"),
            size: MOST_FIGURES * std::mem::size_of::<Instance>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        CharacterPass {
            pipeline,
            see_through,
            layout,
            bones,
            capacity,
            bind,
            firsts,
            meshes: HashMap::new(),
            draws: Vec::new(),
            source: None,
            caves: CaveAir::default(),
            plans: Plans::default(),
            probes: HashMap::new(),
            behind: None,
            asked: HashSet::new(),
            told: None,
        }
    }
}

impl Pass for CharacterPass {
    fn name(&self) -> &'static str {
        "characters"
    }

    /// While a mesh is being copied, or a figure's light waits on a structure's day.
    fn busy(&self) -> bool {
        !self.asked.is_empty() || self.probes.values().any(|probe| !probe.whole)
    }

    fn prepare(&mut self, prepare: &mut Prepare<'_>) {
        self.draws.clear();
        let Some(figures) = prepare.figures else {
            self.meshes.clear();
            self.probes.clear();
            return;
        };
        // New ground has its own caves and structures.
        if !match (&self.source, prepare.ground) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        } {
            self.source = prepare.ground.cloned();
            self.caves = CaveAir::default();
            self.plans = Plans::default();
            self.probes.clear();
            self.behind = None;
            self.told = None;
        }
        if prepare.behind && self.behind.is_none() {
            let (device, source) = (prepare.gpu.device.clone(), self.source.clone());
            self.behind = Some(Behind::start(device, source, self.plans.clone()));
            self.asked.clear();
        }
        if !prepare.behind {
            self.behind = None;
        }
        if let Some(behind) = &self.behind {
            for (id, mesh) in behind.meshes.try_iter() {
                self.asked.remove(&id);
                self.meshes.insert(id, mesh);
            }
            let plate = |v: f32| (f64::from(v) / PLATE_FT).floor() as i64;
            let at = (plate(prepare.camera.at.x), plate(prepare.camera.at.z));
            if self.told != Some(at) {
                self.told = Some(at);
                let _ = behind.asks.send(Ask::Around(at.0, at.1));
            }
        }
        let (shine, caves_key) = prepare.caves_light;
        let make = self.behind.is_none();
        let mut plans = self.plans.lock().expect("the plans' lock");
        let mut work = self
            .source
            .as_ref()
            .map(|s| (s, &mut self.caves, &mut *plans, make));
        let figures = figures.lock().expect("the figures' lock");
        let device = &prepare.gpu.device;
        let mut matrices: Vec<[f32; 16]> = Vec::new();
        let mut firsts: Vec<Instance> = Vec::new();
        let mut worn = HashSet::new();
        for figure in figures.iter().take(MOST_FIGURES as usize) {
            let mesh = &figure.mesh;
            if mesh.vertices.is_empty() || figure.matrices.len() < mesh.bones {
                continue;
            }
            worn.insert(mesh.id);
            if !self.meshes.contains_key(&mesh.id) {
                match &self.behind {
                    Some(behind) => {
                        if self.asked.insert(mesh.id) {
                            let _ = behind.asks.send(Ask::Mesh(mesh.clone()));
                        }
                        continue;
                    }
                    None => {
                        let _timed = crate::timing::part("figures' meshes to the GPU");
                        self.meshes.insert(mesh.id, upload(device, mesh));
                    }
                }
            }
            self.draws.push((mesh.id, firsts.len() as u32, figure.stealthed));
            let first = matrices.len() as u32;
            let _timed = crate::timing::part("lighting figures");
            firsts.push(lit(
                &mut self.probes,
                &mut work,
                (shine, caves_key),
                figure,
                first,
            ));
            matrices.extend(&figure.matrices);
        }
        drop(plans);
        self.meshes.retain(|id, _| worn.contains(id));
        self.probes.retain(|id, _| worn.contains(id));
        self.asked.retain(|id| worn.contains(id));
        if matrices.is_empty() {
            return;
        }
        if matrices.len() as u64 > self.capacity {
            self.capacity = (matrices.len() as u64).next_power_of_two();
            (self.bones, self.bind) = bones_buffer(device, &self.layout, self.capacity);
        }
        let queue = &prepare.gpu.queue;
        queue.write_buffer(&self.bones, 0, bytemuck::cast_slice(&matrices));
        queue.write_buffer(&self.firsts, 0, bytemuck::cast_slice(&firsts));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.draws.is_empty() {
            return;
        }
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_vertex_buffer(1, self.firsts.slice(..));
        for (pipeline, stealthed) in [(&self.pipeline, false), (&self.see_through, true)] {
            pass.set_pipeline(pipeline);
            for (id, k, _) in self.draws.iter().filter(|d| d.2 == stealthed) {
                if let Some(mesh) = self.meshes.get(id) {
                    pass.set_vertex_buffer(0, mesh.buffer.slice(..));
                    pass.draw(0..mesh.count, *k..*k + 1);
                }
            }
        }
    }
}
